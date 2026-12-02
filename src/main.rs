//! `atlas`: build and query the Lingua Atlas graph.

use std::time::Instant;

use anyhow::{bail, Result};
use atlas::db::{Row, Store};
use atlas::{build, huggingface, queries, DEFAULT_HF, DEFAULT_STORE};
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
    /// Build the store from scratch: Glottolog, then (optionally) Hugging Face metadata.
    /// Writes to a temporary file and replaces the store only if the build succeeds.
    Build {
        /// Path to glottolog-cldf/cldf (required: every build starts from scratch)
        #[arg(long)]
        glottolog: String,
        /// JSONL written by fetch-hf
        #[arg(long)]
        hf: Option<String>,
        /// Also load dialect-level languoids (as Languoid nodes, not Language)
        #[arg(long)]
        dialects: bool,
    },
    /// Fetch Hugging Face metadata for the languages of some countries.
    /// Resumes an interrupted run by default; --fresh refetches everything.
    FetchHf {
        /// ISO 3166 alpha-2 codes, e.g. UG,KE,TZ
        #[arg(long, value_delimiter = ',')]
        countries: Vec<String>,
        #[arg(long, default_value = DEFAULT_HF)]
        out: String,
        /// Max results per language tag (follows pagination up to this)
        #[arg(long, default_value_t = 5000)]
        limit: usize,
        /// Ignore earlier progress and refetch every language (replaces stored metadata)
        #[arg(long)]
        fresh: bool,
        /// Also fetch base models and training datasets that are referenced but missing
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
    /// Closest related languages that have targeted models for a task
    Nearest {
        /// Glottocode or ISO 639-3 code
        lang: String,
        #[arg(long, default_value = "asr")]
        task: String,
        /// Number of relatives to return
        #[arg(short, default_value_t = 10)]
        k: i64,
        /// Only count models whose base-model chain is commercially CLEAR
        #[arg(long)]
        commercial: bool,
    },
    /// Languages without a targeted model, ranked by their nearest relative that has one
    Transfer {
        #[arg(long)]
        country: String,
        #[arg(long, default_value = "asr")]
        task: String,
        /// Drop languages whose nearest resourced relative is further than this
        #[arg(long, default_value_t = 6)]
        max_distance: i64,
        /// Treat languages without a commercially CLEAR model as gaps, and only use
        /// commercially CLEAR models as sources
        #[arg(long)]
        commercial: bool,
    },
    /// A model's base-model chain and training data, with licences and verdicts
    Lineage { model: String },
    /// Models covering one language for a task, narrowest first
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
    /// Status counts per country and threshold (the tables in docs/findings.md)
    Summary {
        #[arg(long, value_delimiter = ',', default_value = "UG,KE,TZ")]
        countries: Vec<String>,
        #[arg(long, value_delimiter = ',', default_value = "10,50,100,200")]
        thresholds: Vec<i64>,
        #[arg(long, default_value = "asr")]
        task: String,
    },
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
            let report = build::build(&cli.store, &g, hf.as_deref(), dialects)?;
            println!("glottolog: {:?}", report.glottolog);
            if let Some(hf) = &report.huggingface {
                println!("huggingface: {hf:?}");
                println!(
                    "base-model chain verdicts: {}",
                    Json::Array(report.verdicts.iter().cloned().map(Json::Object).collect())
                );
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
            if countries.is_empty() {
                bail!("--countries is required, e.g. --countries UG,KE,TZ");
            }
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
            if resolve_lineage {
                let r = huggingface::resolve_lineage(&out, 10, token.as_deref())?;
                println!(
                    "resolved {} base models and {} training datasets; {} unavailable (kept as stubs)",
                    r.models, r.datasets, r.unavailable
                );
            }
            if !report.failed.is_empty() {
                eprintln!(
                    "{} languages failed: {}. Run the same command again to retry them.",
                    report.failed.len(),
                    report.failed.join(",")
                );
                std::process::exit(2);
            }
        }
        command => query(&cli.store, cli.json, cli.max_langs, &command)?,
    }
    Ok(())
}

