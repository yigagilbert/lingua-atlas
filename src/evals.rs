//! Self-reported evaluation results from Hugging Face model cards (`model-index`).
//!
//! Two steps, like [`crate::huggingface`]:
//! 1. [`fetch`] asks the public Hub API for each model's `model-index`
//!    (`GET /api/models/{id}?expand=model-index`, unauthenticated) and writes one JSONL line
//!    per reported metric, sorted.
//! 2. [`load`] reads that JSONL and writes the graph (no network):
//!    `(:Model)-[:REPORTS {metric, value, split, config, raw_metric, source: 'model-card', ...}]->(:Dataset)`.
//!
//! Results are what the model's author wrote on the card. Hugging Face marks them
//! `verified: false` unless it ran the evaluation itself; nothing here checks them.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use anyhow::Result;
use serde_json::{json, Value as Json};

use crate::codes::{fix_waxal_code, is_waxal_dataset, to_iso3};
use crate::db::Store;
use crate::huggingface::{api, get_json, is_repo_id, read_jsonl, write_jsonl};

/// Metric types normalised to `wer` / `cer`. Anything else keeps its type, lower-cased.
fn metric_name(raw: &str) -> String {
    let t = raw.trim().to_lowercase();
    match t.as_str() {
        "wer" | "word error rate" | "word_error_rate" => "wer".into(),
        "cer" | "character error rate" | "character_error_rate" => "cer".into(),
        _ => t,
    }
}

/// A metric value as a number. Strings are accepted when they are a number with an optional
/// trailing `%` ("13.72%"); anything else is malformed.
fn parse_value(v: &Json) -> Option<(f64, Option<String>)> {
    let n = match v {
        Json::Number(n) => n.as_f64(),
        Json::String(s) => s.trim().trim_end_matches('%').trim().parse::<f64>().ok(),
        _ => None,
    }?;
    n.is_finite().then(|| (n, v.as_str().map(String::from)))
}

