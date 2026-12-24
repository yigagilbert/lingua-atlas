//! Fetch Hugging Face Hub metadata for a set of languages, then load it into the graph.
//!
//! Two steps so builds are reproducible offline:
//! 1. [`fetch`] calls the public HF Hub API and writes normalised records to JSONL.
//! 2. [`load`] reads the JSONL and writes the graph (no network).
//!
//! Creates:
//! - `(:Model {id, url, downloads, likes, last_modified, stub})`, same for `:Dataset`, plus the
//!   licence terms as declared: `declared_licenses`, `license_name`, `license_link`, `gated`,
//!   `revision`
//! - `(m|d)-[:COVERS]->(:Language)`, `(m|d)-[:FOR_TASK]->(:Task {name})`
//! - `(m|d)-[:LICENSED_AS]->(:License {id, commercial, family})`
//! - `(:Model)-[:DERIVED_FROM {how}]->(:Model)`: finetune, adapter, quantized, merge or base
//! - `(:Model)-[:TRAINED_ON]->(:Dataset)`
//!
//! Nodes referenced but not fetched are stubs (`stub = true`); queries report them as INCOMPLETE.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{json, Value as Json};

use crate::codes::{fix_waxal_code, is_waxal_dataset, query_tags, to_iso3};
use crate::db::Store;
use crate::licenses::{classify_declared, normalise_ids};

/// HF Hub API root. `HF_ENDPOINT` overrides the host (the variable HF's own tools use for
/// mirrors), e.g. `HF_ENDPOINT=https://hf-mirror.com`.
pub(crate) fn api() -> String {
    let host =
        std::env::var("HF_ENDPOINT").unwrap_or_else(|_| "https://huggingface.co".to_string());
    format!("{}/api", host.trim_end_matches('/'))
}

fn task_name(raw: &str) -> String {
    match raw {
        "automatic-speech-recognition" => "asr",
        "text-to-speech" | "text-to-audio" => "tts",
        "translation" => "mt",
        "audio-to-audio" => "speech-to-speech",
        "fill-mask" | "text-generation" => "language-modelling",
        "text2text-generation" => "text2text",
        "sentence-similarity" | "feature-extraction" => "embeddings",
        other => other,
    }
    .to_string()
}

/// Library, format and architecture tags that Hugging Face adds itself and that are also
/// language codes: `rag` is Logooli, `led` is Lendu. Only consulted for repos whose card
/// declares no language.
const NOT_LANGUAGE_TAGS: &[&str] = &[
    "jax", "tf", "onnx", "gguf", "mlx", "awq", "gptq", "peft", "ctc", "bit", "cvt", "dac", "dpr",
    "dpt", "esm", "git", "glm", "led", "mra", "opt", "rag", "sam", "van", "vit", "xlm",
];

/// Languages a repo declares (ISO 639-3), and the bare tags that look like language codes but
/// aren't trusted.
///
/// Hugging Face mixes language codes into the same tag list as everything else, so a bare
/// `rag` can mean Logooli or retrieval-augmented generation. The card's `language` field and
/// explicit `language:` tags decide. Only when a repo has neither are bare tags used (Hugging
/// Face infers some, e.g. for `opus-mt-en-lg`), and then never ones the author typed into the
/// card's free-form `tags`, nor [`NOT_LANGUAGE_TAGS`].
fn declared_languages(card: &Json, tags: &[String]) -> (BTreeSet<String>, BTreeSet<String>) {
    let card_languages = strings(card.get("language"));
    let explicit: Vec<&String> = tags.iter().filter(|t| t.starts_with("language:")).collect();
    let mut langs: BTreeSet<String> = card_languages
        .iter()
        .chain(explicit.iter().copied())
        .filter_map(|t| to_iso3(t))
        .collect();
    let declared = !card_languages.is_empty() || !explicit.is_empty();
    let typed_by_author = strings(card.get("tags"));
    let mut ignored = BTreeSet::new();
    for tag in tags {
        let looks_like_code =
            (2..=3).contains(&tag.len()) && tag.chars().all(|c| c.is_ascii_lowercase());
        let Some(iso3) = looks_like_code.then(|| to_iso3(tag)).flatten() else {
            continue;
        };
        if langs.contains(&iso3) {
            continue;
        }
        if declared || typed_by_author.contains(tag) || NOT_LANGUAGE_TAGS.contains(&tag.as_str()) {
            ignored.insert(tag.clone());
        } else {
            langs.insert(iso3);
        }
    }
    (langs, ignored)
}

/// Models whose Hugging Face task tag is wrong: repo ID, the task it claims, the real one. Each
/// was checked by hand. `Simba-SLID-49` is tagged as speech recognition, but its card gives its
/// task as spoken language identification and its config is a `HubertForSequenceClassification`
/// whose outputs are 49 language labels.
pub const TASK_CORRECTIONS: &[(&str, &str, &str)] =
    &[("UBC-NLP/Simba-SLID-49", "asr", "audio-classification")];

