//! Curated dataset caveats (`data/curation/dataset_caveats.tsv`).
//!
//! Some datasets' public metadata is misleading in a way the atlas can't detect: a re-upload
//! whose licence label drops the original's terms, or a "dataset" that holds evaluation
//! outputs rather than training data. The author records these by hand, each with a public
//! source and the date it was checked. The build sets `Dataset.caveat`, `caveat_note` and
//! `caveat_source` from them, and fails if a row names a dataset that isn't in the store, so
//! a stale entry can't silently stop applying.
//!
//! A second file (`data/curation/dataset_language_caveats.tsv`) covers a dataset that is fine
//! for some of its languages but not others: a card lists its tasks and languages separately,
//! so a text-only language of a speech corpus looks like speech data. Those caveats go on the
//! dataset's `COVERS` edge to that language, with the tasks they apply to.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value as Json};

use crate::db::Store;

pub const HEADER: &str = "dataset_id\tcaveat\tnote\tsource_url\tchecked";

/// Caveat codes the queries know about.
pub const CODES: &[&str] = &["rehosted_restricted", "not_training_data"];

pub const LANGUAGE_HEADER: &str =
    "dataset_id\tlanguage_iso\ttasks\tcaveat\tnote\tsource_url\tchecked";

/// Codes for caveats on one language of a dataset.
pub const LANGUAGE_CODES: &[&str] = &["text_only"];

/// The curated files a build reads, if any.
#[derive(Debug, Clone, Copy, Default)]
pub struct Files<'a> {
    /// Caveats on whole datasets (`dataset_caveats.tsv`).
    pub datasets: Option<&'a str>,
    /// Caveats on one language of a dataset (`dataset_language_caveats.tsv`).
    pub languages: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Caveat {
    pub dataset_id: String,
    pub caveat: String,
    pub note: String,
    pub source_url: String,
    pub checked: String,
}

/// A caveat that holds for one language of a dataset, for the given tasks only.
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageCaveat {
    pub dataset_id: String,
    pub language_iso: String,
    pub tasks: Vec<String>,
    pub caveat: String,
    pub note: String,
    pub source_url: String,
    pub checked: String,
}

/// The non-blank rows of a TSV as (location, fields): the exact header, and as many non-empty
/// fields per row as the header has.
fn read_rows(path: &Path, header: &str) -> Result<Vec<(String, Vec<String>)>> {
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut lines = raw.lines();
    if lines.next() != Some(header) {
        bail!(
            "{} does not start with the header {header:?}",
            path.display()
        );
    }
    let columns = header.split('\t').count();
    let mut out = Vec::new();
    for (i, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = format!("{}:{}", path.display(), i + 2);
        let f: Vec<String> = line.split('\t').map(|x| x.trim().to_string()).collect();
        if f.len() != columns || f.iter().any(|x| x.is_empty()) {
            bail!("{at}: expected {columns} non-empty tab-separated fields");
        }
        out.push((at, f));
    }
    Ok(out)
}

/// Checks shared by both files: a known code, a public source and an ISO date.
fn validate(at: &str, codes: &[&str], code: &str, source_url: &str, checked: &str) -> Result<()> {
    if !codes.contains(&code) {
        bail!(
            "{at}: unknown caveat {code:?} (known: {})",
            codes.join(", ")
        );
    }
    if !(source_url.starts_with("https://") || source_url.starts_with("http://")) {
        bail!("{at}: source_url must be a public http(s) URL");
    }
    let date = checked.as_bytes();
    let iso_date = date.len() == 10
        && date[4] == b'-'
        && date[7] == b'-'
        && date
            .iter()
            .enumerate()
            .all(|(j, c)| j == 4 || j == 7 || c.is_ascii_digit());
    if !iso_date {
        bail!("{at}: checked must be a date like 2026-12-03");
    }
    Ok(())
}

/// Read and validate the TSV: the exact header, five non-empty fields per row, a known
/// caveat code, an http(s) source, an ISO date, and each dataset at most once.
pub fn read(path: impl AsRef<Path>) -> Result<Vec<Caveat>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (at, f) in read_rows(path.as_ref(), HEADER)? {
        validate(&at, CODES, &f[1], &f[3], &f[4])?;
        if !seen.insert(f[0].clone()) {
            bail!("{at}: {} is listed twice", f[0]);
        }
        out.push(Caveat {
            dataset_id: f[0].clone(),
            caveat: f[1].clone(),
            note: f[2].clone(),
            source_url: f[3].clone(),
            checked: f[4].clone(),
        });
    }
    Ok(out)
}

