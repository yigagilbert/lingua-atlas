//! Curated dataset caveats (`data/curation/dataset_caveats.tsv`).
//!
//! Some datasets' public metadata is misleading in a way the atlas can't detect: a re-upload
//! whose licence label drops the original's terms, or a "dataset" that holds evaluation
//! outputs rather than training data. The author records these by hand, each with a public
//! source and the date it was checked. The build sets `Dataset.caveat`, `caveat_note` and
//! `caveat_source` from them, and fails if a row names a dataset that isn't in the store, so
//! a stale entry can't silently stop applying.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value as Json};

use crate::db::Store;

pub const HEADER: &str = "dataset_id\tcaveat\tnote\tsource_url\tchecked";

/// Caveat codes the queries know about.
pub const CODES: &[&str] = &["rehosted_restricted", "not_training_data"];

#[derive(Debug, Clone, PartialEq)]
pub struct Caveat {
    pub dataset_id: String,
    pub caveat: String,
    pub note: String,
    pub source_url: String,
    pub checked: String,
}

/// Read and validate the TSV: the exact header, five non-empty fields per row, a known
/// caveat code, an http(s) source, an ISO date, and each dataset at most once.
pub fn read(path: impl AsRef<Path>) -> Result<Vec<Caveat>> {
    let path = path.as_ref();
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut lines = raw.lines();
    if lines.next() != Some(HEADER) {
        bail!(
            "{} does not start with the header {HEADER:?}",
            path.display()
        );
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, line) in lines.enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = format!("{}:{}", path.display(), i + 2);
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        if f.len() != 5 || f.iter().any(|x| x.is_empty()) {
            bail!("{at}: expected 5 non-empty tab-separated fields");
        }
        if !CODES.contains(&f[1]) {
            bail!(
                "{at}: unknown caveat {:?} (known: {})",
                f[1],
                CODES.join(", ")
            );
        }
        if !(f[3].starts_with("https://") || f[3].starts_with("http://")) {
            bail!("{at}: source_url must be a public http(s) URL");
        }
        let date = f[4].as_bytes();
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
        if !seen.insert(f[0].to_string()) {
            bail!("{at}: {} is listed twice", f[0]);
        }
        out.push(Caveat {
            dataset_id: f[0].into(),
            caveat: f[1].into(),
            note: f[2].into(),
            source_url: f[3].into(),
            checked: f[4].into(),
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