/// Apply [`TASK_CORRECTIONS`] to one record. Done when loading, so `hf.jsonl` keeps the task the
/// publisher stated. Safe to apply twice.
pub fn fix_wrong_tasks(rec: &mut Json) {
    if rec["kind"] != "model" {
        return;
    }
    for (id, wrong, right) in TASK_CORRECTIONS {
        if rec["id"] == *id {
            let tasks: BTreeSet<String> = strings(rec.get("tasks"))
                .into_iter()
                .map(|t| if t == *wrong { right.to_string() } else { t })
                .collect();
            rec["tasks"] = json!(tasks);
        }
    }
}

fn strings(value: Option<&Json>) -> Vec<String> {
    match value {
        Some(Json::String(s)) => vec![s.clone()],
        Some(Json::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
        _ => Vec::new(),
    }
}

const FILE_EXTENSIONS: &[&str] = &[
    "json",
    "jsonl",
    "csv",
    "tsv",
    "txt",
    "parquet",
    "arrow",
    "zip",
    "gz",
    "tar",
    "pt",
    "bin",
    "safetensors",
    "yaml",
    "yml",
];

/// Whether `id` can be a Hugging Face repo ID (`name` or `owner/name`). Model cards sometimes
/// list local training files (`datasets/train.jsonl`) or URLs as datasets or base models;
/// those can't be fetched and aren't repos.
pub fn is_repo_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('/').collect();
    let valid_part = |p: &str| {
        !p.is_empty()
            && p.len() <= 96
            && !p.starts_with('.')
            && !p.starts_with('-')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    let has_file_extension = parts
        .last()
        .and_then(|p| p.rsplit_once('.'))
        .is_some_and(|(_, ext)| FILE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()));
    (1..=2).contains(&parts.len())
        && parts.iter().all(|p| valid_part(p))
        && !(parts.len() == 2 && matches!(parts[0], "datasets" | "models" | "spaces" | "data"))
        && !has_file_extension
}

/// Move `derived_from` and `trained_on` entries that aren't repo IDs into
/// `unresolvable_refs`, so they're kept for provenance but never fetched or loaded as stubs.
pub fn sanitize_refs(rec: &mut Json) {
    let mut bad: Vec<Json> = rec["unresolvable_refs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if let Some(items) = rec["derived_from"].as_array().cloned() {
        let (ok, rejected): (Vec<Json>, Vec<Json>) = items
            .into_iter()
            .partition(|d| d["id"].as_str().is_some_and(is_repo_id));
        bad.extend(rejected.into_iter().map(|d| d["id"].clone()));
        rec["derived_from"] = Json::Array(ok);
    }
    if let Some(items) = rec["trained_on"].as_array().cloned() {
        let (ok, rejected): (Vec<Json>, Vec<Json>) = items
            .into_iter()
            .partition(|d| d.as_str().is_some_and(is_repo_id));
        bad.extend(rejected);
        rec["trained_on"] = Json::Array(ok);
    }
    if !bad.is_empty() {
        rec["unresolvable_refs"] = Json::Array(bad);
    }
}

/// Turn one HF API record into an atlas record. `kind` is "model" or "dataset".
pub fn normalise(kind: &str, info: &Json) -> Json {
    let id = info["id"]
        .as_str()
        .or(info["modelId"].as_str())
        .unwrap_or_default();
    let tags = strings(info.get("tags"));
    let card = info.get("cardData").cloned().unwrap_or(Json::Null);

    let (langs, ignored) = declared_languages(&card, &tags);

    // A card can list several licences. Keep them all: the first alone can hide a
    // non-commercial one.
    let mut declared_licenses = normalise_ids(&strings(card.get("license")));
    if declared_licenses.is_empty() {
        let tagged: Vec<String> = tags
            .iter()
            .filter_map(|t| t.strip_prefix("license:").map(String::from))
            .collect();
        declared_licenses = normalise_ids(&tagged);
    }

    let mut tasks = BTreeSet::new();
    if let Some(p) = info["pipeline_tag"].as_str() {
        tasks.insert(task_name(p));
    }
    for t in &tags {
        if let Some(raw) = t.strip_prefix("task_categories:") {
            tasks.insert(task_name(raw));
        }
    }

    // Plain "base_model:X" duplicates "base_model:finetune:X"; keep the most specific.
    let mut derived: BTreeMap<String, String> = BTreeMap::new();
    let mut trained_on = BTreeSet::new();
    for t in &tags {
        if let Some(rest) = t.strip_prefix("base_model:") {
            let (how, base) = match rest.split_once(':') {
                Some((how, base)) if !how.contains('/') => (how.to_string(), base.to_string()),
                _ => ("base".to_string(), rest.to_string()),
            };
            let entry = derived.entry(base).or_insert_with(|| how.clone());
            if entry == "base" {
                *entry = how;
            }
        } else if let Some(ds) = t.strip_prefix("dataset:") {
            if kind == "model" {
                trained_on.insert(ds.to_string());
            }
        }
    }

    let prefix = if kind == "dataset" { "datasets/" } else { "" };
    let mut rec = json!({
        "kind": kind,
        "id": id,
        "url": format!("https://huggingface.co/{prefix}{id}"),
        "languages": langs,
        "tasks": tasks,
        "license": classify_declared(&declared_licenses).to_json(),
        "declared_licenses": declared_licenses,
        "derived_from": derived.iter().map(|(id, how)| json!({ "id": id, "how": how })).collect::<Vec<_>>(),
        "trained_on": trained_on,
        "downloads": info.get("downloads"),
        "likes": info.get("likes"),
        "last_modified": info.get("lastModified"),
    });
    // Custom terms, as written: `license_link` may be a path inside the repo.
    for field in ["license_name", "license_link", "license_details"] {
        let text = strings(card.get(field)).join(", ");
        if !text.is_empty() {
            rec[field] = json!(text);
        }
    }
    let sources = strings(card.get("source_datasets"));
    if kind == "dataset" && !sources.is_empty() {
        rec["source_datasets"] = json!(sources);
    }
    // `gated` is false, "auto" or "manual"; keep one type.
    match &info["gated"] {
        Json::Bool(false) => rec["gated"] = json!("no"),
        Json::String(how) => rec["gated"] = json!(how),
        _ => {}
    }
    if let Some(sha) = info["sha"].as_str() {
        rec["revision"] = json!(sha);
    }
    // Kept so the language rule can be re-checked without a new fetch.
    if !ignored.is_empty() {
        rec["ignored_language_tags"] = json!(ignored);
    }
    sanitize_refs(&mut rec);
    fix_waxal_languages(&mut rec);
    rec
}

