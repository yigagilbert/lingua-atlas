//! The atlas query pack. Each query answers one question a graph answers better than a table.
//!
//! Statuses are explicit: a missing or unknown licence is INCOMPLETE, never assumed fine.
//!
//! Commercial eligibility is decided by the whole base-model chain, not the model's own
//! card: `base_verdict` (computed at build time by [`BASE_VERDICTS`]) is
//! - BLOCKED if the model or any base model it derives from is non-commercial, or if any
//!   base model forbids derivatives;
//! - INCOMPLETE if any link in the chain has an unknown licence or wasn't fetched;
//! - CLEAR otherwise.
//!
//! Training-data licences are reported separately, as review flags (see
//! [`crate::training_data`]): whether a dataset's licence binds models trained on it is
//! legally unsettled, so they don't change coverage.

use anyhow::Result;
use serde_json::{json, Value as Json};

use crate::db::{Row, Store};

/// Tasks for which sign languages are excluded from the denominator.
pub const SPEECH_TASKS: &[&str] = &["asr", "tts", "speech-to-speech"];
/// Glottolog's top-level node for sign languages.
pub const SIGN_FAMILY: &str = "sign1238";

pub fn is_speech_task(task: &str) -> bool {
    SPEECH_TASKS.contains(&task)
}

/// Build-time pass over every model's full `DERIVED_FROM` chain (no depth limit; Cypher's
/// relationship uniqueness stops cycles). Sets:
/// - `base_verdict`: BLOCKED, INCOMPLETE or CLEAR (see the module docs);
/// - `chain_issue`: why, for the nearest link that decides it: `non-commercial`,
///   `no-derivatives`, `unavailable` (not publicly fetchable) or `unknown-licence`;
/// - `chain_issue_at`: the ID of that link (the model itself if the issue is its own).
///
/// A blocking issue anywhere in the chain wins over a nearer unverifiable one.
pub const BASE_VERDICTS: &str = r#"
MATCH (m:Model)
OPTIONAL MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH m, a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
WITH m, a, depth,
     CASE
       WHEN lic.commercial = false THEN 'non-commercial'
       WHEN depth > 0 AND lic.derivatives = false THEN 'no-derivatives'
       WHEN coalesce(a.stub, false) THEN 'unavailable'
       WHEN lic.commercial IS NULL THEN 'unknown-licence'
     END AS issue
ORDER BY depth
WITH m, collect(CASE WHEN issue IS NOT NULL THEN {id: a.id, issue: issue} END) AS issues
WITH m, issues, [x IN issues WHERE x.issue IN ['non-commercial', 'no-derivatives']] AS blocks
SET m.base_verdict = CASE
      WHEN size(blocks) > 0 THEN 'BLOCKED'
      WHEN size(issues) > 0 THEN 'INCOMPLETE'
      ELSE 'CLEAR'
    END,
    m.chain_issue = CASE
      WHEN size(blocks) > 0 THEN blocks[0].issue
      WHEN size(issues) > 0 THEN issues[0].issue
    END,
    m.chain_issue_at = CASE
      WHEN size(blocks) > 0 THEN blocks[0].id
      WHEN size(issues) > 0 THEN issues[0].id
    END
"#;

pub fn compute_verdicts(store: &mut Store) -> Result<()> {
    store.rows(BASE_VERDICTS, Json::Null)?;
    Ok(())
}

/// Look up a languoid by name, ISO 639-3 code or glottocode.
pub const FIND: &str = r#"
MATCH (l:Languoid)
WHERE toLower(l.name) CONTAINS toLower($q) OR l.iso = toLower($q) OR l.glottocode = $q
OPTIONAL MATCH (l)-[:SPOKEN_IN]->(c:Country)
RETURN l.glottocode AS glottocode, l.name AS name, l.level AS level, l.iso AS iso,
       collect(c.code) AS countries
ORDER BY CASE WHEN toLower(l.name) = toLower($q) OR l.iso = toLower($q) THEN 0 ELSE 1 END, l.name
LIMIT 15
"#;

