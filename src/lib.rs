//! Lingua Atlas: the world's languages and their AI resources as one Relate graph.

pub mod build;
pub mod codes;
pub mod db;
pub mod glottolog;
pub mod huggingface;
pub mod licenses;
pub mod queries;

pub const DEFAULT_STORE: &str = "data/atlas.rl";
pub const DEFAULT_HF: &str = "data/raw/hf.jsonl";