/// Replace the wrong language codes that WAXAL and repos trained on it use (see
/// [`crate::codes::WAXAL_CODES`]). Maasai models trained on other data keep `mas`. Models
/// trained on WAXAL and on real Maasai data would be mislabelled; none is known. Safe to
/// apply twice.
pub fn fix_waxal_languages(rec: &mut Json) {
    let id = rec["id"].as_str().unwrap_or_default();
    let from_waxal = is_waxal_dataset(id)
        || id.starts_with("waxal-benchmarking/")
        || strings(rec.get("trained_on"))
            .iter()
            .any(|d| is_waxal_dataset(d));
    if from_waxal {
        let langs: BTreeSet<String> = strings(rec.get("languages"))
            .iter()
            .map(|l| fix_waxal_code(l).to_string())
            .collect();
        rec["languages"] = json!(langs);
    }
}

/// Whether a record is really for the language it was found under. Hugging Face's filter
/// matches any tag, so a search for `rag` mostly returns retrieval-augmented generation.
fn is_for(rec: &Json, iso3: &str) -> bool {
    strings(rec.get("languages")).iter().any(|l| l == iso3)
}

/// Fields requested from list endpoints. Asking for only these (instead of `full=true`)
/// keeps responses small: `full` includes every repo's file listing.
const MODEL_FIELDS: &[&str] = &[
    "pipeline_tag",
    "tags",
    "cardData",
    "downloads",
    "likes",
    "lastModified",
    "gated",
    "sha",
];
const DATASET_FIELDS: &[&str] = &[
    "tags",
    "cardData",
    "downloads",
    "likes",
    "lastModified",
    "gated",
    "sha",
];
/// Responses above this are refused. Large, but bounded.
const MAX_BODY: u64 = 256 * 1024 * 1024;
const RETRIES: u32 = 4;
/// Longest one request may take. Without it, a connection that dies while the computer sleeps
/// is waited on forever.
const TIMEOUT: Duration = Duration::from_secs(180);
/// Wait at least this long after HTTP 429: Hugging Face counts requests over minutes.
const RATE_LIMIT_WAIT: u64 = 60;
/// `resolve_lineage` saves after this many fetched records.
const SAVE_EVERY: usize = 200;

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into()
}

/// Whether asking again may work: network errors, 429 and 5xx, but not other HTTP errors.
fn is_temporary(e: &anyhow::Error) -> bool {
    !matches!(
        e.downcast_ref::<ureq::Error>(),
        Some(ureq::Error::StatusCode(code)) if *code < 500 && *code != 429
    )
}

fn expand(fields: &[&str]) -> String {
    fields.iter().map(|f| format!("&expand={f}")).collect()
}

/// GET a JSON page. Returns the body and the next-page URL from the `Link` header, if any.
/// Retries with backoff on network errors, 429 and 5xx.
fn get_page(agent: &ureq::Agent, url: &str) -> Result<(Json, Option<String>)> {
    let mut attempt = 0;
    loop {
        // Deliberately unauthenticated: the atlas uses only metadata anyone can fetch, so
        // every number is reproducible and nothing private can enter the store.
        let outcome =
            agent
                .get(url)
                .call()
                .map_err(anyhow::Error::from)
                .and_then(|mut response| {
                    let next = response
                        .headers()
                        .get("link")
                        .and_then(|v| v.to_str().ok())
                        .and_then(next_link);
                    let body = response
                        .body_mut()
                        .with_config()
                        .limit(MAX_BODY)
                        .read_json::<Json>()?;
                    Ok((body, next))
                });
        match outcome {
            Ok(page) => return Ok(page),
            Err(e) => {
                attempt += 1;
                if !is_temporary(&e) || attempt > RETRIES {
                    return Err(e.context(format!("GET {url}")));
                }
                let limited = matches!(
                    e.downcast_ref::<ureq::Error>(),
                    Some(ureq::Error::StatusCode(429))
                );
                let wait = 2u64
                    .pow(attempt)
                    .max(if limited { RATE_LIMIT_WAIT } else { 0 });
                eprintln!("    retry {attempt}/{RETRIES} in {wait}s: {e}");
                sleep(Duration::from_secs(wait));
            }
        }
    }
}

