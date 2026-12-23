<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/logo-dark.svg">
    <img src="docs/assets/logo-light.svg" alt="Lingua Atlas" width="368">
  </picture>
</h1>

<p align="center">
  <b>Which of the world's languages does AI actually serve, under which licence, and what is
  the fastest route to serving the ones it doesn't?</b>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/assets/globe-still.webp">
    <img src="docs/assets/globe.webp" width="100%"
         alt="A slowly turning globe of 8,312 dots, one for each of the atlas's 8,623 languages that Glottolog gives coordinates for. Around East Africa, the 234 plotted languages of Uganda, Kenya and Tanzania are coloured by speech-recognition status: 18 covered by a commercially usable model, 9 whose models have an incomplete licence chain, and 207 with no targeted, commercially usable model.">
  </picture>
</p>

<p align="center">
  <sub>Every dot is a Glottolog language at its published coordinates (8,312 of the atlas's
  8,623 languages have them). Colours come from
  <code>atlas gaps --task asr</code> (threshold 100) for Uganda, Kenya and Tanzania; 10 of
  their 244 languages have no coordinates and aren't drawn. Rendered from the store by
  <a href="scripts/render_globe.py"><code>scripts/render_globe.py</code></a>.</sub>
</p>

**Snapshot:** v1.1.0, the data behind every figure here except the globe, which still shows
[v1.0.0](https://github.com/yigagilbert/lingua-atlas/releases/tag/v1.0.0) ([details](data/SOURCES.md#snapshot),
[what changed](docs/findings.md)).

Lingua Atlas connects the Glottolog family tree of 8,600+ languages to the models and datasets
published for them on Hugging Face, in one Relate graph file. It answers questions that need
relationships, not lookups:

1. **Gaps:** which languages of a country have no targeted, commercially usable model for a task?
2. **Nearest resourced relative:** for a language without one, which closely related language
   has models to transfer from, and how far apart are they in the family tree?