/// Q1. Coverage status of a country's languages for a task.
///
/// Only *targeted* models count as coverage: models whose card lists at most `$max_langs`
/// languages (dedicated or regional). A model listing 1,000+ languages is recorded but doesn't
/// make a language COVERED; a language with only such models is MULTILINGUAL_ONLY.
/// A targeted model counts as commercial only if its base-model chain is CLEAR.
/// Publishers (the HF namespace) are counted too, so one author's experiment sweep reads as one.
/// For speech tasks, sign languages are left out (`$speech`).
///
/// Also returned: `speakers_in_country` (LinguaMeta figure on this country's `SPOKEN_IN`
/// edge, or null), `speakers_total` (LinguaMeta, all countries) and `description_level`
/// (Glottolog `med`). These don't affect the status.
///
/// `evaluated_clear` (also no effect on the status): targeted CLEAR models that report a WER
/// or CER on their model card for this language, on a split that isn't a training split. A
/// result is for this language when its `language_iso` (from the dataset config) is this
/// language's ISO code, or when it has no `language_iso`, its dataset is a fetched
/// (non-stub) Dataset that COVERS this language, and this is the only language that both
/// the model and the dataset cover (`dataset_language_iso`, set at build time). Nothing
/// else counts.
pub const GAPS: &str = r#"
MATCH (:Country {code: $country})<-[sp:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
OPTIONAL MATCH (a)-[:COVERS]->(l)
WHERE EXISTS { (a)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, sp.speakers AS speakers_in_country, a,
     coalesce(a:Model AND a.language_count <= $max_langs, false) AS targeted
WITH l, speakers_in_country,
     count(DISTINCT CASE WHEN targeted THEN a.id END) AS targeted_models,
     count(DISTINCT CASE WHEN targeted THEN split(a.id, '/')[0] END) AS targeted_publishers,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'CLEAR' THEN a.id END) AS commercial_clear,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'INCOMPLETE' THEN a.id END) AS unverified,
     count(DISTINCT CASE WHEN a:Model THEN a.id END) AS all_models,
     count(DISTINCT CASE WHEN a:Dataset THEN a.id END) AS datasets,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'CLEAR' AND EXISTS {
         MATCH (a)-[r:REPORTS]->(:Dataset)
         WHERE r.metric IN ['wer', 'cer'] AND NOT coalesce(r.training_split, false)
           AND (r.language_iso = l.iso OR r.dataset_language_iso = l.iso)
       } THEN a.id END) AS evaluated_clear
RETURN l.name AS language, l.glottocode AS glottocode, l.iso AS iso,
       l.endangerment AS endangerment,
       targeted_models, targeted_publishers, commercial_clear, unverified, all_models, datasets,
       CASE
         WHEN all_models = 0 AND datasets = 0 THEN 'NOTHING'
         WHEN all_models = 0 THEN 'DATA_ONLY'
         WHEN targeted_models = 0 THEN 'MULTILINGUAL_ONLY'
         WHEN commercial_clear > 0 THEN 'COVERED'
         WHEN unverified > 0 THEN 'INCOMPLETE'
         ELSE 'NON_COMMERCIAL_ONLY'
       END AS status,
       speakers_in_country, l.speakers_total AS speakers_total,
       l.description_level AS description_level, evaluated_clear
ORDER BY commercial_clear, unverified, targeted_publishers, targeted_models, all_models,
         datasets, language
"#;