/// Parse `<https://...>; rel="next"` out of a Link header.
fn next_link(header: &str) -> Option<String> {
    header.split(',').find_map(|part| {
        let (url, params) = part.split_once(';')?;
        params.contains("rel=\"next\"").then(|| {
            url.trim()
                .trim_start_matches('<')
                .trim_end_matches('>')
                .to_string()
        })
    })
}

/// Follow pagination until `max` items or no next page.
fn list_all(agent: &ureq::Agent, first: String, max: usize) -> Result<Vec<Json>> {
    let mut items = Vec::new();
    let mut url = Some(first);
    while let Some(u) = url {
        let (page, next) = get_page(agent, &u)?;
        items.extend(page.as_array().cloned().unwrap_or_default());
        if items.len() >= max {
            if items.len() > max || next.is_some() {
                eprintln!("    CUT OFF at {max} results, raise --limit to get the rest: {u}");
            }
            items.truncate(max);
            break;
        }
        url = next;
    }
    Ok(items)
}

pub(crate) fn get_json(agent: &ureq::Agent, url: &str) -> Result<Json> {
    get_page(agent, url).map(|(body, _)| body)
}

/// Note that `rec` was requested as `old`: Hugging Face redirects the old names of renamed
/// repos, and names in a different case, to the current one. Cards keep the old name.
fn add_alias(rec: &mut Json, old: &str) {
    let mut names: BTreeSet<String> = strings(rec.get("renamed_from")).into_iter().collect();
    names.insert(old.to_string());
    rec["renamed_from"] = json!(names);
}

/// Point `derived_from` and `trained_on` at the current names of renamed repos, so they link
/// to the fetched record instead of a stub that looks unavailable.
fn follow_renames(records: &mut [Json]) {
    let current: BTreeMap<(String, String), String> = records
        .iter()
        .flat_map(|r| {
            let (kind, id) = key(r);
            strings(r.get("renamed_from"))
                .into_iter()
                .map(move |old| ((kind.clone(), old), id.clone()))
        })
        .collect();
    let now = |kind: &str, id: &str| {
        current
            .get(&(kind.to_string(), id.to_string()))
            .cloned()
            .unwrap_or_else(|| id.to_string())
    };
    for r in records.iter_mut() {
        let own = r["id"].as_str().unwrap_or_default().to_string();
        if let Some(bases) = r["derived_from"].as_array().cloned() {
            let mut kept: BTreeMap<String, Json> = BTreeMap::new();
            for mut base in bases {
                let id = now("model", base["id"].as_str().unwrap_or_default());
                // A card naming its own old name isn't derived from itself.
                if id != own || base["id"] == json!(own) {
                    base["id"] = json!(id);
                    kept.entry(id).or_insert(base);
                }
            }
            r["derived_from"] = kept.into_values().collect();
        }
        let data: BTreeSet<String> = strings(r.get("trained_on"))
            .iter()
            .map(|d| now("dataset", d))
            .collect();
        r["trained_on"] = json!(data);
    }
}

/// Add a fetched record. A record seen again replaces the earlier one (newest metadata
/// wins); only the language set is unioned, because each language query adds the language
/// it was found under.
fn merge(seen: &mut BTreeMap<(String, String), Json>, mut rec: Json) {
    let key = (
        rec["kind"].as_str().unwrap_or_default().to_string(),
        rec["id"].as_str().unwrap_or_default().to_string(),
    );
    if let Some(existing) = seen.get(&key) {
        let mut langs: BTreeSet<String> = strings(existing.get("languages")).into_iter().collect();
        langs.extend(strings(rec.get("languages")));
        rec["languages"] = json!(langs);
        for old in strings(existing.get("renamed_from")) {
            add_alias(&mut rec, &old);
        }
    }
    seen.insert(key, rec);
}

pub(crate) fn write_jsonl(path: &Path, records: impl IntoIterator<Item = Json>) -> Result<usize> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::File::create(path)?;
    let mut n = 0;
    for rec in records {
        writeln!(file, "{}", serde_json::to_string(&rec)?)?;
        n += 1;
    }
    Ok(n)
}

pub fn read_jsonl(path: impl AsRef<Path>) -> Result<Vec<Json>> {
    let path = path.as_ref();
    let text = fs::read_to_string(path).with_context(|| format!("reading {path:?}"))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(Into::into))
        .collect()
}