3. **Licence inheritance:** a model says Apache-2.0. Do the base models it was built on agree?
4. **Transfer-ready gaps:** which unserved languages are closest to being served?
5. **People, not just languages:** how many speakers (by LinguaMeta's figures) sit behind
   each coverage status?
6. **Data-ready gaps:** which unserved languages already have a commercially licensed,
   targeted dataset that a model could be trained on?

Licence inheritance feeds the other three: a model only counts as commercially usable when its
whole base-model chain is clear.

Written in Rust, embedding Relate as a library. Built for the Relate by Neo4j Hackathon
(started 29 November 2026). Results for Uganda, Kenya and Tanzania:
[`docs/findings.md`](docs/findings.md).
How this relates to earlier work on language coverage, licence supply chains and transfer:
[Related work](docs/findings.md#related-work).

## Why a graph

Every question above is a path. Relatedness is a walk up and down the classification tree.
Licence inheritance is a walk along `DERIVED_FROM` edges of any length. A table can store the
facts but can't answer these questions without rebuilding the paths in application code.

## How it uses Relate

Relate runs inside the `atlas` binary, embedded as a Rust library, with no server, no driver
and no network hop.

**Mode: single file, at `data/atlas.rl`.** The whole atlas is one committed, checksummed
file. The `atlas` CLI and the Relate MCP server both open that same file read-only, so a
judge, researcher or agent queries exactly what was built, with no server, no signup and no
internet connection. The file is rebuildable offline from the committed inputs
(`atlas build`), and `atlas digest` verifies that a rebuild holds the same graph (see
[Verify a rebuild](#rebuild-from-source)). The atlas is a reference dataset that people
download, query and pass around, like a spreadsheet.

A directory store would add nothing here, because the atlas is built in one batch and then
read. In-memory mode would throw the build away on exit. (Relate picks single-file mode from
the `.rl` extension.)

## What the graph models

```
(Language)-[:CHILD_OF]->(Subgroup)-[:CHILD_OF]->...->(Family)
(Language)-[:SPOKEN_IN {speakers}]->(Country)
(Model|Dataset)-[:COVERS]->(Language)
(Model|Dataset)-[:FOR_TASK]->(Task)
(Model|Dataset)-[:LICENSED_AS]->(License {commercial, derivatives, family})
(Model)-[:DERIVED_FROM {how}]->(Model)
(Model)-[:TRAINED_ON]->(Dataset)
```

Languages also carry `speakers_total` (LinguaMeta) and `description_level` (Glottolog's most
extensive description). Full schema, including computed properties (`language_count`,
`base_verdict`):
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
./target/release/atlas ready --country UG --task asr           # data-ready gaps: usable data, no usable model
./target/release/atlas evals lug --task asr                    # self-reported WER/CER of the models covering Luganda
./target/release/atlas leverage --country UG --task asr        # which single chain fix would add the most languages
./target/release/atlas lineage Sunbird/asr-mms-salt            # BLOCKED: non-commercial base model
./target/release/atlas lineage Sunbird/asr-whisper-large-v3-salt   # INCOMPLETE: a base declares no licence
./target/release/atlas summary                                 # status tables, speaker sums, data-ready counts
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

Training-data licences are kept separate, because whether a dataset's licence binds models
trained on it is legally unsettled. They never change coverage. Instead `lineage` shows which
models in the chain declare their data, and flags declared datasets to review: non-commercial,
no-derivatives, share-alike, custom, unknown or unavailable. No flag means nothing was found in
the declared data, not that the model is cleared
([details](docs/schema.md#training-data-licences)).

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

**Speakers.** `gaps` shows `speakers_in_country` (LinguaMeta's figure for that language in
that country, or blank), `speakers_total` and `description_level`. `summary` adds
`with_speaker_figure` and, per status, the sum of `speakers_in_country` over languages that
have a figure. A missing country figure is left out of sums; the language's total is never
used in its place.

**Data-ready.** `ready` lists languages with no targeted `CLEAR` model for the task but at
least one targeted dataset for it (at most `--max-langs` languages) whose licence allows
commercial use, sorted by speakers in the country, then by number of such datasets. It
shows the current `gaps` status, up to five dataset IDs (most downloaded first), the count
of other targeted datasets (non-commercial or unknown licence) and the description level.
`dataset_caveats` lists counted datasets with a curated caveat (see
[`data/SOURCES.md`](data/SOURCES.md)), and `verified_commercial_datasets` counts those
without one. `summary` adds `ready`, `ready_speakers` and `ready_verified` (data-ready
languages with at least one commercial dataset that has no caveat).

**Highest-leverage fix.** `leverage` groups the targeted `INCOMPLETE` and `BLOCKED` models
for a country's languages by the chain link that holds them back (`chain_issue_at`) and
counts the languages that would gain a `CLEAR` targeted model if that link alone were
fixed.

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
| `ready` | `--country` (required), `--task` (`asr`) |
| `evals <lang>` | `--task` (`asr`) |
| `leverage` | `--country` (required), `--task` (`asr`) |
| `lineage <model-id>` | none |
| `summary` | `--countries` (`UG,KE,TZ`), `--thresholds` (`10,50,100,200`), `--task` (`asr`) |
| `find <text>` | none; matches Glottolog primary names, ISO 639-3 codes and glottocodes |
| `query <cypher>` | none; the store is opened read-only |
| `stats` | none |
| `digest` | none; SHA-256 of the store's content (see below) |
| `build` | `--glottolog` (required), `--hf`, `--speakers`, `--evals` (needs `--hf`), `--caveats` (needs `--hf`), `--language-caveats` (needs `--hf`), `--dialects` |
| `extract-linguameta` | `--from` (required: `url-nlp/linguameta/data`), `--out` (`data/raw/linguameta.tsv`) |
| `fetch-hf` | `--countries` (required), `--out` (`data/raw/hf.jsonl`), `--limit` (5000 per tag), `--fresh`, `--resolve-lineage` |
| `fetch-evals` | `--task` (`asr`), `--out` (`data/raw/evals.jsonl`), `--fresh`; the global `--max-langs` picks the models |

Task names are normalised from Hugging Face pipeline tags: `asr`
(automatic-speech-recognition), `tts` (text-to-speech, text-to-audio), `mt` (translation),
`speech-to-speech` (audio-to-audio), `language-modelling` (fill-mask, text-generation),
`embeddings`, `text2text`; anything else keeps its Hugging Face name.
`./target/release/atlas query "MATCH (t:Task) RETURN t.name AS task"` lists them.

### Rebuild from source

```bash
git clone --depth 1 --branch v5.4 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf
./target/release/atlas build --glottolog ../glottolog-cldf/cldf --hf data/raw/hf.jsonl \
  --speakers data/raw/linguameta.tsv --evals data/raw/evals.jsonl \
  --caveats data/curation/dataset_caveats.tsv
```

Adding `--language-caveats data/curation/dataset_language_caveats.tsv` applies corrections made after
v1.1.0 (see [`data/SOURCES.md`](data/SOURCES.md)), so the digest will differ.

Without it, and with the v1.1.0 code (see below), that reproduces the content of `data/atlas.rl` offline from the pinned Glottolog release, the committed
Hugging Face and LinguaMeta snapshots and the curated dataset caveats. The build prints how many LinguaMeta entries matched
by glottocode, by ISO code, didn't match or conflicted, and how many country figures had no
Glottolog `SPOKEN_IN` edge. To regenerate `data/raw/linguameta.tsv` from LinguaMeta itself
(pinned commit in [`data/SOURCES.md`](data/SOURCES.md)):

```bash
./target/release/atlas extract-linguameta --from ../url-nlp/linguameta/data --out data/raw/linguameta.tsv
``` Every build starts from an empty store, writes
`data/atlas.building.rl`, and replaces `data/atlas.rl` only if it succeeds.

**Rebuilding v1.1.0 exactly** needs the code that made it (commit `a69e341`). Later code adds
review-flag properties and recognises more licence IDs, so it gives a different digest from the
same inputs.

**Verify a rebuild.** The rebuilt `.rl` file won't match `data/CHECKSUMS.sha256` byte for
byte: Relate's storage layout differs between builds of the same inputs. Compare content
instead. Run

```bash
./target/release/atlas digest
```

on the committed store and on your rebuild (`--store path/to/rebuilt.rl`) and compare the
`sha256` with the digest in [`data/SOURCES.md`](data/SOURCES.md). It hashes a sorted,
canonical export of every node and relationship with its properties, so equal digests mean
equal graphs. The input files (`hf.jsonl`, `linguameta.tsv`, `evals.jsonl`,
`dataset_caveats.tsv`) do match their
checksums byte for byte.

To refresh the Hugging Face snapshot (needs a network; only public, unauthenticated
requests are made, and `HF_ENDPOINT` points at a mirror):

```bash
./target/release/atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --fresh --resolve-lineage
./target/release/atlas build --glottolog ../glottolog-cldf/cldf --hf data/raw/hf.jsonl \
  --speakers data/raw/linguameta.tsv
./target/release/atlas fetch-evals --task asr --max-langs 100 --fresh
./target/release/atlas build --glottolog ../glottolog-cldf/cldf --hf data/raw/hf.jsonl \
  --speakers data/raw/linguameta.tsv --evals data/raw/evals.jsonl \
  --caveats data/curation/dataset_caveats.tsv
```

`fetch-evals` reads the model list from the store (non-stub models for the task whose card
lists at most `--max-langs` languages), so build once without `--evals` after a new
`fetch-hf`. It makes one public request per model
(`/api/models/{id}?expand=model-index`), keeps progress in `data/raw/evals.progress`,
resumes like `fetch-hf`, records models that are no longer public, and exits with status 2
if any request keeps failing.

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
only Python's standard library and the built `atlas` binary, and exits 0 when every check
passes (all do on the committed store). The exact-ISO check runs the same Cypher through MCP
and `atlas query`; that `find` is a substring lookup is recorded as a note. Relate's MCP
`read_cypher` refuses statements with `CALL` subqueries, so the atlas queries offered as
agent recipes avoid them. The script's JSON output includes the server's `tools/list`
response, with each tool's input schema.

### Tests

```bash
cargo test --release
```

The tests build stores from a real Glottolog subset, real LinguaMeta records for the
fixture languages, and **synthetic** Hugging Face records (`example-org/...` IDs) covering
licence inheritance, a ten-model derivation chain, no-derivatives bases, rebuilds replacing
old facts, transfer modes, sign-language exclusion, speaker matching (glottocode first, ISO
fallback, no new `SPOKEN_IN` edges), speaker sums that skip missing figures, data-ready
gaps, description levels and model-card evaluation results (scale, language attribution
by config or by a single shared dataset language, ambiguous multi-language results, training splits, malformed entries, dataset stubs, BLOCKED models not
counted), cards with several licences, training-data disclosure and review flags, curated
dataset caveats (applied to the right datasets, excluded from `ready_verified`, a stale row
failing the build; caveats on one language apply only to it and the named tasks), the
highest-leverage fix grouping, and a
content digest that is equal across rebuilds. See [`tests/fixtures/README.md`](tests/fixtures/README.md).

## Project layout

| Path | Purpose |
|---|---|
| `src/db.rs` | Opens the store, creates the schema, runs Cypher with JSON parameters |
| `src/build.rs` | Builds a fresh store and swaps it in |
| `src/glottolog.rs` | Loads the family tree, ISO codes, countries, endangerment and description level |
| `src/linguameta.rs` | Extracts LinguaMeta speaker figures to TSV and loads them |
| `src/huggingface.rs` | Fetches and normalises Hugging Face metadata, loads it |
| `src/digest.rs` | Content digest of the store, independent of the file layout |
| `src/evals.rs` | Fetches model-card evaluation results (`model-index`), normalises and loads them |
| `src/caveats.rs` | Reads the curated caveats and sets them on datasets, or on a dataset's link to one language |
| `src/codes.rs` | Maps HF language tags (ISO 639-1/639-3) to Glottolog |
| `src/licenses.rs` | Classifies licences: commercial use, derivatives, family |
| `src/training_data.rs` | Training-data disclosure and review flags |
| `src/queries.rs` | The query pack and the base-chain verdict pass |
| `src/main.rs` | The `atlas` command line |
| `scripts/mcp_smoke.py` | Checks the MCP server and the agent recipes against the CLI |
| `scripts/render_globe.py` | Renders the README globe from Glottolog coordinates and `atlas gaps` |
| `docs/assets/` | Logos (light and dark) and the globe animation |

## Limitations

- **Existence, not quality.** The atlas records that a model exists, not how well it works.
  The only quality signal is the WER/CER an author chose to put on the model card
  (`atlas evals`, `evaluated_clear`): self-reported, on datasets, splits and text
  normalisation the author picked, and with a scale (percent or fraction) that is often not
  stated. A result counts for a language only when its dataset config names the language,
  or, with no config, when the dataset lists the language and it is the only language the
  model and the dataset share; never on a training split. Language lists on cards are
  self-reported, and some don't match the model's name. Results from different rows aren't
  comparable, and a model with no result isn't a bad model.
- **Self-reported metadata.** Language, task and licence tags on Hugging Face are written by
  authors and are sometimes wrong or missing.
- **Licence screening is a triage aid, not legal advice.** Training-data licences are
  reported but don't affect coverage.
- **Genealogy, not similarity.** `transfer` lists licence-filtered genealogical candidates,
  a baseline rather than a donor recommendation: recent ASR studies find the closest
  relatives are not always the best donors, and phonology, orthography and contact matter
  too. Glottolog's tree depth varies by family, so distances compare within a family, not
  across families.
- **Unmapped codes.** Umbrella ISO codes (e.g. Luhya `luy`, Kalenjin `kln`, Oromo `orm`)
  don't resolve to a single Glottolog language, and dialect-level languoids aren't treated
  as languages. Both undercount coverage.
- **`find` searches primary names only.** Glottolog's name is "Acoli", so `find acholi`
  returns nothing; use `find acoli` or `find ach`.
- **Speaker figures are approximate and partial.** LinguaMeta rounds them by order of
  magnitude, draws on mixed sources (CLDR, Wikipedia, Google Research), and some figures
  appear to count ethnic population or second-language speakers; a few conflict with
  Glottolog's endangerment status (see `docs/findings.md`). Many languages have no figure
  for a given country, and Swahili's figures sit on the macrolanguage record, which matches
  no Glottolog language. Speaker sums are lower bounds over the languages that have one.
- **Data-ready rests on dataset metadata.** A dataset's licence, task and language tags are
  self-reported, some "datasets" are benchmark-result repositories, and re-uploads may not
  carry the original's terms: one CC0-labelled re-upload of Mozilla Common Voice data, whose
  source forbids re-hosting, is the only support for 10 of the 24 data-ready pairs in the
  findings. A dataset is credited with every task in every language on its card: `ready` lists
  `Sunbird/salt` as speech data for Tooro, for which it has only text (`docs/findings.md`, section 8). Share-alike licences still bind.
- **Coverage is limited to the countries fetched.** The committed snapshot covers Uganda,
  Kenya, Tanzania, Rwanda, South Sudan and the DR Congo.

## Data sources and licences

- [Glottolog](https://glottolog.org) v5.4 via
  [glottolog-cldf](https://github.com/glottolog/glottolog-cldf), CC-BY-4.0. Hammarström,
  Forkel, Haspelmath and Bank, *Glottolog*, Max Planck Institute for Evolutionary
  Anthropology.
- [Hugging Face Hub](https://huggingface.co) public metadata (repo IDs, tags, card metadata).
  No model weights or dataset contents are stored.
- [LinguaMeta](https://github.com/google-research/url-nlp/tree/main/linguameta) (Google
  Research), CC-BY-SA-4.0: speaker figures per language and country, extracted to
  `data/raw/linguameta.tsv`. Ritchie, van Esch, Okonkwo, Vashishth and Drummond,
  *LinguaMeta: Unified metadata for thousands of languages*, LREC-COLING 2024.

Code: Apache-2.0 (see [`LICENSE`](LICENSE)). Data: everything under `data/` is
CC-BY-SA-4.0, because it includes LinguaMeta (CC-BY-SA-4.0); the Glottolog content in it is
used under CC-BY-4.0 with the attribution above. Details in
[`data/SOURCES.md`](data/SOURCES.md).

## Capabilities statement

- **Relate capabilities:** embedded Rust API (`relate` crate), single-file store, read-only
  opens, uniqueness constraints and indexes, batched `UNWIND` writes with JSON parameters,
  unbounded variable-length traversal (`*0..`) with aggregation, `shortestPath`, `EXISTS`
  and `CALL` subqueries, list predicates (`any`). MCP stdio access was tested through
  Relate CLI v1.5.0 with a read-only store (`read_cypher`, `get_schema`); Claude Code config
  loading was checked, with client approval still pending.
- **Third-party crates:** `clap`, `csv`, `isolang`, `rust_iso3166`, `serde_json`, `sha2`,
  `ureq`, `anyhow`.
- **AI tools:** Claude (Anthropic) was used as a coding and research assistant: it proposed
  the project design, wrote most of the Rust code, tests and documentation, and helped analyse
  outputs. The author chose the direction, ran every build and fetch, checked results against
  domain knowledge and Sunbird's published language documentation, and reviewed the code. An
  independent AI coding agent audited the repository, and its findings were fixed.

## Roadmap

- Vector index over model and dataset descriptions, combined with graph filters in one query.
- Browser explorer using Relate's WebAssembly build: open `atlas.rl` in a tab, no install.
- Global build covering every language with an ISO code.
