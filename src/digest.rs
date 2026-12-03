//! A content digest of the store, independent of the file layout.
//!
//! Relate's single-file store doesn't come out byte-identical from two builds of the same
//! inputs (its storage layout differs), so file checksums can't show that a rebuild
//! reproduces the snapshot. The digest is a SHA-256 over a canonical export instead:
//!
//! - one line per node: `N`, its labels (sorted, joined with `:`), its properties;
//! - one line per relationship: `R`, its type, its start and end node by key property
//!   (`Languoid:<glottocode>`, `Country:<code>`, `Model:<id>`, `Dataset:<id>`,
//!   `License:<id>`, `Task:<name>`), its properties;
//! - properties as a map with sorted keys; strings JSON-escaped; integers in decimal;
//!   floats in Rust's shortest round-trip scientific form (`4.159e1`), so they never look
//!   like integers; lists in stored order;
//! - lines sorted bytewise, each ending in `\n`, hashed with SHA-256.
//!
//! Two stores with the same digest hold the same nodes, relationships and property values.

use anyhow::{bail, Result};
use serde_json::{json, Value as Json};
use sha2::{Digest, Sha256};

use crate::db::Store;

/// The key of a node, as used for relationship endpoints. Every label the atlas writes has
/// one; a node with none of them is an error, so nothing is silently left out.
const NODE_KEY: &str = "CASE
  WHEN n:Languoid THEN 'Languoid:' + n.glottocode
  WHEN n:Country THEN 'Country:' + n.code
  WHEN n:Model THEN 'Model:' + n.id
  WHEN n:Dataset THEN 'Dataset:' + n.id
  WHEN n:License THEN 'License:' + n.id
  WHEN n:Task THEN 'Task:' + n.name
END";

/// Canonical text of a property value.
pub fn canonical(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(u)) => u.to_string(),
            _ => format!("{:e}", n.as_f64().unwrap_or(f64::NAN)),
        },
        Json::String(s) => Json::String(s.clone()).to_string(),
        Json::Array(items) => format!(
            "[{}]",
            items.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let fields: Vec<String> = keys
                .iter()
                .map(|k| format!("{}:{}", Json::String((*k).clone()), canonical(&map[*k])))
                .collect();
            format!("{{{}}}", fields.join(","))
        }
    }
}

#[derive(Debug)]
pub struct ContentDigest {
    pub nodes: usize,
    pub relationships: usize,
    pub sha256: String,
}

pub fn digest(store: &mut Store) -> Result<ContentDigest> {
    let mut lines: Vec<String> = Vec::new();
    for row in store.rows(
        "MATCH (n) RETURN labels(n) AS labels, properties(n) AS props",
        Json::Null,
    )? {
        let mut labels: Vec<String> = row["labels"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|l| l.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        labels.sort();
        lines.push(format!(
            "N {} {}",
            labels.join(":"),
            canonical(&row["props"])
        ));
    }
    let nodes = lines.len();
    let keyless = store.rows(
        &format!("MATCH (n) WITH n, {NODE_KEY} AS key WHERE key IS NULL RETURN count(n) AS n"),
        Json::Null,
    )?;
    if keyless[0]["n"].as_i64().unwrap_or(0) > 0 {
        bail!(
            "{} nodes have no key property; the digest can't name their relationships",
            keyless[0]["n"]
        );
    }
    let types: Vec<String> = store
        .rows(
            "MATCH ()-[r]->() RETURN DISTINCT type(r) AS t ORDER BY t",
            Json::Null,
        )?
        .iter()
        .filter_map(|r| r["t"].as_str().map(String::from))
        .collect();
    let start = NODE_KEY.replace("n:", "a:").replace("n.", "a.");
    let end = NODE_KEY.replace("n:", "b:").replace("n.", "b.");
    for t in &types {
        let cypher = format!(
            "MATCH (a)-[r]->(b) WHERE type(r) = $t
             RETURN {start} AS a, {end} AS b, properties(r) AS props"
        );
        for row in store.rows(&cypher, json!({ "t": t }))? {
            lines.push(format!(
                "R {t} {} {} {}",
                canonical(&row["a"]),
                canonical(&row["b"]),
                canonical(&row["props"])
            ));
        }
    }
    let relationships = lines.len() - nodes;
    lines.sort_unstable();
    let mut hasher = Sha256::new();
    for line in &lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    let sha256 = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(ContentDigest {
        nodes,
        relationships,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_values() {
        assert_eq!(canonical(&json!(1)), "1");
        assert_eq!(canonical(&json!(1.0)), "1e0");
        assert_eq!(canonical(&json!(41.59)), "4.159e1");
        assert_eq!(
            canonical(&json!({"b": 1, "a": "x\"y"})),
            r#"{"a":"x\"y","b":1}"#
        );
        assert_eq!(canonical(&json!([2, 1])), "[2,1]");
        assert_eq!(canonical(&Json::Null), "null");
    }
}