fn key(rec: &Json) -> (String, String) {
    (
        rec["kind"].as_str().unwrap_or_default().to_string(),
        rec["id"].as_str().unwrap_or_default().to_string(),
    )
}

fn progress_path(out: &Path) -> std::path::PathBuf {
    out.with_extension("progress")
}

/// Fetch metadata for one language: every query tag, models and datasets.
fn fetch_language(agent: &ureq::Agent, iso3: &str, max_per_tag: usize) -> Result<Vec<Json>> {
    let page = max_per_tag.min(1000);
    let root = api();
    let mut records = Vec::new();
    for tag in query_tags(iso3) {
        let models = format!(
            "{root}/models?filter={tag}&limit={page}{}",
            expand(MODEL_FIELDS)
        );
        for info in list_all(agent, models, max_per_tag)? {
            records.push(normalise("model", &info));
        }
        let datasets = format!(
            "{root}/datasets?filter=language:{tag}&limit={page}{}",
            expand(DATASET_FIELDS)
        );
        for info in list_all(agent, datasets, max_per_tag)? {
            records.push(normalise("dataset", &info));
        }
        sleep(Duration::from_millis(200));
    }
    records.retain(|r| is_for(r, iso3));
    Ok(records)
}

#[derive(Debug)]
pub struct FetchReport {
    pub records: usize,
    pub fetched: usize,
    pub skipped_done: usize,
    pub failed: Vec<String>,
}

/// Query HF for each language and write normalised JSONL.
///
/// Saves after every language and records finished languages in `<out>.progress`, so an
/// interrupted run resumes where it stopped. A language that keeps failing is reported and
/// skipped, not fatal; re-running retries it. `fresh` ignores earlier progress.
pub fn fetch(
    iso3_codes: &[String],
    out: impl AsRef<Path>,
    max_per_tag: usize,
    fresh: bool,
) -> Result<FetchReport> {
    let out = out.as_ref();
    let progress = progress_path(out);
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeMap<(String, String), Json> = BTreeMap::new();
    if !fresh && out.exists() {
        for mut rec in read_jsonl(out)? {
            fix_waxal_languages(&mut rec);
            seen.insert(key(&rec), rec);
        }
        if let Ok(text) = fs::read_to_string(&progress) {
            done.extend(
                text.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from),
            );
        }
    } else if progress.exists() {
        fs::remove_file(&progress)?;
    }

    let agent = agent();
    let (mut fetched, mut skipped_done, mut failed) = (0, 0, Vec::new());
    let total = iso3_codes.len();
    for (i, iso3) in iso3_codes.iter().enumerate() {
        if done.contains(iso3) {
            skipped_done += 1;
            continue;
        }
        match fetch_language(&agent, iso3, max_per_tag) {
            Ok(records) => {
                let n = records.len();
                for rec in records {
                    merge(&mut seen, rec);
                }
                write_jsonl(out, seen.values().cloned())?;
                let mut file = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&progress)?;
                writeln!(file, "{iso3}")?;
                fetched += 1;
                eprintln!(
                    "  [{}/{total}] {iso3}: {n} hits, {} records total",
                    i + 1,
                    seen.len()
                );
            }
            Err(e) => {
                eprintln!(
                    "  [{}/{total}] {iso3}: FAILED, will retry on next run: {e:#}",
                    i + 1
                );
                failed.push(iso3.clone());
            }
        }
    }
    write_jsonl(out, seen.values().cloned())?;
    Ok(FetchReport {
        records: seen.len(),
        fetched,
        skipped_done,
        failed,
    })
}

/// Why a referenced repo couldn't be fetched. Requests are unauthenticated, and Hugging Face
/// answers those with 401 for repos that don't exist as well as for private ones (it doesn't
/// reveal which private repos exist). Gated repos' metadata is public, so gating isn't a
/// cause here. Either way the repo isn't public, which is all the atlas can use.
fn unavailable_reason(e: &anyhow::Error) -> String {
    match e.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(401)) => {
            "not public: deleted, renamed or private (401)".to_string()
        }
        Some(ureq::Error::StatusCode(403)) => "access denied (403)".to_string(),
        Some(ureq::Error::StatusCode(404)) => {
            "not found: deleted, renamed or private (404)".to_string()
        }
        _ => format!("{e:#}"),
    }
}

#[derive(Debug, Default)]
pub struct ResolveReport {
    pub models: usize,
    pub datasets: usize,
    pub unavailable: usize,
    /// Still failing for a temporary reason (rate limit, network) after every round. Not
    /// evidence that the repo is unavailable; running again retries them.
    pub failed: Vec<String>,
}