/// Q1b. Data-ready gaps: languages of a country with no targeted model whose base-model chain
/// is CLEAR for the task, but with at least one targeted dataset for the task
/// (`language_count <= $max_langs`) whose licence allows commercial use. Someone could train
/// a commercially usable model from public data today.
///
/// `status` is the language's GAPS status, recomputed here with the same rules so the query
/// stands alone (no CALL subquery, which Relate's MCP `read_cypher` refuses). A data-ready
/// language always has a dataset and no CLEAR targeted model, so only DATA_ONLY,
/// MULTILINGUAL_ONLY, INCOMPLETE and NON_COMMERCIAL_ONLY can occur. Datasets are listed most-downloaded first. Datasets with an unknown licence
/// count as `other_datasets`, never as commercial. For speech tasks, sign languages are left
/// out (`$speech`).
///
/// Curated caveats don't change readiness. `dataset_caveats` lists the commercial datasets
/// counted here that carry one (`id: code`), and `verified_commercial_datasets` counts the
/// commercial datasets without any caveat. A caveat on the dataset's `COVERS` edge counts only
/// for that language and the tasks in `caveat_tasks`.
pub const DATA_READY: &str = r#"
MATCH (:Country {code: $country})<-[sp:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
  AND NOT EXISTS {
    MATCH (l)<-[:COVERS]-(m:Model)-[:FOR_TASK]->(:Task {name: $task})
    WHERE m.language_count <= $max_langs AND m.base_verdict = 'CLEAR'
  }
MATCH (l)<-[cov:COVERS]-(d:Dataset)-[:FOR_TASK]->(:Task {name: $task})
WHERE d.language_count <= $max_langs
OPTIONAL MATCH (d)-[:LICENSED_AS]->(lic:License)
WITH l, sp, d, coalesce(lic.commercial = true, false) AS commercial,
     coalesce(d.caveat, CASE WHEN $task IN coalesce(cov.caveat_tasks, []) THEN cov.caveat END)
       AS caveat
ORDER BY d.downloads DESC, d.id
WITH l, sp.speakers AS speakers_in_country,
     collect(DISTINCT CASE WHEN commercial THEN d.id END) AS commercial_ids,
     count(DISTINCT CASE WHEN NOT commercial THEN d.id END) AS other_datasets,
     collect(DISTINCT CASE WHEN commercial AND caveat IS NOT NULL
                           THEN d.id + ': ' + caveat END) AS dataset_caveats,
     count(DISTINCT CASE WHEN commercial AND caveat IS NULL THEN d.id END)
       AS verified_commercial_datasets
WHERE size(commercial_ids) > 0
OPTIONAL MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, speakers_in_country, commercial_ids, other_datasets, dataset_caveats,
     verified_commercial_datasets,
     count(DISTINCT m.id) AS all_models,
     count(DISTINCT CASE WHEN m.language_count <= $max_langs THEN m.id END) AS targeted_models,
     count(DISTINCT CASE WHEN m.language_count <= $max_langs AND m.base_verdict = 'INCOMPLETE'
                         THEN m.id END) AS unverified
WITH l, speakers_in_country, commercial_ids, other_datasets, dataset_caveats,
     verified_commercial_datasets,
     CASE
       WHEN all_models = 0 THEN 'DATA_ONLY'
       WHEN targeted_models = 0 THEN 'MULTILINGUAL_ONLY'
       WHEN unverified > 0 THEN 'INCOMPLETE'
       ELSE 'NON_COMMERCIAL_ONLY'
     END AS status
RETURN l.name AS language, l.glottocode AS glottocode, status,
       size(commercial_ids) AS commercial_datasets, commercial_ids[0..5] AS example_datasets,
       other_datasets, speakers_in_country, l.description_level AS description_level,
       dataset_caveats, verified_commercial_datasets
ORDER BY speakers_in_country IS NULL, speakers_in_country DESC, commercial_datasets DESC,
         language
"#;

/// Q2. Closest related languages (Glottolog tree distance) that have targeted models for a
/// task, excluding the language itself. With `$commercial`, only models whose base-model
/// chain is CLEAR count. The family filter prunes; the distance is a path walk over CHILD_OF.
pub const NEAREST: &str = r#"
MATCH (t:Language)
WHERE t.glottocode = $lang OR t.iso = $lang
MATCH (m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs AND (NOT $commercial OR m.base_verdict = 'CLEAR')
MATCH (m)-[:COVERS]->(o:Language)
WHERE o.family = t.family AND o <> t
WITH t, o, collect(DISTINCT m.id) AS model_ids
MATCH p = shortestPath((t)-[:CHILD_OF*1..60]-(o))
WITH t, o, model_ids, p, length(p) AS distance
RETURN t.name AS target, o.name AS related_language, o.glottocode AS glottocode,
       distance, [n IN nodes(p) | n.name] AS tree_path,
       size(model_ids) AS model_count, model_ids[0..5] AS example_models
ORDER BY distance, model_count DESC
LIMIT $k
"#;

/// Q3a. A model's base-model chain, each ancestor once at its shortest depth, with licences.
/// No depth limit.
pub const LINEAGE_BASE: &str = r#"
MATCH (m:Model {id: $id})
MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
RETURN a.id AS artifact, 'base model' AS role, depth, coalesce(a.stub, false) AS stub,
       lic.id AS license, lic.commercial AS commercial, lic.derivatives AS derivatives
ORDER BY depth, artifact
"#;

/// Q3b. Datasets that the model or any of its base models declares as training data, with
/// licences. `depth` 1 is the model's own data; more means inherited through a base model.
/// `declared_by` is the nearest chain link that declares the dataset.
pub const LINEAGE_DATA: &str = r#"
MATCH (m:Model {id: $id})
MATCH p = (m)-[:DERIVED_FROM*0..]->(by:Model)-[:TRAINED_ON]->(d:Dataset)
WITH d, by, min(length(p)) AS hops
ORDER BY hops, by.id
WITH d, min(hops) AS depth, collect(by.id)[0] AS declared_by
OPTIONAL MATCH (d)-[:LICENSED_AS]->(lic:License)
RETURN d.id AS artifact, 'training data' AS role, depth, declared_by,
       coalesce(d.stub, false) AS stub,
       lic.id AS license, lic.commercial AS commercial, lic.derivatives AS derivatives,
       d.license_name AS license_name, d.license_link AS license_link, d.gated AS gated
ORDER BY depth, artifact
"#;

/// Q3c. How many training datasets each link of a model's base-model chain declares, and any
/// references on its card that aren't repo IDs (a local file, a URL).
pub const LINEAGE_DISCLOSURE: &str = r#"
MATCH (m:Model {id: $id})
MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:TRAINED_ON]->(d:Dataset)
RETURN a.id AS artifact, depth, coalesce(a.stub, false) AS stub,
       count(DISTINCT d.id) AS datasets, a.unresolvable_refs AS unresolvable_refs
ORDER BY depth, artifact
"#;

/// Q4. Languages without a targeted model for a task, ranked by their nearest relative that
/// has one. With `$commercial`, "has one" means a targeted model with a CLEAR base-model
/// chain, both for deciding what is a gap and for choosing sources.
pub const TRANSFER_READY: &str = r#"
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
  AND NOT EXISTS {
    MATCH (l)<-[:COVERS]-(m0:Model)-[:FOR_TASK]->(:Task {name: $task})
    WHERE m0.language_count <= $max_langs AND (NOT $commercial OR m0.base_verdict = 'CLEAR')
  }
WITH DISTINCT l
MATCH (m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs AND (NOT $commercial OR m.base_verdict = 'CLEAR')
MATCH (m)-[:COVERS]->(o:Language)
WHERE o.family = l.family AND o <> l
WITH l, o, count(DISTINCT m) AS models
MATCH p = shortestPath((l)-[:CHILD_OF*1..60]-(o))
WITH l, o, models, length(p) AS distance
ORDER BY distance, models DESC
WITH l, collect({language: o.name, glottocode: o.glottocode, distance: distance, models: models})[0] AS best
WHERE best.distance <= $max_distance
RETURN l.name AS gap_language, l.glottocode AS glottocode, l.endangerment AS endangerment,
       best.language AS nearest_resourced, best.distance AS distance, best.models AS models
ORDER BY distance, gap_language
"#;

/// How many languages count as gaps under the same rules as [`TRANSFER_READY`], so the CLI
/// can report the ones without a resourced relative within range.
pub const TRANSFER_GAP_COUNT: &str = r#"
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
  AND NOT EXISTS {
    MATCH (l)<-[:COVERS]-(m0:Model)-[:FOR_TASK]->(:Task {name: $task})
    WHERE m0.language_count <= $max_langs AND (NOT $commercial OR m0.base_verdict = 'CLEAR')
  }
RETURN count(DISTINCT l) AS gaps
"#;

/// Models covering one language for a task, narrowest first, to see what "coverage" means.
/// Tiers: dedicated (<= 10 languages, and within `$max_langs`), regional (<= `$max_langs`),
/// broad (more).
pub const MODELS: &str = r#"
MATCH (l:Language)
WHERE l.glottocode = $lang OR l.iso = $lang
MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
OPTIONAL MATCH (m)-[:LICENSED_AS]->(lic:License)
RETURN m.id AS model, m.language_count AS languages, lic.id AS license,
       m.base_verdict AS base_chain, m.chain_issue AS issue, m.chain_issue_at AS issue_at,
       m.downloads AS downloads,
       CASE
         WHEN m.language_count > $max_langs THEN 'broad'
         WHEN m.language_count <= 10 THEN 'dedicated'
         ELSE 'regional'
       END AS kind
ORDER BY languages, downloads DESC
"#;

/// Model-card evaluation results for one language, per covering model, with the model's tier
/// and base-model chain verdict. A result is shown when its `language_iso` is this language
/// (`attributed_by = 'config'`) or it has none: then `'dataset covers language'` if its
/// dataset is a fetched Dataset that COVERS the language and no other language is covered by
/// both the model and the dataset; `'language ambiguous'` if the dataset COVERS the language
/// but the model and dataset share another language too; else `'language unknown'`.
/// Ambiguous and unknown rows are shown, never counted. Results whose config names another
/// language are left out.
/// `counts` says whether the row counts toward `evaluated_clear` in GAPS. Rows run per
/// dataset, WER before CER, then by scale (percent, fraction, unknown) and value, so values
/// are only ranked against the same metric and scale; `lowest_in_group` marks the lowest
/// value for that dataset, metric and scale.
pub const EVALS: &str = r#"
MATCH (l:Language)
WHERE l.glottocode = $lang OR l.iso = $lang
MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
MATCH (m)-[r:REPORTS]->(d:Dataset)
WHERE r.language_iso = l.iso OR r.language_iso IS NULL
WITH l, m, r, d,
     CASE
       WHEN m.language_count > $max_langs THEN 'broad'
       WHEN m.language_count <= 10 THEN 'dedicated'
       ELSE 'regional'
     END AS tier,
     CASE
       WHEN r.language_iso IS NOT NULL THEN 'config'
       WHEN r.dataset_language_iso = l.iso THEN 'dataset covers language'
       WHEN coalesce(r.shared_language_count, 0) > 1 AND EXISTS { (d)-[:COVERS]->(l) }
         THEN 'language ambiguous'
       ELSE 'language unknown'
     END AS attributed_by
WITH d.id AS dataset, r.metric AS metric, r.scale AS scale, min(r.value) AS lowest,
     collect({dataset_name: r.dataset_name, config: r.config, split: r.split,
              training_split: coalesce(r.training_split, false), value: r.value,
              fraction: r.value_fraction, model: m.id, tier: tier,
              base_verdict: m.base_verdict, attributed_by: attributed_by,
              verified: r.verified}) AS results
UNWIND results AS x
RETURN dataset, x.dataset_name AS dataset_name, x.config AS config, x.split AS split,
       x.training_split AS training_split, metric, x.value AS value, scale,
       x.fraction AS fraction, x.value = lowest AS lowest_in_group, x.model AS model,
       x.tier AS tier, x.base_verdict AS base_verdict, x.attributed_by AS attributed_by,
       x.verified AS verified,
       (metric IN ['wer', 'cer'] AND x.tier <> 'broad' AND x.base_verdict = 'CLEAR'
        AND x.attributed_by IN ['config', 'dataset covers language']
        AND NOT x.training_split) AS counts
ORDER BY dataset, CASE metric WHEN 'wer' THEN 0 WHEN 'cer' THEN 1 ELSE 2 END, metric,
         CASE scale WHEN 'percent' THEN 0 WHEN 'fraction' THEN 1 ELSE 2 END, value, model,
         split
"#;

/// Highest-leverage fix: for a country and task, the links in base-model chains that keep
/// targeted models from being CLEAR, ranked by how many languages would become COVERED if
/// that one link were CLEAR (public, with a licence allowing commercial use and, for a base
/// model, derivatives).
///
/// Rows are grouped by `chain_issue_at` (the deciding link) over the country's targeted
/// INCOMPLETE and BLOCKED models; `models` lists them. A model is *fixable* by a link when
/// that link is the only issue anywhere in its chain (same issue rules as
/// [`BASE_VERDICTS`]). `languages` are the country's languages with no CLEAR targeted model
/// today that a fixable model covers: every other targeted model they have stays
/// non-CLEAR, so fixing the link is what changes their status. The result assumes the
/// fixed link's own, still unknown, chain is clean. `languages` come in name order and
/// `models` in order of the first language they cover, so MCP and the CLI agree row for row.
pub const LEVERAGE: &str = r#"
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
MATCH (l)<-[:COVERS]-(m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs AND m.base_verdict IN ['INCOMPLETE', 'BLOCKED']
WITH DISTINCT m
MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH m, a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
WITH m, a,
     CASE
       WHEN lic.commercial = false THEN 'non-commercial'
       WHEN depth > 0 AND lic.derivatives = false THEN 'no-derivatives'
       WHEN coalesce(a.stub, false) THEN 'unavailable'
       WHEN lic.commercial IS NULL THEN 'unknown-licence'
     END AS issue
WITH m, collect(DISTINCT CASE WHEN issue IS NOT NULL THEN a.id END) AS issue_links
MATCH (m)-[:COVERS]->(l:Language)-[:SPOKEN_IN]->(:Country {code: $country})
WHERE NOT ($speech AND l.family = 'sign1238')
WITH m, issue_links, l,
     size(issue_links) = 1 AND issue_links[0] = m.chain_issue_at AS fixable,
     EXISTS {
       MATCH (l)<-[:COVERS]-(c:Model)-[:FOR_TASK]->(:Task {name: $task})
       WHERE c.language_count <= $max_langs AND c.base_verdict = 'CLEAR'
     } AS covered
ORDER BY l.name, m.id
WITH m.chain_issue_at AS link, m.chain_issue AS issue,
     collect(DISTINCT m.id) AS models,
     collect(DISTINCT CASE WHEN fixable AND NOT covered THEN l.name END) AS languages
RETURN link, issue, size(languages) AS languages_gained, languages, models
ORDER BY languages_gained DESC, size(models) DESC, link
"#;

/// Store summary.
pub const STATS: &str = r#"
CALL () { MATCH (n:Language) RETURN count(n) AS languages }
CALL () { MATCH (n:Languoid {level: 'family'}) RETURN count(n) AS families }
CALL () { MATCH (n:Country) RETURN count(n) AS countries }
CALL () { MATCH (n:Model) WHERE n.stub = false RETURN count(n) AS models }
CALL () { MATCH (n:Dataset) WHERE n.stub = false RETURN count(n) AS datasets }
CALL () { MATCH (n) WHERE n.stub = true RETURN count(n) AS stubs }
CALL () { MATCH ()-[r]->() RETURN count(r) AS relationships }
RETURN languages, families, countries, models, datasets, stubs, relationships
"#;

/// Verdict over the base-model chain rows of [`LINEAGE_BASE`]: BLOCKED if any link is
/// non-commercial or an ancestor forbids derivatives, INCOMPLETE if any is unknown or a
/// stub, else CLEAR. Must agree with [`BASE_VERDICTS`].
pub fn lineage_verdict(rows: &[Row]) -> &'static str {
    if rows.is_empty() {
        return "NOT_FOUND";
    }
    let blocked = rows.iter().any(|r| {
        r["commercial"] == false
            || (r["derivatives"] == false && r["depth"].as_i64().unwrap_or(0) > 0)
    });
    if blocked {
        return "BLOCKED";
    }
    if rows
        .iter()
        .any(|r| r["stub"] == true || r["commercial"].is_null())
    {
        return "INCOMPLETE";
    }
    "CLEAR"
}

/// GAPS statuses in the order the summary reports them.
pub const STATUSES: &[&str] = &[
    "COVERED",
    "INCOMPLETE",
    "NON_COMMERCIAL_ONLY",
    "MULTILINGUAL_ONLY",
    "DATA_ONLY",
    "NOTHING",
];

/// Sum of a column over the rows where it is a number. Nulls are skipped, not replaced.
fn sum(rows: &[&Row], key: &str) -> i64 {
    rows.iter().filter_map(|r| r[key].as_i64()).sum()
}

/// Status counts per country and threshold (the tables in docs/findings.md), plus speaker
/// sums and data-ready counts.
///
/// Columns: `country`, `max_langs`, `languages`, `listed`, one count per status; then
/// `with_speaker_figure` (languages with a LinguaMeta figure for that country),
/// `<status>_speakers` (sum of `speakers_in_country` over languages that have one), `ready`
/// and `ready_speakers` ([`DATA_READY`]). Total population is never used in place of a
/// missing country figure.
pub fn summary(
    store: &mut Store,
    countries: &[String],
    thresholds: &[i64],
    task: &str,
) -> Result<Vec<Row>> {
    let mut out = Vec::new();
    for country in countries {
        let country = country.trim().to_uppercase();
        for &threshold in thresholds {
            let params = json!({ "country": country, "task": task,
                                 "max_langs": threshold, "speech": is_speech_task(task) });
            let rows = store.rows(GAPS, params.clone())?;
            let ready = store.rows(DATA_READY, params)?;
            let with_status = |status: &str| -> Vec<&Row> {
                rows.iter().filter(|r| r["status"] == status).collect()
            };
            let listed = rows
                .iter()
                .filter(|r| r["all_models"].as_i64().unwrap_or(0) > 0)
                .count();
            let mut row = Row::new();
            row.insert("country".into(), json!(country));
            row.insert("max_langs".into(), json!(threshold));
            row.insert("languages".into(), json!(rows.len()));
            row.insert("listed".into(), json!(listed));
            for status in STATUSES {
                row.insert(status.to_lowercase(), json!(with_status(status).len()));
            }
            let with_figure = rows
                .iter()
                .filter(|r| r["speakers_in_country"].is_i64())
                .count();
            row.insert("with_speaker_figure".into(), json!(with_figure));
            for status in STATUSES {
                row.insert(
                    format!("{}_speakers", status.to_lowercase()),
                    json!(sum(&with_status(status), "speakers_in_country")),
                );
            }
            row.insert("ready".into(), json!(ready.len()));
            row.insert(
                "ready_speakers".into(),
                json!(sum(
                    &ready.iter().collect::<Vec<_>>(),
                    "speakers_in_country"
                )),
            );
            let covered_evaluated = rows
                .iter()
                .filter(|r| r["status"] == "COVERED")
                .filter(|r| r["evaluated_clear"].as_i64().unwrap_or(0) > 0)
                .count();
            row.insert("covered_evaluated".into(), json!(covered_evaluated));
            let ready_verified = ready
                .iter()
                .filter(|r| r["verified_commercial_datasets"].as_i64().unwrap_or(0) > 0)
                .count();
            row.insert("ready_verified".into(), json!(ready_verified));
            out.push(row);
        }
    }
    Ok(out)
}
