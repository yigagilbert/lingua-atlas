# Data sources

`data/atlas.rl` is built from two inputs. Both are fixed, so the build is reproducible.

## Glottolog

| Field | Value |
|---|---|
| Source | https://github.com/glottolog/glottolog-cldf |
| Release | v5.4 |
| Commit | `84977fcab99ddca540550ba99984a32e908a7fcf` (10 November 2026) |
| Licence | CC-BY-4.0 |
| Files used | `cldf/languages.csv`, `cldf/values.csv` (`classification`, `aes`) |

```bash
git clone --depth 1 --branch v5.4 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf
```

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

`data/CHECKSUMS.sha256` records the SHA-256 of `data/raw/hf.jsonl` and `data/atlas.rl` for
the committed snapshot. Verify with:

```bash
shasum -a 256 -c data/CHECKSUMS.sha256
```

After a rebuild, regenerate it with
`shasum -a 256 data/raw/hf.jsonl data/atlas.rl > data/CHECKSUMS.sha256`.
