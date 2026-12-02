//! Speaker figures from LinguaMeta.
//!
//! Source: <https://github.com/google-research/url-nlp> (folder `linguameta/`), CC-BY-SA-4.0.
//! One JSON file per language in `linguameta/data/`. The source rounds every speaker figure
//! by order of magnitude, so treat them as approximate.
//!
//! Two steps:
//! - [`extract`] turns the JSON files into a compact, sorted TSV (`data/raw/linguameta.tsv`),
//!   which is committed so builds stay offline;
//! - [`load`] matches that TSV to `:Language` nodes (glottocode first, ISO 639-3 second) and
//!   sets `l.speakers_total`, `l.speakers_source` and `speakers` on existing
//!   `(l)-[:SPOKEN_IN]->(c:Country)` edges. It never creates `SPOKEN_IN` edges: Glottolog
//!   stays the denominator.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value as Json};

use crate::db::Store;

pub const SOURCE: &str = "LinguaMeta";
const HEADER: &str = "bcp_47\tglottocode\tiso_639_3\ttotal_population\tcountry\tspeakers";

/// One LinguaMeta language with its speaker figures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub bcp_47: String,
    pub glottocode: Option<String>,
    pub iso: Option<String>,
    pub total: Option<i64>,
    /// Lowercase ISO 3166 alpha-2 code -> speakers (largest figure across scripts).
    pub countries: BTreeMap<String, i64>,
}

#[derive(Debug, Default)]
pub struct ExtractReport {
    pub files: usize,
    /// Languages written (those with a total or at least one country figure).
    pub languages: usize,
    pub country_rows: usize,
    /// Languages with no total and no country figure (not written).
    pub without_figures: usize,
    /// Language-country pairs listed more than once (one per script); the largest is kept.
    pub repeated_pairs: usize,
    /// Repeated pairs whose figures differed.
    pub repeated_pairs_differing: usize,
    /// Speaker figures on locales that aren't ISO 3166 alpha-2 countries (e.g. `001`, `xxxx`).
    pub non_country_figures: usize,
    /// JSON files without a `bcp_47_code` (LinguaMeta's lookup tables), skipped.
    pub non_language_files: Vec<String>,
}

fn text(value: &Json) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn is_country(code: &str) -> bool {
    code.len() == 2 && code.chars().all(|c| c.is_ascii_lowercase())
}

/// Parse one LinguaMeta JSON record. Returns the entry and per-file counters.
fn parse(record: &Json, report: &mut ExtractReport) -> Option<Entry> {
    let bcp_47 = text(&record["bcp_47_code"])?;
    let mut countries: BTreeMap<String, i64> = BTreeMap::new();
    for item in record["language_script_locale"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(speakers) = item["speaker_data"]["number_of_speakers"].as_i64() else {
            continue;
        };
        let Some(code) = text(&item["locale"]["iso_3166_code"]).map(|c| c.to_lowercase()) else {
            continue;
        };
        if !is_country(&code) {
            report.non_country_figures += 1;
            continue;
        }
        match countries.get_mut(&code) {
            Some(existing) => {
                report.repeated_pairs += 1;
                if *existing != speakers {
                    report.repeated_pairs_differing += 1;
                }
                *existing = (*existing).max(speakers);
            }
            None => {
                countries.insert(code, speakers);
            }
        }
    }
    Some(Entry {
        bcp_47,
        glottocode: text(&record["glottocode"]),
        iso: text(&record["iso_639_3_code"]),
        total: record["total_population"].as_i64(),
        countries,
    })
}

