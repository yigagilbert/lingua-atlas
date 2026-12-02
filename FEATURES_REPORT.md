# Features report: speakers, data-ready gaps, description level

Date: 2 December 2026. Branch: `feature/speaker-weighting-data-ready-gaps`.

## Starting point

The branch started at `d042150`. `scripts/mcp_smoke.py`, `docs/agent.md`, `.mcp.json`,
`MCP_REPORT.md`, `REVIEW.md` and the README's MCP section existed only as uncommitted work
in the main checkout. They are committed first, unchanged, so the later edits show as a
separate diff. Local `*.log` files (command output) are not committed.

## What was added

### Files

| File | Change |
|---|---|
| `src/linguameta.rs` | New. `extract` (LinguaMeta JSON → TSV), `read`, `load` (matching and writes), one unit test |
| `src/glottolog.rs` | Reads `med` from `values.csv` → `description_level` |
| `src/build.rs` | `build()` takes `speakers: Option<&str>`; `BuildReport.speakers` |
| `src/queries.rs` | GAPS gains three trailing columns; new `DATA_READY`, `STATUSES`, `summary()` (moved from `main.rs`) |
| `src/main.rs` | `extract-linguameta`, `ready`, `build --speakers`; summary calls `queries::summary` |
| `src/lib.rs` | `pub mod linguameta`, `DEFAULT_SPEAKERS` |
| `data/raw/linguameta.tsv` | New, 5,989 lines / 187 KB |
| `data/atlas.rl` | Rebuilt |
| `data/CHECKSUMS.sha256` | Adds `linguameta.tsv` |
| `tests/atlas.rs` | Six new tests; synthetic datasets; `build_store_with` |
| `tests/fixtures/linguameta/` | Seven real LinguaMeta JSON records (152 KB, CC-BY-SA-4.0) |
| `tests/fixtures/glottolog_mini/values.csv` | Eight real `med` rows from Glottolog v5.4 |
| `scripts/mcp_smoke.py` | Check 4a fixed; recipes `speakers` and `ready` added |
| `docs/agent.md` | Recipes 7 (speakers) and 8 (data-ready); recipes 1 and 2 synced to current queries |
| `README.md`, `docs/schema.md`, `data/SOURCES.md`, `docs/findings.md`, `tests/fixtures/README.md` | Documentation |

### Commands and flags

- `atlas extract-linguameta --from <url-nlp>/linguameta/data [--out data/raw/linguameta.tsv]`
- `atlas build ... --speakers data/raw/linguameta.tsv`
- `atlas ready --country UG --task asr`
- `gaps`: new columns `speakers_in_country`, `speakers_total`, `description_level` (after
  `status`; row order unchanged).
- `summary`: new columns `with_speaker_figure`, `covered_speakers`, `incomplete_speakers`,
  `non_commercial_only_speakers`, `multilingual_only_speakers`, `data_only_speakers`,
  `nothing_speakers`, `ready`, `ready_speakers`.

### Properties

- `Languoid.description_level`: Glottolog `med` code name without the `med-` prefix.
- `Language.speakers_total`, `Language.speakers_source = 'LinguaMeta'`.
- `SPOKEN_IN.speakers`: set only on existing edges.

## LinguaMeta

- Repo: https://github.com/google-research/url-nlp, sparse checkout of `linguameta/` at
  `../url-nlp` (sibling of the main checkout).
- Commit: `452a21ad3dae5668c06ceeac21ff073e1e40f9be` (1 August 2025). Licence CC-BY-SA-4.0.
- Extract: 7,513 JSON files, of which 2 are lookup tables (`locales.json`,
  `scripts.json`) and are skipped. 5,604 languages written (1,907 had no figure at all);
  5,984 country rows; 315 language-country pairs repeated across scripts (5 with differing
  figures, largest kept); 24 figures on non-country regions dropped. Running the extract
  twice gives byte-identical output.
- Matching at build: 5,604 entries; **5,389 by glottocode, 55 by ISO, 160 unmatched, 0
  conflicting, 0 superseded, 0 glottocode/ISO disagreements**. 5,435 languages got a total.
  Of 5,773 country figures, **5,610 landed on a Glottolog `SPOKEN_IN` edge, 163 had no
  edge** and were not loaded. The store has 11,321 `SPOKEN_IN` edges before and after.

Decisions you may want to revisit:

- **Matching targets `:Language` nodes only** (`level = 'language'`), not every Languoid.
  LinguaMeta macrolanguages whose glottocode is a Glottolog family node (e.g. Kalenjin
  `kale1246`) therefore count as unmatched rather than writing figures onto family nodes.
  The brief said "Languoids"; I read the intent as languages, since only languages are in
  the denominator.
- ISO fallback is used only when exactly one Glottolog language carries that ISO code.
- If two entries match one language by the same method, both are dropped and counted as
  conflicting. None occurred.
- `speakers_source` is set on every matched language. Every TSV row has at least one figure,
  so this means "has a LinguaMeta figure".
