//! Store access, schema, and conversion between Relate values and JSON.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use relate::{Connection, Database, OpenMode, OpenOptions, Value};
use serde_json::{json, Map, Value as Json};

pub type Row = Map<String, Json>;

pub const SCHEMA: &[&str] = &[
    "CREATE CONSTRAINT languoid_id IF NOT EXISTS FOR (n:Languoid) REQUIRE n.glottocode IS UNIQUE",
    "CREATE CONSTRAINT country_id IF NOT EXISTS FOR (n:Country) REQUIRE n.code IS UNIQUE",
    "CREATE CONSTRAINT model_id IF NOT EXISTS FOR (n:Model) REQUIRE n.id IS UNIQUE",
    "CREATE CONSTRAINT dataset_id IF NOT EXISTS FOR (n:Dataset) REQUIRE n.id IS UNIQUE",
    "CREATE CONSTRAINT license_id IF NOT EXISTS FOR (n:License) REQUIRE n.id IS UNIQUE",
    "CREATE CONSTRAINT task_id IF NOT EXISTS FOR (n:Task) REQUIRE n.name IS UNIQUE",
    "CREATE INDEX languoid_iso IF NOT EXISTS FOR (n:Languoid) ON (n.iso)",
    "CREATE INDEX languoid_name IF NOT EXISTS FOR (n:Languoid) ON (n.name)",
];

/// An open store plus one connection. Keep the `Database` alive as long as the connection.
pub struct Store {
    _db: Database,
    pub conn: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>, read_only: bool) -> Result<Self> {
        let path = path.as_ref();
        let uri = path
            .to_str()
            .ok_or_else(|| anyhow!("store path is not UTF-8"))?;
        let db = if read_only {
            Database::open_with(uri, OpenOptions::with_mode(OpenMode::ReadOnly))
        } else {
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent)?;
            }
            Database::open(uri)
        }
        .with_context(|| format!("opening store {uri}"))?;
        let conn = db.connect()?;
        Ok(Self { _db: db, conn })
    }

    pub fn init_schema(&mut self) -> Result<()> {
        for statement in SCHEMA {
            self.conn.query(statement)?;
        }
        Ok(())
    }

    /// Run Cypher with JSON parameters and return rows as JSON objects.
    pub fn rows(&mut self, cypher: &str, params: Json) -> Result<Vec<Row>> {
        let params: BTreeMap<String, Value> = match &params {
            Json::Null => BTreeMap::new(),
            other => relate::params_from_value(other).map_err(|e| anyhow!(e))?,
        };
        let result = self
            .conn
            .query_with_params(cypher, params)
            .with_context(|| format!("query failed:\n{cypher}"))?;
        let columns = result.header.columns.clone();
        Ok(result
            .rows
            .iter()
            .map(|row| {
                columns
                    .iter()
                    .cloned()
                    .zip(row.iter().map(to_json))
                    .collect()
            })
            .collect())
    }

    /// Run an `UNWIND $rows` write in batches. Returns rows written.
    pub fn write_batches(&mut self, cypher: &str, rows: &[Json], size: usize) -> Result<usize> {
        for chunk in rows.chunks(size.max(1)) {
            self.rows(cypher, json!({ "rows": chunk }))?;
        }
        Ok(rows.len())
    }
}

fn props(map: &relate::PropertyMap) -> Json {
    Json::Object(map.iter().map(|(k, v)| (k.clone(), to_json(v))).collect())
}

/// Convert a Relate value to JSON.
/// Nodes become `{"labels": [...], "properties": {...}}`, relationships
/// `{"type": "...", "properties": {...}}`, paths `{"nodes": [...], "relationships": [...]}`.
/// Other non-JSON values (temporal, point, UUID, vector, bytes) become their display strings.
pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Node(n) => {
            json!({ "labels": n.labels.as_ref(), "properties": props(&n.properties) })
        }
        Value::Relationship(r) => json!({ "type": r.rel_type, "properties": props(&r.properties) }),
        Value::Path(p) => json!({
            "nodes": p.nodes.iter().map(|n| to_json(&Value::Node(n.clone().into()))).collect::<Vec<_>>(),
            "relationships": p.rels.iter().map(|r| to_json(&Value::Relationship(r.clone().into()))).collect::<Vec<_>>(),
        }),
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => Json::String(s.to_string()),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Map(map) => Json::Object(map.iter().map(|(k, v)| (k.clone(), to_json(v))).collect()),
        other => Json::String(other.to_string()),
    }
}