fn text(v: &Json) -> Option<String> {
    match v {
        Json::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// Normalise one model's `model-index` into result lines. Returns the lines and a count of
/// skipped entries per reason.
pub fn normalise(model: &str, index: &Json) -> (Vec<Json>, BTreeMap<String, usize>) {
    let mut out = Vec::new();
    let mut skipped: BTreeMap<String, usize> = BTreeMap::new();
    let mut skip = |reason: &str| *skipped.entry(reason.to_string()).or_default() += 1;
    let entries = match index {
        Json::Null => return (out, skipped),
        Json::Array(items) => items.clone(),
        _ => {
            skip("model-index is not a list");
            return (out, skipped);
        }
    };
    for entry in &entries {
        let Some(results) = entry["results"].as_array() else {
            if !entry["results"].is_null() || !entry.is_object() {
                skip("results is not a list");
            }
            continue;
        };
        for result in results {
            if !result.is_object() {
                skip("result is not an object");
                continue;
            }
            let ds = &result["dataset"];
            let dataset_id = text(&ds["type"]).or_else(|| text(&ds["name"]));
            let Some(dataset_id) = dataset_id else {
                skip("result has no dataset type or name");
                continue;
            };
            let Some(metrics) = result["metrics"].as_array().filter(|m| !m.is_empty()) else {
                skip("result has no metrics");
                continue;
            };
            let (config, config_from) = match (text(&ds["config"]), text(&ds["args"])) {
                (Some(c), _) => (Some(c), Some("config")),
                (None, Some(a)) => (Some(a), Some("args")),
                _ => (None, None),
            };
            for m in metrics {
                let Some(raw_metric) = text(&m["type"]) else {
                    skip("metric has no type");
                    continue;
                };
                let Some((value, value_text)) = parse_value(&m["value"]) else {
                    skip("metric value is not a number");
                    continue;
                };
                out.push(json!({
                    "model": model,
                    "task_type": text(&result["task"]["type"]),
                    "dataset_id": dataset_id,
                    "dataset_name": text(&ds["name"]),
                    "config": config,
                    "config_from": config_from,
                    "split": text(&ds["split"]),
                    "metric": metric_name(&raw_metric),
                    "raw_metric": raw_metric,
                    "metric_name": text(&m["name"]),
                    "value": value,
                    "value_text": value_text,
                    "verified": m["verified"].as_bool().unwrap_or(false),
                }));
            }
        }
    }
    (out, skipped)
}

/// Scale of a WER/CER value, decided per result and only from evidence in that result:
/// - `percent`: the value was written with `%`, the metric's name or type contains `%`, or
///   the value is from 2 to 1,000 (as a fraction, 2 would be two or more errors per
///   reference word; above 1,000 is treated as a placeholder such as 99999999999999, not a
///   measurement);
/// - `fraction`: the metric's name or type says "fraction";
/// - `unknown`: anything else, including every value below 2 without such a marker (0.2 may
///   be a fraction or 0.2 %) and every value above 1,000. Other metrics are always `unknown`.
pub fn scale(rec: &Json) -> &'static str {
    let metric = rec["metric"].as_str().unwrap_or_default();
    if metric != "wer" && metric != "cer" {
        return "unknown";
    }
    let labels = format!(
        "{} {}",
        rec["raw_metric"].as_str().unwrap_or_default(),
        rec["metric_name"].as_str().unwrap_or_default()
    )
    .to_lowercase();
    let value = rec["value"].as_f64().unwrap_or(f64::NAN);
    let written_percent = rec["value_text"].as_str().is_some_and(|t| t.contains('%'));
    if written_percent || labels.contains('%') || (2.0..=1000.0).contains(&value) {
        "percent"
    } else if labels.contains("fraction") {
        "fraction"
    } else {
        "unknown"
    }
}

/// The value as a fraction where the scale is known, else None. Never guesses.
pub fn value_fraction(rec: &Json) -> Option<f64> {
    let value = rec["value"].as_f64()?;
    match scale(rec) {
        "percent" => Some(value / 100.0),
        "fraction" => Some(value),
        _ => None,
    }
}

/// Sort key for deterministic output.
fn sort_key(rec: &Json) -> String {
    serde_json::to_string(rec).unwrap_or_default()
}

#[derive(Debug, Default)]
pub struct FetchReport {
    pub models: usize,
    pub fetched: usize,
    pub skipped_done: usize,
    pub unavailable: Vec<String>,
    pub failed: Vec<String>,
    pub with_results: usize,
    pub results: usize,
    pub skipped: BTreeMap<String, usize>,
    pub duplicates: usize,
}

/// One line per model in `<out>.progress`: whether it was fetched, how many results it gave
/// and what was skipped. A rerun resumes from it; totals are recomputed from it.
fn progress_line(
    model: &str,
    status: &str,
    results: usize,
    skipped: &BTreeMap<String, usize>,
) -> Json {
    json!({ "model": model, "status": status, "results": results, "skipped": skipped })
}

fn is_unavailable(e: &anyhow::Error) -> bool {
    matches!(
        e.downcast_ref::<ureq::Error>(),
        Some(ureq::Error::StatusCode(401 | 404))
    )
}

/// Fetch `model-index` for each model and write sorted JSONL to `out`.
///
/// Records finished models in `<out>.progress`, so an interrupted run resumes. A model that
/// keeps failing (network, 5xx, 429 after retries) is reported in `failed` and retried on the
/// next run. 401 and 404 mean the repo isn't public any more; those are recorded as
/// unavailable, not retried. `fresh` ignores earlier progress.
pub fn fetch(models: &[String], out: impl AsRef<Path>, fresh: bool) -> Result<FetchReport> {
    let out = out.as_ref();
    let progress = out.with_extension("progress");
    let mut done: BTreeMap<String, Json> = BTreeMap::new();
    let mut lines: BTreeMap<String, Json> = BTreeMap::new();
    let wanted: HashSet<&str> = models.iter().map(String::as_str).collect();
    if !fresh && out.exists() && progress.exists() {
        for p in read_jsonl(&progress)? {
            if let Some(id) = p["model"].as_str() {
                done.insert(id.to_string(), p.clone());
            }
        }
        for rec in read_jsonl(out)? {
            if rec["model"].as_str().is_some_and(|m| done.contains_key(m)) {
                lines.insert(sort_key(&rec), rec);
            }
        }
    } else if progress.exists() {
        fs::remove_file(&progress)?;
    }
    if fresh && out.exists() {
        fs::remove_file(out)?;
    }

    let agent = ureq::Agent::new_with_defaults();
    let root = api();
    let mut report = FetchReport {
        models: models.len(),
        ..Default::default()
    };
    let total = models.len();
    for (i, model) in models.iter().enumerate() {
        if done.contains_key(model) {
            report.skipped_done += 1;
            continue;
        }
        let url = format!("{root}/models/{model}?expand=model-index");
        let entry = match get_json(&agent, &url) {
            Ok(body) => {
                let (recs, skipped) = normalise(model, &body["model-index"]);
                let n = recs.len();
                // Identical lines (same model, dataset, split, metric and value) are kept once.
                for rec in recs {
                    lines.insert(sort_key(&rec), rec);
                }
                write_jsonl(out, lines.values().cloned())?;
                report.fetched += 1;
                if n > 0 {
                    eprintln!("  [{}/{total}] {model}: {n} results", i + 1);
                }
                progress_line(model, "ok", n, &skipped)
            }
            Err(e) if is_unavailable(&e) => {
                eprintln!("  [{}/{total}] {model}: not public any more ({e:#})", i + 1);
                progress_line(model, "unavailable", 0, &BTreeMap::new())
            }
            Err(e) => {
                eprintln!(
                    "  [{}/{total}] {model}: FAILED, will retry on next run: {e:#}",
                    i + 1
                );
                report.failed.push(model.clone());
                continue;
            }
        };
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&progress)?;
        writeln!(file, "{}", serde_json::to_string(&entry)?)?;
        done.insert(model.clone(), entry);
        sleep(Duration::from_millis(100));
    }
    write_jsonl(out, lines.values().cloned())?;

    // Totals over every model in this run's list, including ones done in earlier runs.
    let mut seen_results = 0;
    for (id, p) in &done {
        if !wanted.contains(id.as_str()) {
            continue;
        }
        match p["status"].as_str() {
            Some("unavailable") => report.unavailable.push(id.clone()),
            _ => {
                let n = p["results"].as_u64().unwrap_or(0) as usize;
                seen_results += n;
                if n > 0 {
                    report.with_results += 1;
                }
                if let Some(s) = p["skipped"].as_object() {
                    for (reason, c) in s {
                        *report.skipped.entry(reason.clone()).or_default() +=
                            c.as_u64().unwrap_or(0) as usize;
                    }
                }
            }
        }
    }
    report.skipped.retain(|_, c| *c > 0);
    report.results = lines.len();
    report.duplicates = seen_results.saturating_sub(lines.len());
    Ok(report)
}