/// Read and validate the per-language TSV. `tasks` is comma-separated (`asr,tts`), and each
/// dataset and language pair may appear at most once.
pub fn read_languages(path: impl AsRef<Path>) -> Result<Vec<LanguageCaveat>> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (at, f) in read_rows(path.as_ref(), LANGUAGE_HEADER)? {
        validate(&at, LANGUAGE_CODES, &f[3], &f[5], &f[6])?;
        let tasks: Vec<String> = f[2].split(',').map(|t| t.trim().to_string()).collect();
        if tasks.iter().any(|t| t.is_empty()) {
            bail!("{at}: tasks must be a comma-separated list like asr,tts");
        }
        if !seen.insert((f[0].clone(), f[1].clone())) {
            bail!("{at}: {} is listed twice for {}", f[0], f[1]);
        }
        out.push(LanguageCaveat {
            dataset_id: f[0].clone(),
            language_iso: f[1].clone(),
            tasks,
            caveat: f[3].clone(),
            note: f[4].clone(),
            source_url: f[5].clone(),
            checked: f[6].clone(),
        });
    }
    Ok(out)
}

#[derive(Debug)]
pub struct LoadReport {
    pub rows: usize,
    pub matched: usize,
}

const SET_CAVEAT: &str = "
UNWIND $rows AS r
MATCH (d:Dataset {id: r.dataset_id})
SET d.caveat = r.caveat, d.caveat_note = r.note, d.caveat_source = r.source_url,
    d.caveat_checked = r.checked
RETURN count(d) AS matched
";

/// Set the caveat properties. Fails, before writing anything, if any row names a dataset
/// that isn't in the store.
pub fn load(store: &mut Store, caveats: &[Caveat]) -> Result<LoadReport> {
    let ids: Vec<&str> = caveats.iter().map(|c| c.dataset_id.as_str()).collect();
    let found: BTreeSet<String> = store
        .rows(
            "MATCH (d:Dataset) WHERE d.id IN $ids RETURN d.id AS id",
            json!({ "ids": ids }),
        )?
        .iter()
        .filter_map(|r| r["id"].as_str().map(String::from))
        .collect();
    let missing: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !found.contains(*id))
        .collect();
    if !missing.is_empty() {
        bail!(
            "dataset caveats name datasets that aren't in the store (stale or misspelled): {}",
            missing.join(", ")
        );
    }
    let rows: Vec<Json> = caveats
        .iter()
        .map(|c| {
            json!({ "dataset_id": c.dataset_id, "caveat": c.caveat, "note": c.note,
                    "source_url": c.source_url, "checked": c.checked })
        })
        .collect();
    let result = store.rows(SET_CAVEAT, json!({ "rows": rows }))?;
    let matched = result
        .first()
        .and_then(|r| r["matched"].as_u64())
        .unwrap_or(0) as usize;
    Ok(LoadReport {
        rows: caveats.len(),
        matched,
    })
}

const LANGUAGE_LINKS: &str = "
UNWIND $rows AS r
MATCH (d:Dataset {id: r.dataset_id})-[:COVERS]->(l:Language {iso: r.language_iso})
MATCH (d)-[:FOR_TASK]->(t:Task)
RETURN d.id AS id, l.iso AS iso, t.name AS task
";

const SET_LANGUAGE_CAVEAT: &str = "
UNWIND $rows AS r
MATCH (d:Dataset {id: r.dataset_id})-[c:COVERS]->(l:Language {iso: r.language_iso})
SET c.caveat = r.caveat, c.caveat_tasks = r.tasks, c.caveat_note = r.note,
    c.caveat_source = r.source_url, c.caveat_checked = r.checked
RETURN count(c) AS matched
";

/// Set the caveat properties on `COVERS` edges. Fails, before writing anything, if the store
/// doesn't link a row's dataset to its language and to every task it names.
pub fn load_languages(store: &mut Store, caveats: &[LanguageCaveat]) -> Result<LoadReport> {
    let rows: Vec<Json> = caveats
        .iter()
        .map(|c| {
            json!({ "dataset_id": c.dataset_id, "language_iso": c.language_iso,
                    "tasks": c.tasks, "caveat": c.caveat, "note": c.note,
                    "source_url": c.source_url, "checked": c.checked })
        })
        .collect();
    let links: BTreeSet<(String, String, String)> = store
        .rows(LANGUAGE_LINKS, json!({ "rows": rows }))?
        .iter()
        .filter_map(|r| {
            let s = |k: &str| r[k].as_str().map(String::from);
            Some((s("id")?, s("iso")?, s("task")?))
        })
        .collect();
    let missing: Vec<String> = caveats
        .iter()
        .flat_map(|c| c.tasks.iter().map(move |t| (c, t)))
        .filter(|(c, t)| {
            !links.contains(&(c.dataset_id.clone(), c.language_iso.clone(), t.to_string()))
        })
        .map(|(c, t)| format!("{} ({}, {t})", c.dataset_id, c.language_iso))
        .collect();
    if !missing.is_empty() {
        bail!(
            "language caveats name links that aren't in the store (stale or misspelled): {}",
            missing.join(", ")
        );
    }
    let result = store.rows(SET_LANGUAGE_CAVEAT, json!({ "rows": rows }))?;
    let matched = result
        .first()
        .and_then(|r| r["matched"].as_u64())
        .unwrap_or(0) as usize;
    Ok(LoadReport {
        rows: caveats.len(),
        matched,
    })
}
