# Data sources

`data/atlas.rl` is built from three inputs. All are fixed, so the build is reproducible
offline.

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
| Fetched | early December 2026 |
| Command | `atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --resolve-lineage` |
| Scope | every Glottolog language with an ISO 639-3 code spoken in those six countries |
| Limit | 5,000 results per language tag, models and datasets |
| Fields | repo ID, tags, card language and licence, pipeline tag, downloads, likes, last modified |
| Access | unauthenticated public API only; no token is used or supported, so the snapshot holds only public metadata and anyone can reproduce it |

## Checksums

`data/CHECKSUMS.sha256` records the SHA-256 of `data/raw/hf.jsonl`,
`data/raw/linguameta.tsv` and `data/atlas.rl` for the committed snapshot. Verify with:

```bash
shasum -a 256 -c data/CHECKSUMS.sha256
```

After a rebuild, regenerate it with
`shasum -a 256 data/raw/hf.jsonl data/raw/linguameta.tsv data/atlas.rl > data/CHECKSUMS.sha256`.
