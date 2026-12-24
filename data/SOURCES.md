# Data sources

`data/atlas.rl` is built from five inputs. All are fixed, so the build is reproducible
offline.

**Licence of `data/`.** Everything under `data/`, including `data/atlas.rl`, is released
under CC-BY-SA-4.0, because it includes LinguaMeta speaker figures (CC-BY-SA-4.0). The
Glottolog content is used under CC-BY-4.0: Hammarström, Forkel, Haspelmath and Bank,
*Glottolog* 5.4, Max Planck Institute for Evolutionary Anthropology (glottolog.org). The
code is Apache-2.0 (see [`LICENSE`](../LICENSE)).

## Snapshot

| Field | Value |
|---|---|
| Snapshot | v1.2.0. Earlier ones: v1.1.0 is in commit `a69e341` (digest `809f9ec17903…`); [v1.0.0](https://github.com/yigagilbert/lingua-atlas/releases/tag/v1.0.0) has digest `a94ae3d8f55b…` |
| Glottolog | v5.4, commit `84977fc` (10 November 2026) |
| Hugging Face metadata | language searches 24 December 2026; base models and training datasets 23–24 December 2026 |
| Model-card evaluation results | fetched 23–24 December 2026 |
| LinguaMeta | commit `452a21a` (1 August 2025), extracted 2 December 2026 |
| Dataset caveats | checked 3 December 2026; per-language caveats checked 23 December 2026 |
| `atlas digest` | `bdb0f3b1e743c8926e6053b337f3fb90cc32d2a0996fa0ac5a6f9081ed001777` |
| SHA-256 of `data/atlas.rl` | `59c560f5445ef36a0fb8bb5298d96c7c230b9832fb865a2ef7f9d973e28f16cd` |

All published findings ([`docs/findings.md`](../docs/findings.md)) refer to this snapshot.
A later rebuild from a fresh Hugging Face fetch may differ, because the Hub changes; a
rebuild from the committed inputs with the code in the same commit reproduces the digest above. To
reproduce v1.1.0, check out commit `a69e341` and follow its own `data/SOURCES.md`.

## Glottolog

| Field | Value |
|---|---|
| Source | https://github.com/glottolog/glottolog-cldf |
| Release | v5.4 |
| Commit | `84977fcab99ddca540550ba99984a32e908a7fcf` (10 November 2026) |
| Licence | CC-BY-4.0 |
| Files used | `cldf/languages.csv`, `cldf/values.csv` (`classification`, `aes`, `med`) |

```bash
git clone --depth 1 --branch v5.4 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf
```

`med` (most extensive description) is stored as `description_level` using Glottolog's code
names from `cldf/codes.csv`: `long_grammar` (grammar over 300 pages), `grammar`,
`grammar_sketch`, `phonology_or_text` (phonology, texts, a New Testament, a specific-feature
study or a dictionary) and `wordlist_or_less`. There is no separate dictionary level.

## LinguaMeta speaker figures

| Field | Value |
|---|---|
| Source | https://github.com/google-research/url-nlp, folder `linguameta/`. Ritchie, van Esch, Okonkwo, Vashishth and Drummond, *LinguaMeta: Unified metadata for thousands of languages*, LREC-COLING 2024 |
| Commit | `452a21ad3dae5668c06ceeac21ff073e1e40f9be` (1 August 2025) |
| Licence | CC-BY-SA-4.0 (LinguaMeta); individual figures cite CLDR, Wikipedia or Google Research |
| File | `data/raw/linguameta.tsv` (committed), extracted from `linguameta/data/*.json` |
| Fields | BCP-47 code, glottocode, ISO 639-3, `total_population`, and per country (ISO 3166 alpha-2) `number_of_speakers` |

```bash
git clone --filter=blob:none --no-checkout https://github.com/google-research/url-nlp ../url-nlp
cd ../url-nlp && git sparse-checkout set linguameta \
  && git checkout 452a21ad3dae5668c06ceeac21ff073e1e40f9be && cd -
./target/release/atlas extract-linguameta --from ../url-nlp/linguameta/data --out data/raw/linguameta.tsv
```

The extract is sorted and deterministic. It writes one row per (language, country) figure;
a language with a total but no country figure gets one row with an empty country. When a
language-country pair appears once per script, the largest figure is kept (315 repeated
pairs at this commit, 5 with differing figures). Figures on regions that aren't countries
(`001`, `xxxx` and similar, 24 at this commit) are dropped. `locales.json` and
`scripts.json` are lookup tables and are skipped.

**Caveats.** LinguaMeta rounds every figure by order of magnitude (to the nearest 10 for
100–1,000, the nearest 100K for 1–10 million, the nearest million above 10 million).
Figures come from mixed sources and may include second-language speakers or ethnic
population. Many languages have no figure for some or all of their countries; macrolanguage
records (e.g. Swahili `swa`) carry no glottocode and don't match a Glottolog language.

`atlas build --speakers` matches by glottocode first, then by ISO 639-3 code (only where one
Glottolog language has that code), and sets figures only on `SPOKEN_IN` edges Glottolog
already has. At this commit: 5,604 entries, 5,389 matched by glottocode, 55 by ISO, 160
unmatched, 0 conflicting; 5,610 of 5,773 country figures landed on a Glottolog edge.

## Hugging Face Hub metadata

| Field | Value |
|---|---|
| File | `data/raw/hf.jsonl` (committed) |
| Fetched | 23–24 December 2026. All 498 language searches ran on 24 December, on top of a run from the night before that had the old 5,000 limit, so a repo deleted in between may still be listed |
| Command | `atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --resolve-lineage` |
| Scope | every Glottolog language with an ISO 639-3 code spoken in those six countries |
| Limit | 50,000 results per language tag, for models and for datasets; no search reached it. v1.1.0 used 5,000, which cut off Arabic |
| Language rule | the card's `language` field decides; stray tags that look like codes are ignored, and WAXAL's wrong codes for Masaaba and Soga are corrected ([rules](../docs/schema.md#language-tags)) |
| Task rule | the publisher's task tag, kept as published in this file; one wrong tag is corrected when the store is built ([rule](../docs/schema.md#task-tags)) |
| Renamed repos | stored under their current name; `renamed_from` lists the old names that cards still use |
| Unavailable | 646 base models and training datasets named on cards couldn't be fetched (deleted, private or misspelt) and are kept as stubs |
| Fields | repo ID, tags, card language, every declared licence with its name and link, access gating, commit read, pipeline tag, downloads, likes, last modified |
| Access | unauthenticated public API only; no token is used or supported, so the snapshot holds only public metadata and anyone can reproduce it |

## Hugging Face model-card evaluation results

| Field | Value |
|---|---|
| File | `data/raw/evals.jsonl` (committed) |
| Fetched | 23–24 December 2026 |
| Endpoint | `GET https://huggingface.co/api/models/{id}?expand=model-index`, one request per model; returns only `_id`, `id` and the card's `model-index` (the same block as `cardData["model-index"]`) |
| Command | `atlas fetch-evals --task asr --max-langs 100` |
| Scope | the 3,225 non-stub ASR models whose card lists at most 100 languages |
| Result | 3,224 fetched; one, `AsadIsmail/whisper-large-v3-ternary`, was no longer public; 626 models with at least one result; 1,832 result lines (one per reported metric); 18 malformed entries skipped (8 non-numeric values, 7 results with no dataset, 3 `model-index` blocks that weren't lists) |
| Access | unauthenticated public API only |

Every result is self-reported by the model's author; Hugging Face's `verified` flag is false
on all 1,832. The build matches 144 datasets already in the store and
adds 78 stubs for datasets referenced only by results. Scale handling and the language
mapping are described in [`docs/schema.md`](../docs/schema.md).

## Curated dataset caveats

| Field | Value |
|---|---|
| File | `data/curation/dataset_caveats.tsv` (committed) |
| Curated by | the author, by hand; not fetched |
| Columns | `dataset_id`, `caveat` (`rehosted_restricted` or `not_training_data`), `note`, `source_url`, `checked` |
| Rows | 2, both checked 3 December 2026 |
| Build | `atlas build ... --caveats data/curation/dataset_caveats.tsv`; fails if a row names a dataset that isn't in the store |

Each row records something a dataset's own metadata gets wrong, with the public page that
shows it and the date it was checked:

- `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task` (`rehosted_restricted`):
  labelled CC0-1.0, but the data is Mozilla Common Voice, distributed only through Mozilla
  Data Collective, whose [terms](https://mozilladatacollective.com/terms) prohibit hosting
  it on other platforms.
- `waxal-benchmarking/waxalnet-asr-results` (`not_training_data`): evaluation outputs behind
  a benchmark paper; its [card](https://huggingface.co/datasets/waxal-benchmarking/waxalnet-asr-results)
  says no audio is included.

**Caveats on one language of a dataset** are in `data/curation/dataset_language_caveats.tsv`
(2 rows, checked 23 December 2026), loaded with `--language-caveats`. The
[`Sunbird/salt` card](https://huggingface.co/datasets/Sunbird/salt) gives Tooro (`ttj`) and Soga
(`xog`) translated text only (`text_only`, for `asr` and `tts`). It is new in v1.2.0, and lowers
Uganda's `ready_verified` from 5 to 4.

Public pages only; not legal advice. A caveat changes no licence or status; it adds the
`caveat*` properties and the columns described in [`docs/schema.md`](../docs/schema.md).

## Checksums

`data/CHECKSUMS.sha256` records the SHA-256 of `data/raw/hf.jsonl`,
`data/raw/linguameta.tsv`, `data/raw/evals.jsonl`, `data/curation/dataset_caveats.tsv`,
`data/curation/dataset_language_caveats.tsv` and `data/atlas.rl` for the committed snapshot. Verify with:

```bash
shasum -a 256 -c data/CHECKSUMS.sha256
```

**Content digest.** The `.rl` file is not byte-identical between builds of the same inputs
(Relate's storage layout differs), so its checksum pins this particular file, not the
output of a build. `atlas digest` hashes a canonical, sorted export of every node and
relationship instead. For the committed store:

| Field | Value |
|---|---|
| `atlas digest` | `bdb0f3b1e743c8926e6053b337f3fb90cc32d2a0996fa0ac5a6f9081ed001777` |
| Nodes | 45,114 |
| Relationships | 856,209 |

A rebuild with `--hf data/raw/hf.jsonl --speakers data/raw/linguameta.tsv --evals
data/raw/evals.jsonl --caveats data/curation/dataset_caveats.tsv --language-caveats
data/curation/dataset_language_caveats.tsv` from Glottolog v5.4 must print the same digest.

After a rebuild, regenerate it with
`shasum -a 256 data/raw/hf.jsonl data/raw/linguameta.tsv data/raw/evals.jsonl data/curation/dataset_caveats.tsv data/curation/dataset_language_caveats.tsv data/atlas.rl > data/CHECKSUMS.sha256`.
