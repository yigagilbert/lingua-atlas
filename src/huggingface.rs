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

const API: &str = "https://huggingface.co/api";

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

fn get_json(agent: &ureq::Agent, url: &str, token: Option<&str>) -> Result<Json> {
    let mut request = agent.get(url);
    if let Some(t) = token {
        request = request.header("Authorization", &format!("Bearer {t}"));
    }
    let mut response = request.call().with_context(|| format!("GET {url}"))?;
    Ok(response.body_mut().read_json::<Json>()?)
}

fn merge(seen: &mut BTreeMap<(String, String), Json>, rec: Json) {
    let key = (
        rec["kind"].as_str().unwrap_or_default().to_string(),
        rec["id"].as_str().unwrap_or_default().to_string(),
    );
    if let Some(existing) = seen.get_mut(&key) {
        let mut langs: BTreeSet<String> = strings(existing.get("languages")).into_iter().collect();
        langs.extend(strings(rec.get("languages")));
        existing["languages"] = json!(langs);
    } else {
        seen.insert(key, rec);
    }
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

/// Query HF for each language and write normalised JSONL. Returns records written.
pub fn fetch(
    iso3_codes: &[String],
    out: impl AsRef<Path>,
    limit: usize,
    token: Option<&str>,
) -> Result<usize> {
    let agent = ureq::Agent::new_with_defaults();
    let mut seen = BTreeMap::new();
    for iso3 in iso3_codes {
        for tag in query_tags(iso3) {
            let models = get_json(
                &agent,
                &format!("{API}/models?filter={tag}&full=true&cardData=true&limit={limit}"),
                token,
            )?;
            for info in models.as_array().into_iter().flatten() {
                merge(&mut seen, normalise("model", info, Some(iso3)));
            }
            let datasets = get_json(
                &agent,
                &format!("{API}/datasets?filter=language:{tag}&full=true&limit={limit}"),
                token,
            )?;
            for info in datasets.as_array().into_iter().flatten() {
                merge(&mut seen, normalise("dataset", info, Some(iso3)));
            }
            sleep(Duration::from_millis(200));
        }
        eprintln!("  {iso3}: {} records so far", seen.len());
    }
    write_jsonl(out.as_ref(), seen.into_values())
}

/// Fetch base models that are referenced but missing, so license inheritance is checkable.
pub fn resolve_lineage(path: impl AsRef<Path>, depth: usize, token: Option<&str>) -> Result<usize> {
    let path = path.as_ref();
    let agent = ureq::Agent::new_with_defaults();
    let mut records: BTreeMap<(String, String), Json> = read_jsonl(path)?
        .into_iter()
        .map(|r| {
            (
                (
                    r["kind"].as_str().unwrap_or_default().to_string(),
                    r["id"].as_str().unwrap_or_default().to_string(),
                ),
                r,
            )
        })
        .collect();
    let mut added = 0;
    for _ in 0..depth {
        let missing: BTreeSet<String> = records
            .values()
            .flat_map(|r| r["derived_from"].as_array().cloned().unwrap_or_default())
            .filter_map(|d| d["id"].as_str().map(String::from))
            .filter(|id| !records.contains_key(&("model".to_string(), id.clone())))
            .collect();
        if missing.is_empty() {
            break;
        }
        for id in missing {
            match get_json(&agent, &format!("{API}/models/{id}"), token) {
                Ok(info) => {
                    records.insert(("model".into(), id), normalise("model", &info, None));
                    added += 1;
                }
                Err(e) => eprintln!("  skip {id}: {e}"),
            }
        }
    }
    write_jsonl(path, records.into_values())?;
    Ok(added)
}

fn upsert(label: &str) -> String {
    format!(
        "UNWIND $rows AS r
MERGE (a:{label} {{id: r.id}})
SET a.url = r.url, a.downloads = r.downloads, a.likes = r.likes,
    a.last_modified = r.last_modified, a.stub = false
MERGE (lic:License {{id: r.license.id}})
SET lic.commercial = r.license.commercial, lic.family = r.license.family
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
    let (models, datasets): (Vec<Json>, Vec<Json>) =
        records.iter().cloned().partition(|r| r["kind"] == "model");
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