#[derive(Debug, Default)]
pub struct LoadReport {
    pub results: usize,
    pub models_matched: usize,
    pub results_without_model: usize,
    pub datasets_matched: usize,
    pub dataset_stubs: usize,
    pub with_language: usize,
    pub scale: BTreeMap<String, usize>,
}

const REPORTS: &str = "
UNWIND $rows AS r
MATCH (m:Model {id: r.model})
MERGE (d:Dataset {id: r.dataset})
ON CREATE SET d.stub = true, d.source = 'model-index',
              d.url = CASE WHEN r.repo THEN 'https://huggingface.co/datasets/' + r.dataset END
WITH m, d, r
OPTIONAL MATCH (l:Language {iso: r.candidate_iso})
CREATE (m)-[:REPORTS {metric: r.metric, value: r.value, value_fraction: r.value_fraction,
                      scale: r.scale, split: r.split, config: r.config,
                      raw_metric: r.raw_metric, metric_name: r.metric_name,
                      dataset_name: r.dataset_name, task_type: r.task_type,
                      verified: r.verified, language_iso: l.iso,
                      training_split: r.training_split, source: 'model-card'}]->(d)
";

/// Build-time pass over results with no language config on a fetched (non-stub) dataset:
/// `shared_language_count` is how many languages both the model and the dataset COVER, and
/// `dataset_language_iso` is that language when there is exactly one. A result is attributed
/// to a language through its dataset only then; with more than one it is ambiguous.
const SHARED_LANGUAGES: &str = "
MATCH (m:Model)-[r:REPORTS]->(d:Dataset)
WHERE r.language_iso IS NULL AND d.stub = false
OPTIONAL MATCH (m)-[:COVERS]->(o:Language)<-[:COVERS]-(d)
WITH r, collect(DISTINCT o.iso) AS shared
SET r.shared_language_count = size(shared),
    r.dataset_language_iso = CASE WHEN size(shared) = 1 THEN shared[0] END
