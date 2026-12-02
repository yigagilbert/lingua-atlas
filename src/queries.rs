//! The atlas query pack. Each query answers one question a graph answers better than a table.
//!
//! Statuses are explicit: a missing or unknown license is INCOMPLETE, never assumed fine.

use crate::db::Row;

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
/// Publishers (the HF namespace) are counted too, so one author's experiment sweep reads as one.
pub const GAPS: &str = r#"
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
OPTIONAL MATCH (a)-[:COVERS]->(l)
WHERE EXISTS { (a)-[:FOR_TASK]->(:Task {name: $task}) }
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
WITH l, a, lic, coalesce(a:Model AND a.language_count <= $max_langs, false) AS targeted
WITH l,
     count(DISTINCT CASE WHEN targeted THEN a.id END) AS targeted_models,
     count(DISTINCT CASE WHEN targeted THEN split(a.id, '/')[0] END) AS targeted_publishers,
     count(DISTINCT CASE WHEN targeted AND lic.commercial = true THEN a.id END) AS targeted_commercial,
     count(DISTINCT CASE WHEN targeted AND lic.commercial IS NULL THEN a.id END) AS targeted_unknown,
     count(DISTINCT CASE WHEN a:Model THEN a.id END) AS all_models,
     count(DISTINCT CASE WHEN a:Dataset THEN a.id END) AS datasets
RETURN l.name AS language, l.glottocode AS glottocode, l.iso AS iso,
       l.endangerment AS endangerment,
       targeted_models, targeted_publishers, targeted_commercial, all_models, datasets,
       CASE
         WHEN all_models = 0 AND datasets = 0 THEN 'NOTHING'
         WHEN all_models = 0 THEN 'DATA_ONLY'
         WHEN targeted_models = 0 THEN 'MULTILINGUAL_ONLY'
         WHEN targeted_commercial > 0 THEN 'COVERED'
         WHEN targeted_unknown > 0 THEN 'INCOMPLETE'
         ELSE 'NON_COMMERCIAL_ONLY'
       END AS status
ORDER BY targeted_commercial, targeted_publishers, targeted_models, all_models, datasets, language
"#;

/// Q2. Closest related languages (Glottolog tree distance) that have targeted models for a task.
/// The family filter prunes; the distance itself is a path walk over CHILD_OF.
pub const NEAREST: &str = r#"
MATCH (t:Language)
WHERE t.glottocode = $lang OR t.iso = $lang
MATCH (m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs
MATCH (m)-[:COVERS]->(o:Language)
WHERE o.family = t.family
WITH t, o, collect(DISTINCT m.id) AS model_ids
MATCH p = shortestPath((t)-[:CHILD_OF*0..60]-(o))
WITH t, o, model_ids, p, length(p) AS distance
RETURN t.name AS target, o.name AS related_language, o.glottocode AS glottocode,
       distance, [n IN nodes(p) | n.name] AS tree_path,
       size(model_ids) AS model_count, model_ids[0..5] AS example_models
ORDER BY distance, model_count DESC
LIMIT $k
"#;

/// Q3. Everything a model inherits from (base models, training data), with licenses.
pub const LINEAGE: &str = r#"
MATCH (m:Model {id: $id})
MATCH path = (m)-[:DERIVED_FROM|TRAINED_ON*0..8]->(a)
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
RETURN a.id AS artifact, CASE WHEN a:Dataset THEN 'dataset' ELSE 'model' END AS kind,
       length(path) AS depth, coalesce(a.stub, false) AS stub,
       lic.id AS license, lic.commercial AS commercial,
       [r IN relationships(path) | type(r)] AS via
ORDER BY depth, artifact
"#;

/// Q4. Languages with no targeted model for a task, ranked by their nearest relative that has one.
pub const TRANSFER_READY: &str = r#"
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT EXISTS {
  MATCH (l)<-[:COVERS]-(m0:Model)-[:FOR_TASK]->(:Task {name: $task})
  WHERE m0.language_count <= $max_langs
}
WITH DISTINCT l
MATCH (m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs
MATCH (m)-[:COVERS]->(o:Language)
WHERE o.family = l.family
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

/// Models covering one language for a task, narrowest first, to see what "coverage" means.
/// Tiers: dedicated (<= 10 languages), regional (<= `$max_langs`), broad (more).
pub const MODELS: &str = r#"
MATCH (l:Language)
WHERE l.glottocode = $lang OR l.iso = $lang
MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
OPTIONAL MATCH (m)-[:LICENSED_AS]->(lic:License)
RETURN m.id AS model, m.language_count AS languages, lic.id AS license,
       m.downloads AS downloads,
       CASE
         WHEN m.language_count <= 10 THEN 'dedicated'
         WHEN m.language_count <= $max_langs THEN 'regional'
         ELSE 'broad'
       END AS kind
ORDER BY languages, downloads DESC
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

/// BLOCKED if any ancestor is non-commercial, INCOMPLETE if any is unknown or a stub, else CLEAR.
pub fn lineage_verdict(rows: &[Row]) -> &'static str {
    if rows.is_empty() {
        return "NOT_FOUND";
    }
    if rows.iter().any(|r| r["commercial"] == false) {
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