/// Fetch base models and training datasets that are referenced but missing, so licence
/// inheritance can be checked. Follows base models until none are missing (up to
/// `max_rounds`). IDs that fail once (deleted, renamed or private) aren't requested
/// again; they stay as stubs and the queries report them as INCOMPLETE. Temporary failures
/// are retried in the next round and reported if they never succeed.
pub fn resolve_lineage(path: impl AsRef<Path>, max_rounds: usize) -> Result<ResolveReport> {
    let path = path.as_ref();
    let agent = agent();
    let mut records: BTreeMap<(String, String), Json> = read_jsonl(path)?
        .into_iter()
        .map(|r| (key(&r), r))
        .collect();
    let mut report = ResolveReport::default();
    let mut unavailable: BTreeSet<(String, String)> = BTreeSet::new();
    let mut unsaved = 0;
    for _ in 0..max_rounds {
        report.failed.clear();
        let mut missing: BTreeSet<(String, String)> = BTreeSet::new();
        for r in records.values() {
            for d in r["derived_from"].as_array().into_iter().flatten() {
                if let Some(id) = d["id"].as_str() {
                    missing.insert(("model".to_string(), id.to_string()));
                }
            }
            for id in strings(r.get("trained_on")) {
                missing.insert(("dataset".to_string(), id));
            }
        }
        let aliases: BTreeSet<(String, String)> = records
            .iter()
            .flat_map(|((kind, _), r)| {
                strings(r.get("renamed_from"))
                    .into_iter()
                    .map(move |old| (kind.clone(), old))
            })
            .collect();
        missing.retain(|k| {
            !records.contains_key(k) && !aliases.contains(k) && !unavailable.contains(k)
        });
        // Base-model references that can't be repo IDs are never requested.
        for k in missing.iter().filter(|(_, id)| !is_repo_id(id)) {
            eprintln!("  unavailable {} {}: not a Hugging Face repo ID", k.0, k.1);
            unavailable.insert(k.clone());
        }
        missing.retain(|(_, id)| is_repo_id(id));
        if missing.is_empty() {
            break;
        }
        for (kind, id) in missing {
            let url = format!("{}/{}s/{id}", api(), kind);
            match get_json(&agent, &url) {
                Ok(info) => {
                    let mut rec = normalise(&kind, &info);
                    let current = key(&rec);
                    if current.1 != id {
                        add_alias(&mut rec, &id);
                    }
                    merge(&mut records, rec);
                    if kind == "model" {
                        report.models += 1
                    } else {
                        report.datasets += 1
                    }
                    unsaved += 1;
                    if unsaved >= SAVE_EVERY {
                        write_jsonl(path, records.values().cloned())?;
                        unsaved = 0;
                    }
                }
                Err(e) if is_temporary(&e) => {
                    eprintln!("  failed {kind} {id}, will retry: {e:#}");
                    report.failed.push(format!("{kind} {id}"));
                }
                Err(e) => {
                    eprintln!("  unavailable {kind} {id}: {}", unavailable_reason(&e));
                    unavailable.insert((kind, id));
                }
            }
        }
        write_jsonl(path, records.values().cloned())?;
    }
    report.unavailable = unavailable.len();
    write_jsonl(path, records.into_values())?;
    Ok(report)
}

fn upsert(label: &str) -> String {
    format!(
        "UNWIND $rows AS r
MERGE (a:{label} {{id: r.id}})
SET a.url = r.url, a.downloads = r.downloads, a.likes = r.likes,
    a.last_modified = r.last_modified, a.stub = false,
    a.language_count = size(r.languages),
    a.declared_licenses = r.declared_licenses, a.license_name = r.license_name,
    a.license_link = r.license_link, a.license_details = r.license_details,
    a.source_datasets = r.source_datasets, a.gated = r.gated, a.revision = r.revision,
    a.unresolvable_refs = r.unresolvable_refs
MERGE (lic:License {{id: r.license.id}})
SET lic.commercial = r.license.commercial, lic.derivatives = r.license.derivatives,
    lic.family = r.license.family
MERGE (a)-[:LICENSED_AS]->(lic)"
    )
}

fn covers(label: &str) -> String {
    format!(
        "UNWIND $rows AS r
UNWIND r.languages AS iso
MATCH (a:{label} {{id: r.id}})
MATCH (l:Language {{iso: iso}})
MERGE (a)-[:COVERS]->(l)"
    )
}

fn tasks(label: &str) -> String {
    format!(
        "UNWIND $rows AS r
UNWIND r.tasks AS task
MATCH (a:{label} {{id: r.id}})
MERGE (t:Task {{name: task}})
MERGE (a)-[:FOR_TASK]->(t)"
    )
}

const DERIVED: &str = "
UNWIND $rows AS r
UNWIND r.derived_from AS base
MATCH (m:Model {id: r.id})
MERGE (b:Model {id: base.id})
ON CREATE SET b.stub = true, b.url = 'https://huggingface.co/' + base.id
MERGE (m)-[d:DERIVED_FROM]->(b)
SET d.how = base.how
";

const TRAINED_ON: &str = "
UNWIND $rows AS r
UNWIND r.trained_on AS ds
MATCH (m:Model {id: r.id})
MERGE (d:Dataset {id: ds})
ON CREATE SET d.stub = true, d.url = 'https://huggingface.co/datasets/' + ds
MERGE (m)-[:TRAINED_ON]->(d)
";