";

/// Some cards pack the config and split into one string: "config: hi, split: test".
/// Returns the named field of such a string, if present.
fn packed_field<'a>(text: &'a str, field: &str) -> Option<&'a str> {
    text.split(',').find_map(|part| {
        let (k, v) = part.split_once(':')?;
        (k.trim().eq_ignore_ascii_case(field)).then(|| v.trim())
    })
}

/// The language code a dataset config names: the config itself ("lg", "sw_ke", "lug_asr"),
/// or the `config:` field of a packed "config: hi, split: test" string. None when it
/// doesn't parse as a language code.
pub fn config_language(config: &str) -> Option<String> {
    let code = packed_field(config, "config").unwrap_or(config);
    to_iso3(code)
}

/// Whether a result is on a training split: its split starts with "train" (case ignored:
/// "train", "training", "train (held-out)", "train[:10%]"). A card with no split but a packed
/// "config: ..., split: train" config counts by that field.
pub fn is_training_split(split: Option<&str>, config: Option<&str>) -> bool {
    let split = split.or_else(|| config.and_then(|c| packed_field(c, "split")));
    split.is_some_and(|s| s.trim().to_lowercase().starts_with("train"))
}

/// Load evaluation results. Datasets are matched by repo ID (exactly, or ignoring case when
/// that picks out one dataset already in the store); others become stubs named as given.
/// `config` becomes `language_iso` only if it parses as a language code that names a
/// Language in the store. Results for models not in the store are dropped and counted.
pub fn load_records(store: &mut Store, records: &[Json]) -> Result<LoadReport> {
    let mut report = LoadReport::default();
    let models: HashSet<String> = store
        .rows("MATCH (m:Model) RETURN m.id AS id", Json::Null)?
        .iter()
        .filter_map(|r| r["id"].as_str().map(String::from))
        .collect();
    let datasets: Vec<String> = store
        .rows("MATCH (d:Dataset) RETURN d.id AS id", Json::Null)?
        .iter()
        .filter_map(|r| r["id"].as_str().map(String::from))
        .collect();
    let exact: HashSet<&str> = datasets.iter().map(String::as_str).collect();
    let mut by_lower: HashMap<String, Vec<&str>> = HashMap::new();
    for d in &datasets {
        by_lower.entry(d.to_lowercase()).or_default().push(d);
    }
    let isos: HashSet<String> = store
        .rows(
            "MATCH (l:Language) WHERE l.iso IS NOT NULL RETURN l.iso AS iso",
            Json::Null,
        )?
        .iter()
        .filter_map(|r| r["iso"].as_str().map(String::from))
        .collect();

    let mut rows = Vec::new();
    let mut matched_models = BTreeSet::new();
    let mut stubs = BTreeSet::new();
    let mut matched_datasets = BTreeSet::new();
    for rec in records {
        let Some(model) = rec["model"].as_str() else {
            continue;
        };
        if !models.contains(model) {
            report.results_without_model += 1;
            continue;
        }
        matched_models.insert(model.to_string());
        let given = rec["dataset_id"].as_str().unwrap_or_default();
        let dataset = if exact.contains(given) {
            given.to_string()
        } else {
            match by_lower.get(&given.to_lowercase()).map(Vec::as_slice) {
                Some([one]) => one.to_string(),
                _ => given.to_string(),
            }
        };
        if exact.contains(dataset.as_str()) {
            matched_datasets.insert(dataset.clone());
        } else {
            stubs.insert(dataset.clone());
        }
        let candidate_iso = rec["config"]
            .as_str()
            .and_then(config_language)
            .map(|iso| {
                if is_waxal_dataset(&dataset) {
                    fix_waxal_code(&iso).to_string()
                } else {
                    iso
                }
            })
            .filter(|iso| isos.contains(iso));
        let training_split = is_training_split(rec["split"].as_str(), rec["config"].as_str());
        if candidate_iso.is_some() {
            report.with_language += 1;
        }
        let sc = scale(rec);
        *report
            .scale
            .entry(format!("{}:{sc}", rec["metric"].as_str().unwrap_or("")))
            .or_default() += 1;
        rows.push(json!({
            "model": model,
            "dataset": dataset,
            "repo": is_repo_id(&dataset),
            "candidate_iso": candidate_iso,
            "metric": rec["metric"],
            "raw_metric": rec["raw_metric"],
            "metric_name": rec["metric_name"],
            "value": rec["value"],
            "value_fraction": value_fraction(rec),
            "scale": sc,
            "split": rec["split"],
            "config": rec["config"],
            "dataset_name": rec["dataset_name"],
            "task_type": rec["task_type"],
            "verified": rec["verified"].as_bool().unwrap_or(false),
            "training_split": training_split,
        }));
    }
    store.write_batches(REPORTS, &rows, 500)?;
    store.rows(SHARED_LANGUAGES, Json::Null)?;
    report.results = rows.len();
    report.models_matched = matched_models.len();
    report.datasets_matched = matched_datasets.len();
    report.dataset_stubs = stubs.len();
    Ok(report)
}

