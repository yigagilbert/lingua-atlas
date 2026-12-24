//! Lingua Atlas: the world's languages and their AI resources as one Relate graph.

pub mod build;
pub mod caveats;
pub mod codes;
pub mod db;
pub mod digest;
pub mod evals;
pub mod glottolog;
pub mod huggingface;
pub mod licenses;
pub mod linguameta;
pub mod queries;
pub mod training_data;

pub const DEFAULT_STORE: &str = "data/atlas.rl";
pub const DEFAULT_HF: &str = "data/raw/hf.jsonl";
pub const DEFAULT_SPEAKERS: &str = "data/raw/linguameta.tsv";
pub const DEFAULT_EVALS: &str = "data/raw/evals.jsonl";
pub const DEFAULT_CAVEATS: &str = "data/curation/dataset_caveats.tsv";