- The TSV keeps LinguaMeta's lowercase country codes; `load` uppercases them.

## Glottolog `med`

`codes.csv` in v5.4 defines five codes: `long_grammar`, `grammar`, `grammar_sketch`,
`phonology_or_text`, `wordlist_or_less`. **The brief's examples ("dictionary",
"wordlist") are not separate codes:** dictionaries fall under `phonology_or_text`. 8,546 of
8,623 languages have a value.

## MCP smoke check (D)

Check 4a now runs `MATCH (l:Language {iso:'laj'}) RETURN l.name AS name` through MCP and
through `atlas --json query`, and passes. The `find laj` output is kept as an informational
`note`/`find_rows` field. `python3 scripts/mcp_smoke.py` exits **0**: checks 4a–4d pass,
all 8 recipes pass, and the data is unchanged. Two things beyond the brief:

- **Relate's MCP `read_cypher` refuses any statement containing `CALL { }`** ("Only MATCH
  queries are allowed for read-query"), even read-only `CALL () {...}`. My first
  DATA_READY used a `CALL (l)` subquery, so I rewrote it without one. `atlas stats` still
  uses `CALL` and isn't offered as a recipe.
- **Recipe 2 (`models`) was already failing** before this work: commit `d042150` added
  `issue`/`issue_at` to the MODELS query but not to `docs/agent.md`. I synced the recipe,
  because the script can't exit 0 otherwise.

`MCP_REPORT.md` has been updated to the current results.

## Tests

`cargo build --release`, `cargo test --release` (4 unit + 16 integration, all pass),
`cargo clippy --release --all-targets` (no warnings) and `cargo fmt --check` all pass.

New tests:

- `description_level_from_glottolog_med`
- `linguameta_extract_is_sorted_and_skips_languages_without_figures` (real fixture; sorted,
  deterministic, script duplicates collapsed)
- `speakers_on_languages_and_existing_edges_only` (real fixture: glottocode matches,
  macrolanguage `sw` unmatched, Luo KE set and TZ null, identical `SPOKEN_IN` edge set with
  and without speakers)
- `summary_speaker_sums_skip_missing_figures` (Swahili `COVERED` with no figure adds 0;
  totals never substituted)
- `linguameta_matching_glottocode_first_then_iso` (synthetic TSV: glottocode wins over ISO,
  ISO fallback, unknown glottocode falls back to ISO, superseded, conflict, unmatched,
  figure with no edge creates no edge)
- `data_ready_gaps` (Nyankole included; Lango non-commercial only, Ganda CLEAR model and
  Acoli broad dataset excluded; Acoli becomes data-ready at a threshold that admits the
  broad dataset but not the 120-language model; ready status equals gaps status)

Existing tests changed only to pass `None` for the new `build` argument. Two synthetic
datasets were added to the shared fixture records; no existing assertion changed.

## Existing numbers: before and after

The "before" figures came from the main checkout's binary (same commit) on the committed
store; "after" from this branch on the rebuilt store. They are identical:

- `summary` (all four thresholds, existing ten columns): identical, and identical to the
  tables in `docs/findings.md` sections 1–2.
- `gaps` for UG, KE and TZ: same rows, order and values in every existing column.
- `transfer` and `transfer --commercial` for UG, KE and TZ: identical.
- The licence-inheritance query (findings section 3) and `stats` (8,623 languages, 16,809
  models, 7,720 datasets, 852 stubs, 713,727 relationships): identical.

| Country | Threshold | Languages | Listed | Covered | Incomplete | Non-comm. only | Multi only | Data only | Nothing |
|---|---|---|---|---|---|---|---|---|---|
| UG | 10 / 50 / 100 / 200 | 60 | 52 | 7 / 7 / 7 / 7 | 2 / 9 / 9 / 9 | 10 / 4 / 4 / 5 | 33 / 32 / 32 / 31 | 0 | 8 |
| KE | 10 / 50 / 100 / 200 | 82 | 63 | 10 / 11 / 11 / 11 | 1 / 2 / 2 / 2 | 2 | 50 / 48 / 48 / 48 | 1 | 18 |
| TZ | 10 / 50 / 100 / 200 | 142 | 84 | 8 / 9 / 9 / 9 | 0 | 1 / 1 / 1 / 2 | 75 / 74 / 74 / 73 | 17 | 41 |

New columns (after):

