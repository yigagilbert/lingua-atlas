//! `atlas`: build and query the Lingua Atlas graph.

use std::time::Instant;

use anyhow::Result;
use atlas::db::{Row, Store};
use atlas::{glottolog, huggingface, queries, DEFAULT_HF, DEFAULT_STORE};
use clap::{Parser, Subcommand};
use serde_json::{json, Value as Json};

#[derive(Parser)]
#[command(
    name = "atlas",
    version,
    about = "The world's languages and their AI resources as one Relate graph"
)]
struct Cli {
    /// Relate store (single .rl file)
    #[arg(long, global = true, default_value = DEFAULT_STORE)]
    store: String,
    /// Print JSON instead of a table
    #[arg(long, global = true)]
    json: bool,
    /// A model counts as coverage only if its card lists at most this many languages
    /// (dedicated <= 10, regional up to this value; anything broader is "broad")
    #[arg(long, global = true, default_value_t = 100)]
    max_langs: i64,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Load sources into the store
    Build {
        /// Path to glottolog-cldf/cldf
        #[arg(long)]
        glottolog: Option<String>,
        /// JSONL written by fetch-hf
        #[arg(long)]
        hf: Option<String>,
        /// Also load dialect-level languoids
        #[arg(long)]
        dialects: bool,
    },
    /// Fetch Hugging Face metadata for the languages of some countries
    FetchHf {
        /// ISO 3166 alpha-2 codes, e.g. UG,KE,TZ
        #[arg(long, value_delimiter = ',')]
        countries: Vec<String>,
        #[arg(long, default_value = DEFAULT_HF)]
        out: String,
        /// Max results per language tag (follows pagination up to this)
        #[arg(long, default_value_t = 5000)]
        limit: usize,
        /// Ignore earlier progress and fetch every language again
        #[arg(long)]
        fresh: bool,
        /// Also fetch base models that are referenced but missing
        #[arg(long)]
        resolve_lineage: bool,
    },
    /// Coverage status of a country's languages for a task
    Gaps {
        #[arg(long)]
        country: String,
        #[arg(long, default_value = "asr")]
        task: String,
    },
    /// Closest related languages that have models for a task
    Nearest {
        /// Glottocode or ISO 639-3 code
        lang: String,
        #[arg(long, default_value = "asr")]
        task: String,
        #[arg(short, default_value_t = 10)]
        k: i64,
    },
    /// Gap languages ranked by their nearest resourced relative
    Transfer {
        #[arg(long)]
        country: String,
        #[arg(long, default_value = "asr")]
        task: String,
        #[arg(long, default_value_t = 6)]
        max_distance: i64,
    },
    /// Base models, training data and licenses behind a model, with a commercial-use verdict
    Lineage { model: String },
    /// Models covering one language for a task, narrowest first, with how many languages each lists
    Models {
        /// Glottocode or ISO 639-3 code
        lang: String,
        #[arg(long, default_value = "asr")]
        task: String,
    },
    /// Run a read-only Cypher query against the store
    Query { cypher: String },
    /// Look up a language by name, ISO code or glottocode
    Find { q: String },
    /// Store summary
    Stats,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Build {
            glottolog: g,
            hf,
            dialects,
        } => {
            let started = Instant::now();
            let mut store = Store::open(&cli.store, false)?;
            store.init_schema()?;
            if let Some(dir) = g {
                println!(
                    "glottolog: {:?}",
                    glottolog::load(&mut store, dir, dialects)?
                );
            }
            if let Some(path) = hf {
                println!("huggingface: {:?}", huggingface::load(&mut store, path)?);
            }
            println!(
                "built {} in {:.1}s",
                cli.store,
                started.elapsed().as_secs_f64()
            );
        }
        Command::FetchHf {
            countries,
            out,
            limit,
            fresh,
            resolve_lineage,
        } => {
            let countries: Vec<String> =
                countries.iter().map(|c| c.trim().to_uppercase()).collect();
            let isos: Vec<String> = {
                let mut store = Store::open(&cli.store, true)?;
                store
                    .rows(
                        "MATCH (l:Language)-[:SPOKEN_IN]->(c:Country)
                         WHERE c.code IN $countries AND l.iso IS NOT NULL
                         RETURN DISTINCT l.iso AS iso ORDER BY iso",
                        json!({ "countries": countries }),
                    )?
                    .iter()
                    .filter_map(|r| r["iso"].as_str().map(String::from))
                    .collect()
            };
            let token = std::env::var("HF_TOKEN").ok();
            println!(
                "querying Hugging Face for {} languages in {}",
                isos.len(),
                countries.join(",")
            );
            let report = huggingface::fetch(&isos, &out, limit, token.as_deref(), fresh)?;
            println!(
                "wrote {} records to {out} ({} languages fetched, {} already done)",
                report.records, report.fetched, report.skipped_done
            );
            if !report.failed.is_empty() {
                println!(
                    "{} languages failed: {}. Run the same command again to retry them.",
                    report.failed.len(),
                    report.failed.join(",")
                );
            }
            if resolve_lineage {
                println!(
                    "resolved {} base models",
                    huggingface::resolve_lineage(&out, 3, token.as_deref())?
                );
            }
        }
        command => {
            let mut store = Store::open(&cli.store, true)?;
            let rows = match &command {
                Command::Gaps { country, task } => store.rows(
                    queries::GAPS,
                    json!({ "country": country.to_uppercase(), "task": task, "max_langs": cli.max_langs }),
                )?,
                Command::Nearest { lang, task, k } => store.rows(
                    queries::NEAREST,
                    json!({ "lang": lang, "task": task, "k": k, "max_langs": cli.max_langs }),
                )?,
                Command::Transfer { country, task, max_distance } => store.rows(
                    queries::TRANSFER_READY,
                    json!({
                        "country": country.to_uppercase(), "task": task,
                        "max_distance": max_distance, "max_langs": cli.max_langs,
                    }),
                )?,
                Command::Lineage { model } => {
                    let rows = store.rows(queries::LINEAGE, json!({ "id": model }))?;
                    let verdict = queries::lineage_verdict(&rows);
                    if cli.json {
                        emit(&serde_json::to_string_pretty(&json!({ "verdict": verdict, "chain": rows }))?);
                        return Ok(());
                    }
                    emit(&format!("commercial-use verdict: {verdict}\n"));
                    rows
                }
                Command::Find { q } => store.rows(queries::FIND, json!({ "q": q }))?,
                Command::Models { lang, task } => store.rows(
                    queries::MODELS,
                    json!({ "lang": lang, "task": task, "max_langs": cli.max_langs }),
                )?,
                Command::Query { cypher } => store.rows(cypher, Json::Null)?,
                _ => store.rows(queries::STATS, Json::Null)?,
            };
            if cli.json {
                emit(&serde_json::to_string_pretty(&rows)?);
            } else {
                emit(&table(&rows));
            }
        }
    }
    Ok(())
}

