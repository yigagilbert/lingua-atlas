# Lingua Atlas

**Which of the world's languages does AI actually serve, under which licence, and what is the
fastest route to serving the ones it doesn't?**

Lingua Atlas connects the Glottolog family tree of 8,600+ languages to the models and datasets
published for them on Hugging Face, in one Relate graph file. It answers questions that need
relationships, not lookups:

1. **Gaps:** which languages of a country have no targeted, commercially usable model for a task?
2. **Nearest resourced relative:** for a language without one, which closely related language
   has models to transfer from, and how far apart are they in the family tree?
3. **Licence inheritance:** a model says Apache-2.0. Do the base models it was built on agree?
4. **Transfer-ready gaps:** which unserved languages are closest to being served?

Licence inheritance feeds the other three: a model only counts as commercially usable when its
whole base-model chain is clear.

Written in Rust, embedding Relate as a library. Built for the Relate by Neo4j Hackathon
(started 29 November 2026). Results for Uganda, Kenya and Tanzania:
[`docs/findings.md`](docs/findings.md).

## Why a graph, and why Relate

Every question above is a path. Relatedness is a walk up and down the classification tree.
Licence inheritance is a walk along `DERIVED_FROM` edges of any length. A table can store the
facts but can't answer these questions without rebuilding the paths in application code.

Relate runs inside the `atlas` binary, with no server, no driver and no network hop.

**Mode: single file (`data/atlas.rl`).** The atlas is a reference dataset that people
download, query and pass around, like a spreadsheet. One file means:

- researchers and funders can query it with no server, no signup and no internet connection;
- the same file opens from the `atlas` binary and from the Relate CLI;
- judges and users can inspect exactly what was built.

A directory store would add nothing here, because the atlas is built in one batch and then
read. In-memory mode would throw the build away on exit. (Relate picks single-file mode from
the `.rl` extension.)

## What the graph models

```
(Language)-[:CHILD_OF]->(Subgroup)-[:CHILD_OF]->...->(Family)
(Language)-[:SPOKEN_IN]->(Country)
(Model|Dataset)-[:COVERS]->(Language)
(Model|Dataset)-[:FOR_TASK]->(Task)
(Model|Dataset)-[:LICENSED_AS]->(License {commercial, derivatives, family})
(Model)-[:DERIVED_FROM {how}]->(Model)
(Model)-[:TRAINED_ON]->(Dataset)
```

Full schema, including computed properties (`language_count`, `base_verdict`):
[`docs/schema.md`](docs/schema.md). The Cypher behind every command is in
[`src/queries.rs`](src/queries.rs). Data sources and versions: [`data/SOURCES.md`](data/SOURCES.md).

## Quickstart

Requires Rust 1.99+ (`rustup update stable`), which the `relate` crate requires.

```bash
git clone https://github.com/yigagilbert/lingua-atlas && cd lingua-atlas
cargo build --release          # the first build compiles Relate: allow ~5-10 minutes
./target/release/atlas stats
```

The store is at **`data/atlas.rl`** and is committed, so no data download is needed. Every
command reads it by default (`--store` to change). Add `--json` to any query command for
machine-readable output; tables cut cells over 100 characters and say so.

To type `atlas` instead of `./target/release/atlas`, run `cargo install --path .`.

### Ask the questions

```bash
./target/release/atlas find acoli                              # look up a language (Glottolog names)
./target/release/atlas gaps --country UG --task asr            # coverage status per language
./target/release/atlas models lug --task asr                   # what "coverage" consists of for one language
./target/release/atlas nearest laj --task asr                  # closest relatives of Lango with models
./target/release/atlas transfer --country UG --task asr        # gaps ranked by nearest resourced relative
./target/release/atlas transfer --country UG --task asr --commercial
./target/release/atlas lineage Sunbird/asr-mms-salt            # BLOCKED: non-commercial base model
./target/release/atlas lineage Sunbird/asr-whisper-large-v3-salt   # INCOMPLETE: a base declares no licence
./target/release/atlas summary                                 # the status tables in docs/findings.md
./target/release/atlas query "MATCH (t:Task) RETURN t.name AS task"   # any read-only Cypher
```

### How coverage is decided

**Targeted vs broad.** Many models list hundreds of languages on their card. Each model is
classed by how many languages it lists:

| Tier | Languages listed | Example |
|---|---|---|
| dedicated | 1–10 | a Whisper fine-tune for Luganda |
| regional | 11–`--max-langs` (default 100) | a 50-language African ASR model |
| broad | more | 1,600+ language models |

Dedicated and regional models are *targeted* and count as coverage. Broad models are
recorded but don't make a language covered. `gaps` also counts distinct publishers (the
Hugging Face namespace), so 17 experiment checkpoints from one researcher read as one source.

**Commercial use follows the base-model chain.** At build time every model gets a
`base_verdict` from its full `DERIVED_FROM` chain, with no depth limit:

| Verdict | Meaning |
|---|---|
| `CLEAR` | the model and every base model have licences that allow commercial use |
| `BLOCKED` | the model or any base model is non-commercial, or a base model forbids derivatives |
| `INCOMPLETE` | a licence in the chain is unknown, or a base model couldn't be fetched |

Training-data licences are shown by `lineage` as a separate, advisory verdict: whether a
dataset's licence binds models trained on it is legally unsettled, so it doesn't change
coverage.

| Status (`gaps`) | Meaning |
|---|---|
| `COVERED` | at least one targeted model with a `CLEAR` base-model chain |
| `INCOMPLETE` | targeted models exist; none `CLEAR`, at least one `INCOMPLETE` |
| `NON_COMMERCIAL_ONLY` | targeted models exist, all `BLOCKED` |
| `MULTILINGUAL_ONLY` | only broad models list it |
| `DATA_ONLY` | datasets but no models |
| `NOTHING` | no models or datasets |

**Who is counted.** All Glottolog languages assigned to the country, including extinct and
cross-border ones. For speech tasks (`asr`, `tts`, `speech-to-speech`) sign languages are left
out.

**Transfer.** `transfer` lists languages without a targeted model and ranks each by its
nearest relative that has one (tree distance through the nearest common ancestor). With
`--commercial`, a language counts as a gap unless it has a `CLEAR` targeted model, and only
`CLEAR` models count as sources. Languages with no resourced relative within
`--max-distance` are left out, and the command says how many.

### Command reference

| Command | Options (default) |
|---|---|
| global | `--store` (`data/atlas.rl`), `--json`, `--max-langs` (100) |
| `gaps` | `--country` (required), `--task` (`asr`) |
| `models <lang>` | `--task` (`asr`) |
| `nearest <lang>` | `--task` (`asr`), `-k` (10), `--commercial` |
| `transfer` | `--country` (required), `--task` (`asr`), `--max-distance` (6), `--commercial` |
| `lineage <model-id>` | none |
| `summary` | `--countries` (`UG,KE,TZ`), `--thresholds` (`10,50,100,200`), `--task` (`asr`) |
| `find <text>` | none; matches Glottolog primary names, ISO 639-3 codes and glottocodes |
| `query <cypher>` | none; the store is opened read-only |
| `stats` | none |
| `build` | `--glottolog` (required), `--hf`, `--dialects` |
| `fetch-hf` | `--countries` (required), `--out` (`data/raw/hf.jsonl`), `--limit` (5000 per tag), `--fresh`, `--resolve-lineage` |

Task names are normalised from Hugging Face pipeline tags: `asr`
(automatic-speech-recognition), `tts` (text-to-speech, text-to-audio), `mt` (translation),
`speech-to-speech` (audio-to-audio), `language-modelling` (fill-mask, text-generation),
`embeddings`, `text2text`; anything else keeps its Hugging Face name.
`./target/release/atlas query "MATCH (t:Task) RETURN t.name AS task"` lists them.

### Rebuild from source

```bash
git clone --depth 1 --branch v5.4 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf
./target/release/atlas build --glottolog ../glottolog-cldf/cldf --hf data/raw/hf.jsonl
```

That reproduces `data/atlas.rl` offline from the pinned Glottolog release and the committed
Hugging Face snapshot. Every build starts from an empty store, writes
`data/atlas.building.rl`, and replaces `data/atlas.rl` only if it succeeds.

