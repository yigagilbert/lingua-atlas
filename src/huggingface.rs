//! Fetch Hugging Face Hub metadata for a set of languages, then load it into the graph.
//!
//! Two steps so builds are reproducible offline:
//! 1. [`fetch`] calls the public HF Hub API and writes normalised records to JSONL.
//! 2. [`load`] reads the JSONL and writes the graph (no network).
//!
//! Creates:
//! - `(:Model {id, url, downloads, likes, last_modified, stub})`, same for `:Dataset`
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

use crate::codes::{query_tags, to_iso3};
use crate::db::Store;
use crate::licenses::classify;

/// HF Hub API root. `HF_ENDPOINT` overrides the host (the variable HF's own tools use for
/// mirrors), e.g. `HF_ENDPOINT=https://hf-mirror.com`.
fn api() -> String {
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

const NOT_LANGUAGE_TAGS: &[&str] = &[
    "jax", "tf", "onnx", "gguf", "mlx", "awq", "gptq", "peft", "ctc",
];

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

/// Turn one HF API record into an atlas record. `kind` is "model" or "dataset".
pub fn normalise(kind: &str, info: &Json, queried_iso3: Option<&str>) -> Json {
    let id = info["id"]
        .as_str()
        .or(info["modelId"].as_str())
        .unwrap_or_default();
    let tags = strings(info.get("tags"));
    let card = info.get("cardData").cloned().unwrap_or(Json::Null);

    let mut langs: BTreeSet<String> = strings(card.get("language"))
        .iter()
        .filter_map(|t| to_iso3(t))
        .collect();
    langs.extend(
        tags.iter()
            .filter(|t| t.starts_with("language:"))
            .filter_map(|t| to_iso3(t)),
    );
    if langs.is_empty() {
        langs.extend(
            tags.iter()
                .filter(|t| (2..=3).contains(&t.len()) && t.chars().all(|c| c.is_ascii_lowercase()))
                .filter(|t| !NOT_LANGUAGE_TAGS.contains(&t.as_str()))
                .filter_map(|t| to_iso3(t)),
        );
    }
    if let Some(q) = queried_iso3 {
        langs.insert(q.to_string());
    }

    let license_id = card["license"].as_str().map(String::from).or_else(|| {
        tags.iter()
            .find_map(|t| t.strip_prefix("license:").map(String::from))
    });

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
    json!({
        "kind": kind,
        "id": id,
        "url": format!("https://huggingface.co/{prefix}{id}"),
        "languages": langs,
        "tasks": tasks,
        "license": classify(license_id.as_deref()).to_json(),
        "derived_from": derived.iter().map(|(id, how)| json!({ "id": id, "how": how })).collect::<Vec<_>>(),
        "trained_on": trained_on,
        "downloads": info.get("downloads"),
        "likes": info.get("likes"),
        "last_modified": info.get("lastModified"),
    })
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
];
const DATASET_FIELDS: &[&str] = &["tags", "cardData", "downloads", "likes", "lastModified"];
/// Responses above this are refused. Large, but bounded.
const MAX_BODY: u64 = 256 * 1024 * 1024;
const RETRIES: u32 = 4;

fn expand(fields: &[&str]) -> String {
    fields.iter().map(|f| format!("&expand={f}")).collect()
}

/// GET a JSON page. Returns the body and the next-page URL from the `Link` header, if any.
/// Retries with backoff on network errors, 429 and 5xx.
fn get_page(agent: &ureq::Agent, url: &str, token: Option<&str>) -> Result<(Json, Option<String>)> {
    let mut attempt = 0;
    loop {
        let mut request = agent.get(url);
        if let Some(t) = token {
            request = request.header("Authorization", &format!("Bearer {t}"));
        }
        let outcome = request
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
                let retryable = !matches!(
                    e.downcast_ref::<ureq::Error>(),
                    Some(ureq::Error::StatusCode(code)) if *code < 500 && *code != 429
                );
                attempt += 1;
                if !retryable || attempt > RETRIES {
                    return Err(e.context(format!("GET {url}")));
                }
                let wait = 2u64.pow(attempt);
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
fn list_all(
    agent: &ureq::Agent,
    first: String,
    token: Option<&str>,
    max: usize,
) -> Result<Vec<Json>> {
    let mut items = Vec::new();
    let mut url = Some(first);
    while let Some(u) = url {
        let (page, next) = get_page(agent, &u, token)?;
        items.extend(page.as_array().cloned().unwrap_or_default());
        if items.len() >= max {
            items.truncate(max);
            break;
        }
        url = next;
    }
    Ok(items)
}

fn get_json(agent: &ureq::Agent, url: &str, token: Option<&str>) -> Result<Json> {
    get_page(agent, url, token).map(|(body, _)| body)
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
    }
    seen.insert(key, rec);
}

fn write_jsonl(path: &Path, records: impl IntoIterator<Item = Json>) -> Result<usize> {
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
fn fetch_language(
    agent: &ureq::Agent,
    iso3: &str,
    max_per_tag: usize,
    token: Option<&str>,
) -> Result<Vec<Json>> {
    let page = max_per_tag.min(1000);
    let root = api();
    let mut records = Vec::new();
    for tag in query_tags(iso3) {
        let models = format!(
            "{root}/models?filter={tag}&limit={page}{}",
            expand(MODEL_FIELDS)
        );
        for info in list_all(agent, models, token, max_per_tag)? {
            records.push(normalise("model", &info, Some(iso3)));
        }
        let datasets = format!(
            "{root}/datasets?filter=language:{tag}&limit={page}{}",
            expand(DATASET_FIELDS)
        );
        for info in list_all(agent, datasets, token, max_per_tag)? {
            records.push(normalise("dataset", &info, Some(iso3)));
        }
        sleep(Duration::from_millis(200));
    }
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
    token: Option<&str>,
    fresh: bool,
) -> Result<FetchReport> {
    let out = out.as_ref();
    let progress = progress_path(out);
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeMap<(String, String), Json> = BTreeMap::new();
    if !fresh && out.exists() {
        for rec in read_jsonl(out)? {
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

    let agent = ureq::Agent::new_with_defaults();
    let (mut fetched, mut skipped_done, mut failed) = (0, 0, Vec::new());
    let total = iso3_codes.len();
    for (i, iso3) in iso3_codes.iter().enumerate() {
        if done.contains(iso3) {
            skipped_done += 1;
            continue;
        }
        match fetch_language(&agent, iso3, max_per_tag, token) {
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

fn unavailable_reason(e: &anyhow::Error) -> String {
    match e.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(401)) => "gated or private (401)".to_string(),
        Some(ureq::Error::StatusCode(403)) => "access denied (403)".to_string(),
        Some(ureq::Error::StatusCode(404)) => "not found, deleted or renamed (404)".to_string(),
        _ => format!("{e:#}"),
    }
}

#[derive(Debug, Default)]
pub struct ResolveReport {
    pub models: usize,
    pub datasets: usize,
    pub unavailable: usize,
}

/// Fetch base models and training datasets that are referenced but missing, so licence
/// inheritance can be checked. Follows base models until none are missing (up to
/// `max_rounds`). IDs that fail once (deleted, renamed, private or gated) aren't requested
/// again; they stay as stubs and the queries report them as INCOMPLETE.
pub fn resolve_lineage(
    path: impl AsRef<Path>,
    max_rounds: usize,
    token: Option<&str>,
) -> Result<ResolveReport> {
    let path = path.as_ref();
    let agent = ureq::Agent::new_with_defaults();
    let mut records: BTreeMap<(String, String), Json> = read_jsonl(path)?
        .into_iter()
        .map(|r| (key(&r), r))
        .collect();
    let mut report = ResolveReport::default();
    let mut unavailable: BTreeSet<(String, String)> = BTreeSet::new();
    for _ in 0..max_rounds {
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
        missing.retain(|k| !records.contains_key(k) && !unavailable.contains(k));
        if missing.is_empty() {
            break;
        }
        for (kind, id) in missing {
            let url = format!("{}/{}s/{id}", api(), kind);
            match get_json(&agent, &url, token) {
                Ok(info) => {
                    records.insert((kind.clone(), id), normalise(&kind, &info, None));
                    if kind == "model" {
                        report.models += 1
                    } else {
                        report.datasets += 1
                    }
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
    a.language_count = size(r.languages)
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
    // snapshots without a new fetch.
    let records: Vec<Json> = records
        .iter()
        .cloned()
        .map(|mut r| {
            let id = r["license"]["id"].as_str().map(String::from);
            r["license"] = classify(id.as_deref()).to_json();
            r
        })
        .collect();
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
