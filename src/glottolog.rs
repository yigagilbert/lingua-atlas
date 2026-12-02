//! Load Glottolog (CLDF export) into the graph.
//!
//! Source: <https://github.com/glottolog/glottolog-cldf> (CC-BY-4.0). Clone it and point
//! `--glottolog` at its `cldf/` directory.
//!
//! Creates:
//! - `(:Languoid {glottocode, name, level, iso, macroarea, lat, lon, endangerment, family,
//!   description_level})`, where `family` is the top-level family glottocode (the languoid
//!   itself if top-level) and `description_level` is Glottolog's most extensive description
//!   (`med`: `long_grammar`, `grammar`, `grammar_sketch`, `phonology_or_text`,
//!   `wordlist_or_less`);
//!   `:Language` is added for level = "language"
//! - `(:Languoid)-[:CHILD_OF]->(:Languoid)`: parent in the classification
//! - `(:Languoid)-[:SPOKEN_IN]->(:Country {code, name})`

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value as Json};

use crate::db::Store;

const UPSERT_LANGUOIDS: &str = "
UNWIND $rows AS r
MERGE (n:Languoid {glottocode: r.glottocode})
SET n.name = r.name, n.level = r.level, n.iso = r.iso, n.macroarea = r.macroarea,
    n.lat = r.lat, n.lon = r.lon, n.endangerment = r.endangerment, n.family = r.family,
    n.description_level = r.description_level
FOREACH (_ IN CASE WHEN r.level = 'language' THEN [1] ELSE [] END | SET n:Language)
";

const LINK_PARENTS: &str = "
UNWIND $rows AS r
MATCH (c:Languoid {glottocode: r.child}), (p:Languoid {glottocode: r.parent})
MERGE (c)-[:CHILD_OF]->(p)
";

const LINK_COUNTRIES: &str = "
UNWIND $rows AS r
MERGE (c:Country {code: r.code}) SET c.name = r.name
WITH c, r
MATCH (l:Languoid {glottocode: r.glottocode})
MERGE (l)-[:SPOKEN_IN]->(c)
";

#[derive(Debug, Default)]
pub struct LoadReport {
    pub languoids: usize,
    pub child_of: usize,
    pub spoken_in: usize,
}

struct Values {
    parent: HashMap<String, String>,
    root: HashMap<String, String>,
    endangerment: HashMap<String, String>,
    /// Most extensive description (`med`), as Glottolog's code name without the prefix.
    description: HashMap<String, String>,
}

fn read_values(dir: &Path) -> Result<Values> {
    let path = dir.join("values.csv");
    let mut reader = csv::Reader::from_path(&path).with_context(|| format!("reading {path:?}"))?;
    let headers = reader.headers()?.clone();
    let col = |name: &str| {
        headers
            .iter()
            .position(|h| h == name)
            .context(name.to_string())
    };
    let (lang, param, value, code) = (
        col("Language_ID")?,
        col("Parameter_ID")?,
        col("Value")?,
        col("Code_ID")?,
    );

    let mut out = Values {
        parent: HashMap::new(),
        root: HashMap::new(),
        endangerment: HashMap::new(),
        description: HashMap::new(),
    };
    for record in reader.records() {
        let record = record?;
        match &record[param] {
            "classification" if !record[value].is_empty() => {
                let chain: Vec<&str> = record[value].split('/').collect();
                out.parent
                    .insert(record[lang].to_string(), chain[chain.len() - 1].to_string());
                out.root
                    .insert(record[lang].to_string(), chain[0].to_string());
            }
            "aes" if !record[code].is_empty() => {
                let status = record[code].trim_start_matches("aes-").to_string();
                out.endangerment.insert(record[lang].to_string(), status);
            }
            "med" if !record[code].is_empty() => {
                let level = record[code].trim_start_matches("med-").to_string();
                out.description.insert(record[lang].to_string(), level);
            }
            _ => {}
        }
    }
    Ok(out)
}

fn opt(s: &str) -> Json {
    if s.is_empty() {
        Json::Null
    } else {
        Json::String(s.to_string())
    }
}

fn float(s: &str) -> Json {
    s.parse::<f64>().map(|f| json!(f)).unwrap_or(Json::Null)
}

fn country_name(code: &str) -> String {
    rust_iso3166::from_alpha2(code)
        .map(|c| c.name.to_string())
        .unwrap_or_else(|| code.to_string())
}

pub fn load(
    store: &mut Store,
    dir: impl AsRef<Path>,
    include_dialects: bool,
) -> Result<LoadReport> {
    let dir = dir.as_ref();
    let values = read_values(dir)?;

    let path = dir.join("languages.csv");
    let mut reader = csv::Reader::from_path(&path).with_context(|| format!("reading {path:?}"))?;
    let headers = reader.headers()?.clone();
    let col = |name: &str| {
        headers
            .iter()
            .position(|h| h == name)
            .context(name.to_string())
    };
    let (id, name, level, iso, area, lat, lon, countries) = (
        col("ID")?,
        col("Name")?,
        col("Level")?,
        col("ISO639P3code")?,
        col("Macroarea")?,
        col("Latitude")?,
        col("Longitude")?,
        col("Countries")?,
    );

    let mut languoids = Vec::new();
    let mut spoken = Vec::new();
    let mut kept = HashSet::new();
    for record in reader.records() {
        let r = record?;
        if &r[level] == "dialect" && !include_dialects {
            continue;
        }
        let code = r[id].to_string();
        languoids.push(json!({
            "glottocode": code,
            "name": &r[name],
            "level": &r[level],
            "iso": opt(&r[iso]),
            "macroarea": opt(&r[area]),
            "lat": float(&r[lat]),
            "lon": float(&r[lon]),
            "endangerment": values.endangerment.get(&code),
            "description_level": values.description.get(&code),
            "family": values.root.get(&code).unwrap_or(&code),
        }));
        for cc in r[countries].split(';').filter(|c| !c.is_empty()) {
            spoken.push(json!({ "glottocode": code, "code": cc, "name": country_name(cc) }));
        }
        kept.insert(code);
    }

    let edges: Vec<Json> = values
        .parent
        .iter()
        .filter(|(c, p)| kept.contains(*c) && kept.contains(*p))
        .map(|(c, p)| json!({ "child": c, "parent": p }))
        .collect();

    Ok(LoadReport {
        languoids: store.write_batches(UPSERT_LANGUOIDS, &languoids, 2000)?,
        child_of: store.write_batches(LINK_PARENTS, &edges, 2000)?,
        spoken_in: store.write_batches(LINK_COUNTRIES, &spoken, 2000)?,
    })
}