fn query(store_path: &str, as_json: bool, max_langs: i64, command: &Command) -> Result<()> {
    let mut store = Store::open(store_path, true)?;
    let speech = |task: &str| queries::is_speech_task(task);
    let rows = match command {
        Command::Gaps { country, task } => store.rows(
            queries::GAPS,
            json!({ "country": country.to_uppercase(), "task": task,
                    "max_langs": max_langs, "speech": speech(task) }),
        )?,
        Command::Nearest {
            lang,
            task,
            k,
            commercial,
        } => store.rows(
            queries::NEAREST,
            json!({ "lang": lang, "task": task, "k": k,
                    "max_langs": max_langs, "commercial": commercial }),
        )?,
        Command::Transfer {
            country,
            task,
            max_distance,
            commercial,
        } => {
            let params = json!({
                "country": country.to_uppercase(), "task": task, "max_distance": max_distance,
                "max_langs": max_langs, "commercial": commercial, "speech": speech(task),
            });
            let rows = store.rows(queries::TRANSFER_READY, params.clone())?;
            let gaps = store.rows(queries::TRANSFER_GAP_COUNT, params)?;
            let total = gaps.first().and_then(|r| r["gaps"].as_i64()).unwrap_or(0);
            let missing = total - rows.len() as i64;
            if missing > 0 {
                eprintln!(
                    "{missing} of {total} gap languages have no resourced relative within distance {max_distance} (not listed)"
                );
            }
            rows
        }
        Command::Lineage { model } => {
            let base = store.rows(queries::LINEAGE_BASE, json!({ "id": model }))?;
            let data = store.rows(queries::LINEAGE_DATA, json!({ "id": model }))?;
            let base_verdict = queries::lineage_verdict(&base);
            let data_verdict = queries::data_verdict(&data);
            if as_json {
                emit(&serde_json::to_string_pretty(&json!({
                    "base_chain_verdict": base_verdict,
                    "training_data_verdict": data_verdict,
                    "base_chain": base,
                    "training_data": data,
                }))?);
                return Ok(());
            }
            emit(&format!(
                "base-model chain: {base_verdict}   (decides commercial coverage)\n\
                 training data:    {data_verdict}   (advisory)\n"
            ));
            base.into_iter().chain(data).collect()
        }
        Command::Find { q } => store.rows(queries::FIND, json!({ "q": q }))?,
        Command::Models { lang, task } => store.rows(
            queries::MODELS,
            json!({ "lang": lang, "task": task, "max_langs": max_langs }),
        )?,
        Command::Query { cypher } => store.rows(cypher, Json::Null)?,
        Command::Summary {
            countries,
            thresholds,
            task,
        } => {
            let mut out = Vec::new();
            for country in countries {
                for &threshold in thresholds {
                    let rows = store.rows(
                        queries::GAPS,
                        json!({ "country": country.trim().to_uppercase(), "task": task,
                                "max_langs": threshold, "speech": speech(task) }),
                    )?;
                    let count =
                        |status: &str| rows.iter().filter(|r| r["status"] == status).count();
                    let listed = rows
                        .iter()
                        .filter(|r| r["all_models"].as_i64().unwrap_or(0) > 0)
                        .count();
                    let mut row = Row::new();
                    row.insert("country".into(), json!(country.trim().to_uppercase()));
                    row.insert("max_langs".into(), json!(threshold));
                    row.insert("languages".into(), json!(rows.len()));
                    row.insert("listed".into(), json!(listed));
                    for status in [
                        "COVERED",
                        "INCOMPLETE",
                        "NON_COMMERCIAL_ONLY",
                        "MULTILINGUAL_ONLY",
                        "DATA_ONLY",
                        "NOTHING",
                    ] {
                        row.insert(status.to_lowercase(), json!(count(status)));
                    }
                    out.push(row);
                }
            }
            out
        }
        _ => store.rows(queries::STATS, Json::Null)?,
    };
    if as_json {
        emit(&serde_json::to_string_pretty(&rows)?);
    } else {
        emit(&table(&rows));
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

const MAX_CELL: usize = 100;

/// Render rows as an aligned table. Cells longer than MAX_CELL characters end in "…" and a
/// note points to --json for the full values.
fn table(rows: &[Row]) -> String {
    let Some(first) = rows.first() else {
        return "(no rows)".to_string();
    };
    let cols: Vec<&String> = first.keys().collect();
    let mut truncated = false;
    let cells: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            cols.iter()
                .map(|c| {
                    let text = cell(&r[c.as_str()]);
                    if text.chars().count() > MAX_CELL {
                        truncated = true;
                        format!("{}…", text.chars().take(MAX_CELL - 1).collect::<String>())
                    } else {
                        text
                    }
                })
                .collect()
        })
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
        })
        .collect();
    let line = |vals: Vec<String>| {
        vals.iter()
            .zip(&widths)
            .map(|(v, w)| format!("{v:<w$}"))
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
    if truncated {
        lines.push(format!(
            "(cells longer than {MAX_CELL} characters are cut; use --json for full values)"
        ));
    }
    lines.join("\n")
}
