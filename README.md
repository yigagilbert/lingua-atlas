# Lingua Atlas

**Which of the world's languages does AI actually serve, under which license, and what is the
fastest route to serving the ones it doesn't?**

Lingua Atlas connects the Glottolog family tree of 8,600+ languages to the models and datasets
published for them on Hugging Face, in one Relate graph file. It answers questions that need
relationships, not lookups:

1. **Gaps:** which languages of a country have no commercially usable model for a task?
2. **Nearest resourced relative:** for a language with nothing, which closely related language
   has models to transfer from, and how far apart are they in the family tree?
3. **License inheritance:** a model says Apache-2.0. Do its base models and training data agree?
4. **Transfer-ready gaps:** which unserved languages are closest to being served?

Written in Rust, embedding Relate as a library. Built for the Relate by Neo4j Hackathon
(started 29 November 2026).

## Why a graph, and why Relate

Every question above is a path. Relatedness is a walk up and down the classification tree.
License inheritance is a walk along `DERIVED_FROM` and `TRAINED_ON`. A table can store the
facts but can't answer these questions without rebuilding the paths in application code.

Relate runs inside the `atlas` binary, with no server, no driver and no network hop. The full
Glottolog graph (13,502 languoids, 24,000+ relationships) builds in about 3 seconds.

**Mode: single file (`data/atlas.rl`).** The atlas is a reference dataset that people
download, query and pass around, like a spreadsheet. One file means:

- researchers and funders can query it with no server, no signup and no internet connection;
- the same file opens from the `atlas` binary, from the Relate CLI, and over MCP
  (`--read-only`) for agents;
- judges and users can inspect exactly what was built.

A directory store would add nothing here, because the atlas is built in one batch and then
read. In-memory mode would throw the build away on exit.

## What the graph models

```
(Language)-[:CHILD_OF]->(Subgroup)-[:CHILD_OF]->...->(Family)
(Language)-[:SPOKEN_IN]->(Country)
(Model|Dataset)-[:COVERS]->(Language)
(Model|Dataset)-[:FOR_TASK]->(Task)
(Model|Dataset)-[:LICENSED_AS]->(License {commercial})
(Model)-[:DERIVED_FROM {how}]->(Model)
(Model)-[:TRAINED_ON]->(Dataset)
```

Full schema: [`docs/schema.md`](docs/schema.md). The Cypher behind every command is in
[`src/queries.rs`](src/queries.rs).

**Results** for Uganda, Kenya and Tanzania, with method and threshold sensitivity:
[`docs/findings.md`](docs/findings.md).

## Setup

Requires Rust 1.99+ (`rustup update stable`), which the `relate` crate requires.

```bash
git clone https://github.com/<you>/lingua-atlas && cd lingua-atlas
cargo build --release          # the first build compiles Relate: allow ~5-10 minutes
./target/release/atlas stats
```

The store is at **`data/atlas.rl`**. Every command reads it by default (`--store` to change).
Add `--json` to any query command for machine-readable output.

### Ask the questions

```bash
atlas find acholi                               # look up a language
atlas gaps --country UG --task asr              # coverage status per language
atlas nearest laj --task asr                    # closest relatives of Lango with ASR models
atlas transfer --country UG --task asr          # gaps ranked by nearest resourced relative
atlas lineage <org/model>                       # commercial-use verdict with the full chain
atlas models lug --task asr                     # what "coverage" consists of for one language
atlas query "MATCH (t:Task) RETURN t.name"      # any read-only Cypher
```

**Targeted vs broad coverage.** Many models list hundreds of languages on their card. Each
model is classed by how many languages it lists:

| Tier | Languages listed | Example |
|---|---|---|
| dedicated | 1–10 | a Whisper fine-tune for Luganda |
| regional | 11–`--max-langs` (default 100) | a 50-language African ASR model |
| broad | more | 1,600+ language models |

Dedicated and regional models are *targeted* and count as coverage. Broad models are
recorded but don't make a language covered. `gaps` also counts distinct publishers (the
Hugging Face namespace), so 17 experiment checkpoints from one researcher read as one source.