| Country | Threshold | With figure | Covered spk | Incomplete spk | Non-comm. spk | Multi spk | Data-only spk | Nothing spk | Ready | Ready spk |
|---|---|---|---|---|---|---|---|---|---|---|
| UG | 10 | 28 | 12,560,000 | 3,400,000 | 6,990,000 | 8,512,000 | 0 | 0 | 6 | 5,520,000 |
| UG | 50 | 28 | 12,560,000 | 8,590,000 | 3,100,000 | 7,212,000 | 0 | 0 | 14 | 11,690,000 |
| UG | 100 | 28 | 12,560,000 | 8,590,000 | 3,100,000 | 7,212,000 | 0 | 0 | 14 | 11,690,000 |
| UG | 200 | 28 | 12,560,000 | 8,590,000 | 3,100,000 | 7,212,000 | 0 | 0 | 15 | 11,690,000 |
| KE | 10 | 48 | 23,880,000 | 0 | 1,400,000 | 13,531,000 | 270,000 | 2,680,590 | 5 | 4,160,000 |
| KE | 50–200 | 48 | 24,320,000 | 0 | 1,400,000 | 13,091,000 | 270,000 | 2,680,590 | 6 | 4,160,000 |
| TZ | 10 | 95 | 0 | 0 | 5,100,000 | 24,796,000 | 3,120,500 | 2,963,700 | 3 | 5,100,000 |
| TZ | 50 / 100 | 95 | 0 | 0 | 5,100,000 | 24,796,000 | 3,120,500 | 2,963,700 | 4 | 5,250,000 |
| TZ | 200 | 95 | 0 | 0 | 5,100,000 | 24,796,000 | 3,120,500 | 2,963,700 | 8 | 5,250,000 |

## New findings (docs/findings.md sections 7–8)

- Speaker sums are lower bounds for specific groups, not coverage shares: figures are
  missing for 32 of 60 Ugandan, 34 of 82 Kenyan and 47 of 142 Tanzanian languages, and for
  Swahili everywhere. For example, Uganda's nine `INCOMPLETE` languages have at least
  8,590,000 speakers (seven with a Uganda figure). Per-status sums are in the table above
  and in findings section 7, which warns against dividing one row by another.
- Largest uncovered languages: Kenyi (UG, 3.1M, flagged), Chiga (2.3M), Lugbara and Teso
  (1.7M); Gusii (KE, 2.6M), Chuka (2.0M, flagged), Kipsigis (1.9M); Sukuma (TZ, 5.1M),
  Segeju (2.6M, flagged), Nyamwezi (1.9M).
- Data-ready at threshold 100: 24 pairs (14 UG, 6 KE, 4 TZ). 15 don't depend on
  `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task` (6 UG, 5 KE, 4 TZ);
  9 rest only on it (8 UG, 1 KE). That upload is labelled CC0-1.0, but its Mozilla Data
  Collective source adds "will not re-host or re-share" and no-speaker-identification
  conditions, so findings section 8 treats those 9 as unverified. Four of Uganda's nine
  `INCOMPLETE` languages (Lugbara, Teso, Masaaba, Tooro) are data-ready without it; all
  nine are with it.

## Store size

`data/atlas.rl`: 74,297,344 bytes (74.3 MB, up from 73.2 MB), under the 95 MB limit.
The build took 176 s.

## Problems and uncertainties

- **Implausible speaker figures.** These are kept in the store and flagged in findings:
  - Kenyi 3.1M: a wordlist-or-less description, single Wikipedia source.
  - Chuka 2.0M: single Wikipedia source.
  - Segeju 2.6M: Glottolog says *shifting*.
  - Ndonde Hamba 1.4M: *threatened*, wordlist or less.
  - Zaramo 290K: *nearly extinct*.
  - Some *threatened* and *shifting* languages carry figures of hundreds of thousands.

  I had no offline second source to confirm or correct them. LinguaMeta's own
  `linguameta.tsv` repeats the same numbers. I could not test "larger than the country's
  population" without a population source in the build; no single figure is anywhere near
  a national population.
- **Swahili has no speaker figure.** LinguaMeta's figures sit on the `swa` macrolanguage,
  which has no glottocode; `swh` has none. Matching `swa` to Glottolog's Swahili by hand
  would be a guess, and those figures (e.g. Uganda 32M) evidently include second-language
  speakers, so I left it unmatched.
- **Commercial dataset = `License.commercial = true`.** CC-BY-SA counts as commercial, as in
  the existing licence classes; no-derivatives datasets would also count (none appear in
  the UG/KE/TZ results). Dataset licences are not inherited or chain-checked.
- **`waxal-benchmarking/waxalnet-asr-results`** is tagged as an ASR dataset, but its card
  says it holds per-utterance transcripts and scores and "No audio is included here": it is
  evaluation results. Masaaba qualifies without it, through `Professor/masaaba-speech-data`.
- **The Peacockery CC0 upload** was traced to its source after this report was first
  written: the original is CC0-1.0 with contractual conditions (no re-hosting, no speaker
  identification) that the upload's label omits. Details and URLs are in
  `FINDINGS_EDIT_REPORT.md` and findings section 8. `atlas ready` still counts it, because
  the atlas reads declared licences; the findings report both counts.
- `.gitignore` now lists `/target/`.
- The rebuilt `data/atlas.rl` has mode 600 on disk (Relate creates the file that way). Git
  doesn't track this, but a copied file may be unreadable by other users.
- The README's pre-existing "AI tools" disclosure in the capabilities statement was left as
  the author wrote it; nothing new was added.