#[derive(Debug)]
pub struct LoadReport {
    pub models: usize,
    pub datasets: usize,
}

pub fn load_records(store: &mut Store, records: &[Json]) -> Result<LoadReport> {
    // Re-classify licences from their IDs, so classification changes apply to existing
    // snapshots without a new fetch. Snapshots up to v1.1.0 have no `declared_licenses`, only
    // the first licence each card listed; the property stays missing for them.
    let mut records: Vec<Json> = records
        .iter()
        .cloned()
        .map(|mut r| {
            let ids = match r.get("declared_licenses") {
                Some(declared) => strings(Some(declared)),
                None => strings(r["license"].get("id")),
            };
            r["license"] = classify_declared(&ids).to_json();
            sanitize_refs(&mut r);
            fix_waxal_languages(&mut r);
            fix_wrong_tasks(&mut r);
            r
        })
        .collect();
    follow_renames(&mut records);
    let (models, datasets): (Vec<Json>, Vec<Json>) =
        records.into_iter().partition(|r| r["kind"] == "model");
    for (label, rows) in [("Model", &models), ("Dataset", &datasets)] {
        store.write_batches(&upsert(label), rows, 500)?;
        store.write_batches(&covers(label), rows, 500)?;
        store.write_batches(&tasks(label), rows, 500)?;
    }
    store.write_batches(DERIVED, &models, 500)?;
    store.write_batches(TRAINED_ON, &models, 500)?;
    Ok(LoadReport {
        models: models.len(),
        datasets: datasets.len(),
    })
}