| Status | Meaning |
|---|---|
| `COVERED` | at least one targeted, commercially usable model |
| `NON_COMMERCIAL_ONLY` | targeted models exist, all non-commercial |
| `INCOMPLETE` | targeted models exist, licenses unknown |
| `MULTILINGUAL_ONLY` | only broad models list it |
| `DATA_ONLY` | datasets but no models |
| `NOTHING` | no models or datasets |

Unknown licenses are never treated as permitted.

### Use it from an agent (MCP)

Install the Relate CLI (`curl -sSfL https://relatedb.ai/install.sh | bash`), then add this
server to any MCP client:

```json
{
  "mcpServers": {
    "lingua-atlas": {
      "command": "relate",
      "args": ["serve", "--mcp", "stdio", "--database", "./data/atlas.rl", "--read-only"]
    }
  }
}
```

Give the agent [`docs/schema.md`](docs/schema.md) as context.

### Rebuild from source

```bash
git clone --depth 1 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf
atlas build --glottolog ../glottolog-cldf/cldf                        # ~3 s
atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --resolve-lineage        # public API, no key needed
atlas build --hf data/raw/hf.jsonl
```

`fetch-hf` writes normalised records to `data/raw/hf.jsonl` (committed), so the graph can be
rebuilt offline. It saves after every language and resumes where it stopped: if a run is
interrupted or some languages fail, run the same command again. `--fresh` starts over.
Setting `HF_TOKEN` raises Hugging Face rate limits but isn't required; `HF_ENDPOINT` points
it at a mirror.

### Tests

```bash
cargo test --release
```

The tests use a real Glottolog subset and a **synthetic** Hugging Face sample
(`example-org/...` IDs). See [`tests/fixtures/README.md`](tests/fixtures/README.md).

## Project layout

| Path | Purpose |
|---|---|
| `src/db.rs` | Opens the store, creates the schema, runs Cypher with JSON parameters |
| `src/glottolog.rs` | Loads the family tree, ISO codes, countries and endangerment |
| `src/huggingface.rs` | Fetches and normalises Hugging Face metadata, loads it |
| `src/codes.rs` | Maps HF language tags (ISO 639-1/639-3) to Glottolog |
| `src/licenses.rs` | Classifies licenses for commercial use |
| `src/queries.rs` | The query pack |
| `src/main.rs` | The `atlas` command line |

## Limitations

- Language, task and license tags on Hugging Face are self-reported and sometimes wrong.
- Tree distance measures genealogical relatedness. It's a good prior for transfer learning,
  not a guarantee: phonology, orthography and contact matter too.
- License screening is a triage aid, not legal advice.
- Coverage is limited to the countries fetched. The default build targets East Africa.

## Data sources and licenses

- [Glottolog](https://glottolog.org) via [glottolog-cldf](https://github.com/glottolog/glottolog-cldf),
  CC-BY-4.0. Hammarström, Forkel, Haspelmath and Bank, *Glottolog*, Max Planck Institute for
  Evolutionary Anthropology.
- [Hugging Face Hub](https://huggingface.co) public metadata (repo IDs, tags, card metadata).
  No model weights or dataset contents are stored.

Code: Apache-2.0.

## Capabilities statement

- **Relate capabilities:** embedded Rust API (`relate` crate), single-file store, read-only
  opens, uniqueness constraints and indexes, batched `UNWIND` writes with JSON parameters,
  variable-length and `shortestPath` traversal, `EXISTS` subqueries, `CALL` subqueries,
  MCP server (`relate serve`).
- **Third-party crates:** `clap`, `csv`, `isolang`, `rust_iso3166`, `serde_json`, `ureq`,
  `anyhow`.
- **AI tools:** <describe how AI assistants were used, as the rules require>.

## Roadmap

- Vector index over model and dataset descriptions, combined with graph filters in one query.
- Browser explorer using Relate's WebAssembly build: open `atlas.rl` in a tab, no install.
- Global build covering every language with an ISO code.