/// Read every `*.json` in `dir` (LinguaMeta's `linguameta/data`) and write the TSV.
/// Output is sorted by BCP-47 code, then country, so it is byte-for-byte deterministic.
pub fn extract(dir: impl AsRef<Path>, out: impl AsRef<Path>) -> Result<ExtractReport> {
    let dir = dir.as_ref();
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    if files.is_empty() {
        bail!("no .json files in {}", dir.display());
    }
    let mut report = ExtractReport::default();
    let mut entries = Vec::new();
    for path in &files {
        let raw =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        let record: Json =
            serde_json::from_str(&raw).with_context(|| format!("parsing {}", path.display()))?;
        report.files += 1;
        match parse(&record, &mut report) {
            Some(e) if e.total.is_some() || !e.countries.is_empty() => entries.push(e),
            Some(_) => report.without_figures += 1,
            // Lookup tables shipped alongside the language files (locales.json, scripts.json).
            None => report.non_language_files.push(
                path.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
        }
    }
    entries.sort_by(|a, b| a.bcp_47.cmp(&b.bcp_47));
    let seen: HashSet<&str> = entries.iter().map(|e| e.bcp_47.as_str()).collect();
    if seen.len() != entries.len() {
        bail!("duplicate bcp_47_code in {}", dir.display());
    }

    let out = out.as_ref();
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut w = std::io::BufWriter::new(
        std::fs::File::create(out).with_context(|| format!("writing {}", out.display()))?,
    );
    writeln!(w, "{HEADER}")?;
    let opt = |v: &Option<String>| v.clone().unwrap_or_default();
    for e in &entries {
        let total = e.total.map(|t| t.to_string()).unwrap_or_default();
        let prefix = format!(
            "{}\t{}\t{}\t{}",
            e.bcp_47,
            opt(&e.glottocode),
            opt(&e.iso),
            total
        );
        if e.countries.is_empty() {
            writeln!(w, "{prefix}\t\t")?;
        }
        for (country, speakers) in &e.countries {
            writeln!(w, "{prefix}\t{country}\t{speakers}")?;
            report.country_rows += 1;
        }
    }
    w.flush()?;
    report.languages = entries.len();
    Ok(report)
}

/// Read the TSV written by [`extract`].
pub fn read(path: impl AsRef<Path>) -> Result<Vec<Entry>> {
    let path = path.as_ref();
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut lines = raw.lines();
    if lines.next() != Some(HEADER) {
        bail!("{} does not start with the expected header", path.display());
    }
    let mut entries: Vec<Entry> = Vec::new();
    for (i, line) in lines.enumerate() {
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 6 {
            bail!("{}:{}: expected 6 fields", path.display(), i + 2);
        }
        let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let num = |s: &str| -> Result<Option<i64>> {
            if s.is_empty() {
                Ok(None)
            } else {
                Ok(Some(s.parse().with_context(|| {
                    format!("{}:{}: bad number {s:?}", path.display(), i + 2)
                })?))
            }
        };
        if entries.last().map(|e| e.bcp_47.as_str()) != Some(f[0]) {
            entries.push(Entry {
                bcp_47: f[0].to_string(),
                glottocode: opt(f[1]),
                iso: opt(f[2]),
                total: num(f[3])?,
                countries: BTreeMap::new(),
            });
        }
        if let (Some(country), Some(speakers)) = (opt(f[4]), num(f[5])?) {
            entries
                .last_mut()
                .unwrap()
                .countries
                .insert(country, speakers);
        }
    }
    Ok(entries)
}

#[derive(Debug, Default)]
pub struct LoadReport {
    pub entries: usize,
    pub matched_by_glottocode: usize,
    pub matched_by_iso: usize,
    pub unmatched: usize,
    /// Entries left out because another entry matched the same language by the same method.
    pub conflicting: usize,
    /// ISO-matched entries left out because another entry matched that language by glottocode.
    pub superseded_by_glottocode: usize,
    /// Glottocode matches whose ISO code points to a different Glottolog language.
    pub code_disagreements: usize,
    pub languages_with_total: usize,
    /// Country figures of matched languages.
    pub country_figures: usize,
    /// `SPOKEN_IN` edges that received a figure.
    pub country_edges_set: usize,
    /// Country figures with no Glottolog `SPOKEN_IN` edge (not loaded).
    pub country_figures_without_edge: usize,
    /// Up to 20 BCP-47 codes per issue, for inspection.
    pub examples: BTreeMap<&'static str, Vec<String>>,
}

impl LoadReport {
    fn note(&mut self, issue: &'static str, code: &str) {
        let list = self.examples.entry(issue).or_default();
        if list.len() < 20 {
            list.push(code.to_string());
        }
    }
}

const SET_TOTALS: &str = "
UNWIND $rows AS r
MATCH (l:Language {glottocode: r.glottocode})
SET l.speakers_total = r.total, l.speakers_source = r.source
";

const SET_COUNTRY_FIGURES: &str = "
UNWIND $rows AS r
MATCH (l:Language {glottocode: r.glottocode})-[s:SPOKEN_IN]->(:Country {code: r.country})
SET s.speakers = r.speakers
RETURN count(s) AS set
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Method {
    Glottocode,
    Iso,
}

/// Match LinguaMeta entries to `:Language` nodes and write speaker figures.
pub fn load(store: &mut Store, entries: &[Entry]) -> Result<LoadReport> {
    let languages = store.rows(
        "MATCH (l:Language) RETURN l.glottocode AS glottocode, l.iso AS iso",
        Json::Null,
    )?;
    let glottocodes: HashSet<String> = languages
        .iter()
        .filter_map(|r| r["glottocode"].as_str().map(String::from))
        .collect();
    // ISO -> glottocode, only where exactly one Glottolog language carries that ISO code.
    let mut by_iso: HashMap<String, Option<String>> = HashMap::new();
    for r in &languages {
        if let (Some(iso), Some(g)) = (r["iso"].as_str(), r["glottocode"].as_str()) {
            by_iso
                .entry(iso.to_string())
                .and_modify(|v| *v = None)
                .or_insert_with(|| Some(g.to_string()));
        }
    }
    let iso_match = |iso: &Option<String>| -> Option<String> {
        iso.as_ref().and_then(|i| by_iso.get(i).cloned().flatten())
    };

    let mut report = LoadReport {
        entries: entries.len(),
        ..Default::default()
    };
    // Glottocode -> candidate entries with their match method.
    let mut targets: BTreeMap<String, Vec<(Method, &Entry)>> = BTreeMap::new();
    for e in entries {
        let by_glottocode = e.glottocode.clone().filter(|g| glottocodes.contains(g));
        let (target, method) = match (by_glottocode, iso_match(&e.iso)) {
            (Some(g), via_iso) => {
                if via_iso.is_some_and(|other| other != g) {
                    report.code_disagreements += 1;
                    report.note("code_disagreement", &e.bcp_47);
                }
                (g, Method::Glottocode)
            }
            (None, Some(g)) => (g, Method::Iso),
            (None, None) => {
                report.unmatched += 1;
                report.note("unmatched", &e.bcp_47);
                continue;
            }
        };
        targets.entry(target).or_default().push((method, e));
    }

    let mut totals = Vec::new();
    let mut figures = Vec::new();
    for (glottocode, mut candidates) in targets {
        if candidates.iter().any(|(m, _)| *m == Method::Glottocode) {
            for (_, e) in candidates.iter().filter(|(m, _)| *m == Method::Iso) {
                report.superseded_by_glottocode += 1;
                report.note("superseded_by_glottocode", &e.bcp_47);
            }
            candidates.retain(|(m, _)| *m == Method::Glottocode);
        }
        if candidates.len() > 1 {
            for (_, e) in &candidates {
                report.conflicting += 1;
                report.note("conflicting", &e.bcp_47);
            }
            continue;
        }
        let (method, e) = candidates[0];
        match method {
            Method::Glottocode => report.matched_by_glottocode += 1,
            Method::Iso => report.matched_by_iso += 1,
        }
        if e.total.is_some() {
            report.languages_with_total += 1;
        }
        totals.push(json!({ "glottocode": glottocode, "total": e.total, "source": SOURCE }));
        for (country, speakers) in &e.countries {
            figures.push(json!({
                "glottocode": glottocode,
                "country": country.to_uppercase(),
                "speakers": speakers,
            }));
        }
    }

    store.write_batches(SET_TOTALS, &totals, 2000)?;
    report.country_figures = figures.len();
    for chunk in figures.chunks(2000) {
        let rows = store.rows(SET_COUNTRY_FIGURES, json!({ "rows": chunk }))?;
        report.country_edges_set +=
            rows.first().and_then(|r| r["set"].as_i64()).unwrap_or(0) as usize;
    }
    report.country_figures_without_edge = report.country_figures - report.country_edges_set;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_largest_figure_per_country_and_skips_regions() {
        let mut report = ExtractReport::default();
        let e = parse(
            &json!({
                "bcp_47_code": "xx", "glottocode": "abcd1234", "iso_639_3_code": "xxx",
                "total_population": 300,
                "language_script_locale": [
                    { "locale": { "iso_3166_code": "ug" }, "speaker_data": { "number_of_speakers": 100 } },
                    { "locale": { "iso_3166_code": "ug" }, "speaker_data": { "number_of_speakers": 200 } },
                    { "locale": { "iso_3166_code": "001" }, "speaker_data": { "number_of_speakers": 900 } },
                    { "locale": { "iso_3166_code": "ke" } }
                ]
            }),
            &mut report,
        )
        .unwrap();
        assert_eq!(e.countries, BTreeMap::from([("ug".to_string(), 200)]));
        assert_eq!(
            (
                report.repeated_pairs,
                report.repeated_pairs_differing,
                report.non_country_figures
            ),
            (1, 1, 1)
        );
    }
}
