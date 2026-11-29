# Graph schema

Give this file to an agent that queries the atlas over MCP.

## Nodes

| Label | Key | Properties |
|---|---|---|
| `Languoid` | `glottocode` | `name`, `level` (`family` / `language` / `dialect`), `iso` (ISO 639-3), `macroarea`, `lat`, `lon`, `endangerment`, `family` (top-level family glottocode) |
| `Language` | | extra label on every `Languoid` with `level = 'language'` |
| `Country` | `code` (ISO 3166 alpha-2) | `name` |
| `Model` | `id` (Hugging Face repo id) | `url`, `downloads`, `likes`, `last_modified`, `stub` |
| `Dataset` | `id` (Hugging Face repo id) | `url`, `downloads`, `likes`, `last_modified`, `stub` |
| `Task` | `name` | e.g. `asr`, `tts`, `mt`, `speech-to-speech`, `language-modelling` |
| `License` | `id` | `commercial` (true / false / null), `family` (`permissive`, `restricted-use`, `non-commercial`, `unknown`) |

`stub = true` means the node was referenced (as a base model or training set) but its own
metadata was not fetched. Treat its license as unknown.

## Relationships

| Pattern | Meaning |
|---|---|
| `(:Languoid)-[:CHILD_OF]->(:Languoid)` | parent in the Glottolog classification |
| `(:Languoid)-[:SPOKEN_IN]->(:Country)` | Glottolog country assignment |
| `(:Model\|Dataset)-[:COVERS]->(:Language)` | language tags declared on Hugging Face |
| `(:Model\|Dataset)-[:FOR_TASK]->(:Task)` | pipeline tag or task category |
| `(:Model\|Dataset)-[:LICENSED_AS]->(:License)` | declared license |
| `(:Model)-[:DERIVED_FROM {how}]->(:Model)` | base model; `how` is `finetune`, `adapter`, `quantized`, `merge` or `base` |
| `(:Model)-[:TRAINED_ON]->(:Dataset)` | declared training data |

## Query rules for agents

- Tree distance between two languages: `shortestPath((a)-[:CHILD_OF*..60]-(b))`, filtered first by `a.family = b.family`.
- Never treat `commercial IS NULL` or `stub = true` as permitted. Report it as INCOMPLETE.
- Hugging Face language tags are self-reported by authors. Say so when it matters.