To refresh the Hugging Face snapshot (needs a network; `HF_TOKEN` raises rate limits but
isn't required, `HF_ENDPOINT` points at a mirror):

```bash
./target/release/atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --fresh --resolve-lineage
./target/release/atlas build --glottolog ../glottolog-cldf/cldf --hf data/raw/hf.jsonl
```

`fetch-hf` saves after every language. Without `--fresh` it *resumes*: languages finished in
an earlier run are skipped. With `--fresh` it refetches every language and replaces stored
metadata. `--resolve-lineage` then fetches base models and training datasets that are
referenced but missing; ones that are deleted, renamed or private stay as stubs and count
as `INCOMPLETE`. If any language fails, the command lists it and exits with status 2; run it
again to retry.

### Use it from an agent (MCP)

Install the [official Relate CLI](https://relatedb.ai) (verified here with **v1.5.0**):

```bash
curl -sSfL https://relatedb.ai/install.sh | bash
export PATH="$HOME/.local/bin:$PATH"
relate --version
relate serve --mcp stdio --database ./data/atlas.rl --read-only
```

Run from the repo root. The MCP client normally starts that foreground stdio command for
itself; no separate server process is needed. The store stays read-only. The installer
places the binary at `~/.local/bin/relate`; the PATH export affects this shell only.

**Claude Code:** the checked-in [`.mcp.json`](.mcp.json) uses that install location and the
relative store path. Run `claude mcp list` from this directory, then start `claude` and approve
this project's server when prompted. The config was loaded here; Claude reported **Pending
approval**, so a Claude session's query round trip has not been verified.

**Other MCP clients:** add the following, with the repo root as the server's working
directory. Use the absolute binary/store paths if the client does not inherit that PATH or
working directory.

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

Verified tools: `read_cypher` (`statement`, optional `parameters` and `timeout_seconds`)
and `get_schema` (optional `sample_size`). No write tool is exposed; a `CREATE` call is
rejected. Give the agent [`docs/agent.md`](docs/agent.md) and [`docs/schema.md`](docs/schema.md).
Run `python3 scripts/mcp_smoke.py` for protocol, CLI comparisons and recipe checks; it needs
only Python's standard library and the built `atlas` binary. The current exact `find laj`
comparison fails because `find` also returns two name-substring matches; the other three
requested checks pass. Full results and tool input schemas: [`MCP_REPORT.md`](MCP_REPORT.md).

### Tests

```bash
cargo test --release
```

The tests build stores from a real Glottolog subset and **synthetic** Hugging Face records
(`example-org/...` IDs) covering licence inheritance, a ten-model derivation chain,
no-derivatives bases, rebuilds replacing old facts, transfer modes and sign-language
exclusion. See [`tests/fixtures/README.md`](tests/fixtures/README.md).

## Project layout

| Path | Purpose |
|---|---|
| `src/db.rs` | Opens the store, creates the schema, runs Cypher with JSON parameters |
| `src/build.rs` | Builds a fresh store and swaps it in |
| `src/glottolog.rs` | Loads the family tree, ISO codes, countries and endangerment |
| `src/huggingface.rs` | Fetches and normalises Hugging Face metadata, loads it |
| `src/codes.rs` | Maps HF language tags (ISO 639-1/639-3) to Glottolog |
| `src/licenses.rs` | Classifies licences: commercial use, derivatives, family |
| `src/queries.rs` | The query pack and the base-chain verdict pass |
| `src/main.rs` | The `atlas` command line |

## Limitations

- **Existence, not quality.** The atlas records that a model exists, not how well it works.
- **Self-reported metadata.** Language, task and licence tags on Hugging Face are written by
  authors and are sometimes wrong or missing.
- **Licence screening is a triage aid, not legal advice.** Training-data licences are
  reported but don't affect coverage.
- **Genealogy, not similarity.** Tree distance is a good prior for transfer learning, not a
  guarantee: phonology, orthography and contact matter too. Glottolog's tree depth varies
  by family, so distances compare within a family, not across families.
- **Unmapped codes.** Umbrella ISO codes (e.g. Luhya `luy`, Kalenjin `kln`, Oromo `orm`)
  don't resolve to a single Glottolog language, and dialect-level languoids aren't treated
  as languages. Both undercount coverage.
- **`find` searches primary names only.** Glottolog's name is "Acoli", so `find acholi`
  returns nothing; use `find acoli` or `find ach`.
- **Coverage is limited to the countries fetched.** The committed snapshot covers Uganda,
  Kenya, Tanzania, Rwanda, South Sudan and the DR Congo.

## Data sources and licences

- [Glottolog](https://glottolog.org) v5.4 via
  [glottolog-cldf](https://github.com/glottolog/glottolog-cldf), CC-BY-4.0. Hammarström,
  Forkel, Haspelmath and Bank, *Glottolog*, Max Planck Institute for Evolutionary
  Anthropology.
- [Hugging Face Hub](https://huggingface.co) public metadata (repo IDs, tags, card metadata).
  No model weights or dataset contents are stored.

Code: Apache-2.0 (see `LICENSE`).

## Capabilities statement

- **Relate capabilities:** embedded Rust API (`relate` crate), single-file store, read-only
  opens, uniqueness constraints and indexes, batched `UNWIND` writes with JSON parameters,
  unbounded variable-length traversal (`*0..`) with aggregation, `shortestPath`, `EXISTS`
  and `CALL` subqueries, list predicates (`any`). MCP stdio access was tested through
  Relate CLI v1.5.0 with a read-only store (`read_cypher`, `get_schema`); Claude Code config
  loading was checked, with client approval still pending.
- **Third-party crates:** `clap`, `csv`, `isolang`, `rust_iso3166`, `serde_json`, `ureq`,
  `anyhow`.
- **AI tools:** Claude (Anthropic) was used as a coding and research assistant: it proposed
  the project design, wrote most of the Rust code, tests and documentation, and helped analyse
  outputs. The author chose the direction, ran every build and fetch, checked results against
  domain knowledge and Sunbird's published language documentation, and reviewed the code. An
  independent AI coding agent audited the repository, and its findings were fixed.

## Roadmap

- Vector index over model and dataset descriptions, combined with graph filters in one query.
- Browser explorer using Relate's WebAssembly build: open `atlas.rl` in a tab, no install.
- Global build covering every language with an ISO code.