fn cell(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::String(s) => s.clone(),
        Json::Array(items) if items.iter().all(Json::is_string) => items
            .iter()
            .filter_map(Json::as_str)
            .collect::<Vec<_>>()
            .join(" > "),
        other => other.to_string(),
    }
}

/// Write to stdout; exit quietly if the reader closed the pipe (e.g. `| head`).
fn emit(text: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if let Err(e) = writeln!(out, "{text}").and_then(|_| out.flush()) {
        if e.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
        eprintln!("error writing output: {e}");
        std::process::exit(1);
    }
}

fn table(rows: &[Row]) -> String {
    let Some(first) = rows.first() else {
        return "(no rows)".to_string();
    };
    let cols: Vec<&String> = first.keys().collect();
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| cols.iter().map(|c| cell(&r[c.as_str()])).collect())
        .collect();
    let widths: Vec<usize> = cols
        .iter()
        .enumerate()
        .map(|(i, c)| {
            cells
                .iter()
                .map(|r| r[i].chars().count())
                .max()
                .unwrap_or(0)
                .max(c.len())
                .min(60)
        })
        .collect();
    let line = |vals: Vec<String>| {
        vals.iter()
            .zip(&widths)
            .map(|(v, w)| format!("{:<w$}", v.chars().take(*w).collect::<String>(), w = w))
            .collect::<Vec<_>>()
            .join("  ")
            .trim_end()
            .to_string()
    };
    let mut lines = vec![
        line(cols.iter().map(|c| c.to_string()).collect()),
        line(widths.iter().map(|w| "-".repeat(*w)).collect()),
    ];
    lines.extend(cells.into_iter().map(line));
    lines.join("\n")
}