pub fn load(store: &mut Store, jsonl: impl AsRef<Path>) -> Result<LoadReport> {
    load_records(store, &read_jsonl(jsonl)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(metric: &str, value: Json, name: Option<&str>) -> Json {
        let (v, t) = parse_value(&value).unwrap();
        json!({ "metric": metric_name(metric), "raw_metric": metric, "metric_name": name,
                "value": v, "value_text": t })
    }

    #[test]
    fn scales() {
        assert_eq!(scale(&rec("wer", json!(41.59), None)), "percent");
        assert_eq!(scale(&rec("wer", json!("13.72%"), None)), "percent");
        assert_eq!(
            scale(&rec("wer", json!(0.75), Some("Test WER (%)"))),
            "percent"
        );
        assert_eq!(scale(&rec("wer", json!(0.2), None)), "unknown");
        assert_eq!(scale(&rec("WER", json!(1.4), None)), "unknown");
        assert_eq!(
            scale(&rec("cer", json!(0.05), Some("CER (fraction)"))),
            "fraction"
        );
        assert_eq!(scale(&rec("bleu", json!(30.1), None)), "unknown");
        assert_eq!(scale(&rec("wer", json!(99999999999999.0), None)), "unknown");
        assert_eq!(scale(&rec("wer", json!(131.0), None)), "percent");
        let f = value_fraction(&rec("wer", json!(41.59), None)).unwrap();
        assert!((f - 0.4159).abs() < 1e-12);
        assert_eq!(value_fraction(&rec("wer", json!(0.2), None)), None);
    }

    #[test]
    fn configs_and_training_splits() {
        assert_eq!(config_language("lg").as_deref(), Some("lug"));
        assert_eq!(config_language("lug_asr").as_deref(), Some("lug"));
        assert_eq!(
            config_language("config: hi, split: test").as_deref(),
            Some("hin")
        );
        assert_eq!(config_language("clean"), None);
        assert_eq!(config_language("split: test"), None);
        for t in ["train", "Training", "train (held-out)", "train[:10%]"] {
            assert!(is_training_split(Some(t), None), "{t}");
        }
        for t in ["test", "validation", "hadith_validation", "test[:5%]"] {
            assert!(!is_training_split(Some(t), None), "{t}");
        }
        assert!(is_training_split(None, Some("config: ar, split: train")));
        assert!(!is_training_split(None, Some("config: ar, split: test")));
        assert!(!is_training_split(None, None));
    }

    #[test]
    fn malformed_entries_are_counted() {
        let index = json!([{ "results": [
            { "dataset": { "type": "google/fleurs", "config": "lg_ug", "split": "test" },
              "metrics": [ { "type": "wer", "value": 30.5 }, { "type": "wer", "value": "n/a" },
                           { "value": 3 } ] },
            { "dataset": {}, "metrics": [ { "type": "wer", "value": 1 } ] },
            { "dataset": { "name": "x" } },
            "nonsense"
        ]}]);
        let (lines, skipped) = normalise("a/m", &index);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["config"], "lg_ug");
        assert_eq!(skipped["metric value is not a number"], 1);
        assert_eq!(skipped["metric has no type"], 1);
        assert_eq!(skipped["result has no dataset type or name"], 1);
        assert_eq!(skipped["result has no metrics"], 1);
        assert_eq!(skipped["result is not an object"], 1);
    }
}
