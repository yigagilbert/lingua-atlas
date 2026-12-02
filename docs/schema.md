# Graph schema

Give this file to an agent that queries the atlas over MCP.

## Nodes

| Label | Key | Properties |
|---|---|---|
| `Languoid` | `glottocode` | `name` (Glottolog primary name), `level` (`family` / `language` / `dialect`), `iso` (ISO 639-3), `macroarea`, `lat`, `lon`, `endangerment`, `family` (top-level family glottocode; the node itself if top-level) |
| `Language` | | extra label on every `Languoid` with `level = 'language'` |
| `Country` | `code` (ISO 3166 alpha-2) | `name` |
| `Model` | `id` (Hugging Face repo id) | `url`, `downloads`, `likes`, `last_modified`, `stub`, `language_count`, `base_verdict`, `chain_issue`, `chain_issue_at` |
| `Dataset` | `id` (Hugging Face repo id) | `url`, `downloads`, `likes`, `last_modified`, `stub`, `language_count` |
| `Task` | `name` | e.g. `asr`, `tts`, `mt`, `speech-to-speech`, `language-modelling` |
| `License` | `id` | `commercial` (true / false / null), `derivatives` (true / false / null), `family` (`permissive`, `copyleft`, `no-derivatives`, `restricted-use`, `non-commercial`, `unknown`) |

`level = 'family'` covers every grouping node in Glottolog, top-level families and subgroups
alike.

### Computed properties

- **`stub`**: `true` when the node was referenced (as a base model or training set) but its
  own metadata wasn't fetched. A stub has no licence; treat it as unknown.
- **`language_count`**: number of distinct languages on the card after normalising tags to
  ISO 639-3 (so `lg` and `lug` count once). Missing on stubs. Coverage queries treat a model
  as *targeted* when `language_count <= $max_langs` (default 100); a missing value is never
  targeted.
- **`base_verdict`** (models only): the commercial-use verdict over the model's full
  `DERIVED_FROM` chain, computed at build time.
  `BLOCKED` if any link has `commercial = false`, or any base model (not the model itself)
  has `derivatives = false`; otherwise `INCOMPLETE` if any link is a stub or has
  `commercial = null`; otherwise `CLEAR`. Training data doesn't affect it.
- **`chain_issue`** and **`chain_issue_at`** (models only): why the verdict isn't `CLEAR`,
  and the ID of the link where it happens (the model itself if the issue is its own
  licence). `chain_issue` is `non-commercial`, `no-derivatives`, `unavailable` (the base
  model isn't publicly fetchable: deleted, renamed or private) or `unknown-licence`. A
  blocking issue anywhere in the chain is reported before a nearer unverifiable one.
  Missing when the verdict is `CLEAR`.

All Hugging Face data is fetched without authentication: the store holds only public
metadata.

## Relationships

| Pattern | Meaning |
|---|---|
| `(:Languoid)-[:CHILD_OF]->(:Languoid)` | parent in the Glottolog classification |
| `(:Languoid)-[:SPOKEN_IN]->(:Country)` | Glottolog country assignment |
| `(:Model\|Dataset)-[:COVERS]->(:Language)` | language tags declared on Hugging Face |
| `(:Model\|Dataset)-[:FOR_TASK]->(:Task)` | pipeline tag or task category |
| `(:Model\|Dataset)-[:LICENSED_AS]->(:License)` | declared licence (exactly one per artifact) |
| `(:Model)-[:DERIVED_FROM {how}]->(:Model)` | base model; `how` is `finetune`, `adapter`, `quantized`, `merge` or `base` |
| `(:Model)-[:TRAINED_ON]->(:Dataset)` | declared training data |

## Query rules for agents

- Commercial use: use `m.base_verdict = 'CLEAR'`, not the model's own licence. To explain a
  non-CLEAR verdict, return `m.chain_issue` and `m.chain_issue_at`.
- Tree distance between two languages: `shortestPath((a)-[:CHILD_OF*..60]-(b))`, filtered
  first by `a.family = b.family`.
- Sign languages are under family `sign1238`; leave them out of speech-task counts.
- Never treat `commercial IS NULL` or `stub = true` as permitted. Report it as INCOMPLETE.
- Hugging Face language tags are self-reported by authors. Say so when it matters.
