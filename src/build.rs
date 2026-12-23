//! Building the store from scratch.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value as Json;

use crate::db::{Row, Store};
use crate::{caveats, evals, glottolog, huggingface, linguameta, queries, training_data};

#[derive(Debug)]
pub struct BuildReport {
    pub glottolog: glottolog::LoadReport,
    pub huggingface: Option<huggingface::LoadReport>,
    /// LinguaMeta speaker figures, if `--speakers` was given.
    pub speakers: Option<linguameta::LoadReport>,
    /// Model counts per base-model chain verdict.
    pub verdicts: Vec<Row>,
    /// Model counts per training-data disclosure level.
    pub disclosure: Vec<Row>,
    /// Model-card evaluation results, if `--evals` was given (needs `--hf`).
    pub evals: Option<evals::LoadReport>,
    /// Curated dataset caveats, if `--caveats` was given (needs `--hf`).
    pub caveats: Option<caveats::LoadReport>,
    /// Caveats on one language of a dataset, if `--language-caveats` was given (needs `--hf`).
    pub language_caveats: Option<caveats::LoadReport>,
}

/// Build a new store at `store_path` from Glottolog and, optionally, a fetch-hf JSONL file
/// a LinguaMeta speaker TSV (written by `extract-linguameta`), a fetch-evals JSONL file and
/// the curated caveat TSVs.
///
/// Every build starts from an empty store: it writes `<name>.building.rl` next to the target
/// and renames it over the old store only on success, so stale facts never survive a rebuild
/// and a failed build leaves the previous store intact. (The temporary name keeps the `.rl`
/// extension because Relate picks single-file mode from it.)
pub fn build(
    store_path: impl AsRef<Path>,
    glottolog_dir: impl AsRef<Path>,
    hf: Option<&str>,
    speakers: Option<&str>,
    evals: Option<&str>,
    caveats: caveats::Files,
    dialects: bool,
) -> Result<BuildReport> {
    if (caveats.datasets.is_some() || caveats.languages.is_some()) && hf.is_none() {
        anyhow::bail!("--caveats and --language-caveats need --hf: caveats attach to datasets from the HF metadata");
    }
    if evals.is_some() && hf.is_none() {
        anyhow::bail!(
            "--evals needs --hf: evaluation results attach to models from the HF metadata"
        );
    }
    let target = store_path.as_ref().to_path_buf();
    let tmp = building_path(&target);
    if tmp.exists() {
        std::fs::remove_file(&tmp).with_context(|| format!("removing stale {}", tmp.display()))?;
    }
    let report = {
        let mut store = Store::open(&tmp, false)?;
        store.init_schema()?;
        let glottolog = glottolog::load(&mut store, glottolog_dir, dialects)?;
        let speakers = match speakers {
            Some(path) => Some(linguameta::load(&mut store, &linguameta::read(path)?)?),
            None => None,
        };
        let (huggingface, verdicts, disclosure) = match hf {
            Some(path) => {
                let loaded = huggingface::load(&mut store, path)?;
                queries::compute_verdicts(&mut store)?;
                training_data::compute(&mut store)?;
                let verdicts = store.rows(
                    "MATCH (m:Model) RETURN m.base_verdict AS verdict, count(*) AS models ORDER BY verdict",
                    Json::Null,
                )?;
                let disclosure = store.rows(
                    "MATCH (m:Model) WHERE m.stub = false
                     RETURN m.data_disclosure AS disclosure, count(*) AS models
                     ORDER BY disclosure",
                    Json::Null,
                )?;
                (Some(loaded), verdicts, disclosure)
            }
            None => (None, Vec::new(), Vec::new()),
        };
        // Before evals, so caveats can only match datasets from the HF metadata, not stubs
        // that evaluation results create.
        let dataset_caveats = match caveats.datasets {
            Some(path) => Some(caveats::load(&mut store, &caveats::read(path)?)?),
            None => None,
        };
        let language_caveats = match caveats.languages {
            Some(path) => Some(caveats::load_languages(
                &mut store,
                &caveats::read_languages(path)?,
            )?),
            None => None,
        };
        // After verdicts: loading results adds no models and never changes a verdict.
        let evals = match evals {
            Some(path) => Some(evals::load(&mut store, path)?),
            None => None,
        };
        BuildReport {
            glottolog,
            huggingface,
            speakers,
            verdicts,
            disclosure,
            evals,
            caveats: dataset_caveats,
            language_caveats,
        }
    };
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&tmp, &target)
        .with_context(|| format!("moving {} to {}", tmp.display(), target.display()))?;
    Ok(report)
}

/// `data/atlas.rl` -> `data/atlas.building.rl`.
pub fn building_path(target: &Path) -> PathBuf {
    let stem = target
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("atlas");
    target.with_file_name(format!("{stem}.building.rl"))
}