pub fn load(store: &mut Store, jsonl: impl AsRef<Path>) -> Result<LoadReport> {
    load_records(store, &read_jsonl(jsonl)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_ids() {
        for ok in [
            "squad",
            "google/fleurs",
            "Sunbird/salt",
            "mozilla-foundation/common_voice_17_0",
            "jq/whisper-large-v3-salt-plus-xog-myx-kin-swa",
            "a/model.v2",
        ] {
            assert!(is_repo_id(ok), "{ok}");
        }
        for bad in [
            "datasets/amoral-r1.json",
            "datasets/foo",
            "data/train.jsonl",
            "train.csv",
            "https://example.com/x",
            "./local",
            "a/b/c",
            "",
            "a b/c",
        ] {
            assert!(!is_repo_id(bad), "{bad}");
        }
    }

    #[test]
    fn tags_that_only_look_like_languages_are_ignored() {
        let case = |info: Json| {
            let rec = normalise("model", &info);
            (
                rec["languages"].clone(),
                rec["ignored_language_tags"].clone(),
            )
        };
        // Retrieval-augmented generation isn't Logooli, and `mcp` isn't Makaa.
        assert_eq!(
            case(
                json!({ "id": "a/whisper-rag", "tags": ["onnx", "rag", "mcp"],
                         "cardData": { "tags": ["rag", "mcp"] } })
            ),
            (json!([]), json!(["mcp", "rag"]))
        );
        // A declared language wins over stray tags, whoever added them.
        assert_eq!(
            case(json!({ "id": "a/b", "tags": ["en", "ifm"],
                         "cardData": { "language": ["en"], "tags": ["ifm"] } })),
            (json!(["eng"]), json!(["ifm"]))
        );
        // Architecture tags added by Hugging Face.
        assert_eq!(
            case(json!({ "id": "a/led-base", "tags": ["led"] })),
            (json!([]), json!(["led"]))
        );
        // Really Logooli, also when the author repeats the code as a tag.
        assert_eq!(
            case(json!({ "id": "a/logooli", "tags": ["rag"],
                         "cardData": { "language": "rag", "tags": ["rag"] } })),
            (json!(["rag"]), Json::Null)
        );
        // No card language: codes Hugging Face inferred still count.
        assert_eq!(
            case(json!({ "id": "Helsinki-NLP/opus-mt-en-lg", "tags": ["en", "lg"] })),
            (json!(["eng", "lug"]), Json::Null)
        );
        // Datasets use explicit tags.
        let ds = normalise(
            "dataset",
            &json!({ "id": "a/d", "tags": ["language:lg", "rag"] }),
        );
        assert_eq!(ds["languages"], json!(["lug"]));
        assert!(is_for(&ds, "lug") && !is_for(&ds, "rag"));
    }

    #[test]
    fn waxal_codes_are_corrected_only_for_waxal() {
        let langs = |id: &str, data: &str| {
            normalise(
                "model",
                &json!({ "id": id, "tags": [format!("dataset:{data}")],
                         "cardData": { "language": ["mas", "sog", "lg"] } }),
            )["languages"]
                .clone()
        };
        assert_eq!(
            langs("a/b", "google/WaxalNLP"),
            json!(["lug", "myx", "xog"])
        );
        assert_eq!(
            langs("waxal-benchmarking/m", "x/y"),
            json!(["lug", "myx", "xog"])
        );
        assert_eq!(langs("a/b", "Anv-ke/Maasai"), json!(["lug", "mas", "sog"]));
        assert_eq!(query_tags("myx"), vec!["myx", "mas"]);
    }

    #[test]
    fn wrong_task_tags_are_corrected_only_for_listed_models() {
        let tasks = |kind: &str, id: &str, tasks: Json| {
            let mut rec = json!({ "kind": kind, "id": id, "tasks": tasks });
            fix_wrong_tasks(&mut rec);
            fix_wrong_tasks(&mut rec);
            rec["tasks"].clone()
        };
        let slid = "UBC-NLP/Simba-SLID-49";
        assert_eq!(
            tasks("model", slid, json!(["asr"])),
            json!(["audio-classification"])
        );
        assert_eq!(tasks("dataset", slid, json!(["asr"])), json!(["asr"]));
        assert_eq!(tasks("model", "a/b", json!(["asr"])), json!(["asr"]));
    }

    #[test]
    fn every_declared_licence_and_custom_term_is_kept() {
        let rec = normalise(
            "dataset",
            &json!({
                "id": "a/d", "gated": "manual", "sha": "abc123",
                "tags": ["license:cc-by-4.0", "license:cc-by-nc-4.0"],
                "cardData": { "license": ["CC-BY-4.0", "cc-by-nc-4.0", "cc-by-4.0"],
                              "license_name": "my-terms", "license_link": "LICENSE",
                              "source_datasets": ["extended|squad"] }
            }),
        );
        assert_eq!(
            rec["declared_licenses"],
            json!(["cc-by-4.0", "cc-by-nc-4.0"])
        );
        assert_eq!(rec["license"]["id"], "cc-by-4.0 + cc-by-nc-4.0");
        assert_eq!(rec["license"]["commercial"], Json::Null);
        assert_eq!(rec["license_name"], "my-terms");
        assert_eq!(rec["license_link"], "LICENSE");
        assert_eq!(rec["source_datasets"], json!(["extended|squad"]));
        assert_eq!(rec["gated"], "manual");
        assert_eq!(rec["revision"], "abc123");

        // Without a card licence, every licence tag counts.
        let tagged = normalise(
            "dataset",
            &json!({ "id": "a/t", "gated": false, "tags": ["license:mit", "license:other"] }),
        );
        assert_eq!(tagged["declared_licenses"], json!(["mit", "other"]));
        assert_eq!(tagged["license"]["commercial"], Json::Null);
        assert_eq!(tagged["gated"], "no");

        let none = normalise("model", &json!({ "id": "a/n", "tags": [] }));
        assert_eq!(none["declared_licenses"], json!([]));
        assert_eq!(none["license"]["id"], "unknown");
        assert!(none.get("gated").is_none());
    }

    #[test]
    fn renamed_repos_are_linked_under_their_current_name() {
        let mut seen = BTreeMap::new();
        let mut base = json!({ "kind": "model", "id": "new/base", "languages": [] });
        add_alias(&mut base, "old/base");
        merge(&mut seen, base);
        // Seen again without the old name: it is kept.
        merge(
            &mut seen,
            json!({ "kind": "model", "id": "new/base", "languages": [],
                    "derived_from": [{ "id": "old/base", "how": "base" }] }),
        );
        let mut data = json!({ "kind": "dataset", "id": "org/multi_nli" });
        add_alias(&mut data, "multi_nli");
        let mut records: Vec<Json> = seen.into_values().collect();
        records.push(data);
        records.push(json!({ "kind": "model", "id": "a/m",
            "derived_from": [{ "id": "old/base", "how": "finetune" }],
            "trained_on": ["multi_nli", "org/multi_nli", "other"] }));
        follow_renames(&mut records);
        assert_eq!(records[0]["derived_from"], json!([]), "not its own base");
        assert_eq!(
            records[2]["derived_from"],
            json!([{ "id": "new/base", "how": "finetune" }])
        );
        assert_eq!(records[2]["trained_on"], json!(["org/multi_nli", "other"]));
    }

    #[test]
    fn local_files_are_not_loaded_as_datasets() {
        let rec = normalise(
            "model",
            &json!({
                "id": "a/m", "tags": ["dataset:datasets/train.jsonl", "dataset:google/fleurs", "license:mit"],
                "cardData": { "language": ["lg"] }
            }),
        );
        assert_eq!(rec["trained_on"], json!(["google/fleurs"]));
        assert_eq!(rec["unresolvable_refs"], json!(["datasets/train.jsonl"]));
    }

    #[test]
    fn refetched_record_replaces_metadata_and_unions_languages() {
        let mut seen = BTreeMap::new();
        merge(
            &mut seen,
            json!({ "kind": "model", "id": "a/b", "languages": ["lug"], "license": { "id": "mit" } }),
        );
        merge(
            &mut seen,
            json!({ "kind": "model", "id": "a/b", "languages": ["ach"], "license": { "id": "cc-by-nc-4.0" } }),
        );
        let rec = &seen[&("model".to_string(), "a/b".to_string())];
        assert_eq!(rec["license"]["id"], "cc-by-nc-4.0");
        assert_eq!(rec["languages"], json!(["ach", "lug"]));
    }
}
