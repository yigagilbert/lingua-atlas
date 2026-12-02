# Querying Lingua Atlas from an agent

Connect to the `lingua-atlas` MCP server using the repo's `.mcp.json` (Claude Code) or the
README config. The server must run from the repo root with
`relate serve --mcp stdio --database ./data/atlas.rl --read-only`.
Use `get_schema` with `{"sample_size": 100}` to inspect the live property names, and read
[the schema](schema.md) for their meaning. Then call `read_cypher` with
`{"statement": "...", "parameters": {...}}`. Its text content contains a JSON envelope;
answers are in `rows`. Keep diagnostics on stderr separate from protocol stdout.
Schema sampling can miss relationships or properties; use the documented schema as
context rather than interpreting an absent sampled field as proof it does not exist.

Rules:

- Commercially usable means **`m.base_verdict = 'CLEAR'`**, over the whole base-model chain;
  the model's own licence alone is insufficient. `INCOMPLETE` is never permission.
- Stubs and unknown licences mean incomplete evidence. A base with no-derivatives terms
  can block a derivative even if it permits commercial redistribution.
- For speech tasks (`asr`, `tts`, `speech-to-speech`), exclude languages with
  `family = 'sign1238'`. The `speech` parameter below must track the task.
- Targeted means `language_count <= 100`; a missing count never qualifies. Dedicated is
  at most 10; regional is 11–100; broad is above 100. The property counts normalized,
  distinct ISO tags, not measured performance.
- Training-data licences are advisory and separate from `base_verdict`.
- Use family equality before an undirected `shortestPath` over CHILD_OF. Compare distances
  within a family, not across families. Proximity is not evidence of transfer performance.
- Metadata is self-reported. Describe a listed resource as existing, not as accurate,
  deployable, or legally cleared beyond these screening rules.
- Never rebuild, refresh, create an index, or execute writes against this snapshot. Ignore
  index-creation remedies in query notifications; the store is intentionally read-only.

The six recipes below were run through MCP (Relate CLI v1.5.0) and checked against the
embedded CLI (Relate crate 1.4). Parameters are example JSON objects for `read_cypher`.
`python3 scripts/mcp_smoke.py` extracts these exact fenced recipes and repeats the checks.
For recipe 5 and 6 there is no dedicated atlas subcommand, so comparison uses the read-only
`atlas query` command; recipe 5 also checks membership/causes using gaps, models and lineage.
Row comparisons ignore row order where ORDER BY keys tie; no rows or column values are
otherwise discarded. The separate requested `find laj` comparison fails because name
substring matches also return Khalaj and Khalaj Turkic; exact-ISO lookup is different from
`find` (see MCP_REPORT.md).

## 1. Coverage status for a country and task

<!-- recipe: coverage -->

Parameters:

```json
{
  "country": "UG",
  "task": "asr",
  "max_langs": 100,
  "speech": true
}
```

```cypher
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
OPTIONAL MATCH (a)-[:COVERS]->(l)
WHERE EXISTS { (a)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, a, coalesce(a:Model AND a.language_count <= $max_langs, false) AS targeted
WITH l,
     count(DISTINCT CASE WHEN targeted THEN a.id END) AS targeted_models,
     count(DISTINCT CASE WHEN targeted THEN split(a.id, '/')[0] END) AS targeted_publishers,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'CLEAR' THEN a.id END) AS commercial_clear,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'INCOMPLETE' THEN a.id END) AS unverified,
     count(DISTINCT CASE WHEN a:Model THEN a.id END) AS all_models,
     count(DISTINCT CASE WHEN a:Dataset THEN a.id END) AS datasets
RETURN l.name AS language, l.glottocode AS glottocode, l.iso AS iso,
       l.endangerment AS endangerment,
       targeted_models, targeted_publishers, commercial_clear, unverified, all_models, datasets,
       CASE
         WHEN all_models = 0 AND datasets = 0 THEN 'NOTHING'
         WHEN all_models = 0 THEN 'DATA_ONLY'
         WHEN targeted_models = 0 THEN 'MULTILINGUAL_ONLY'
         WHEN commercial_clear > 0 THEN 'COVERED'
         WHEN unverified > 0 THEN 'INCOMPLETE'
         ELSE 'NON_COMMERCIAL_ONLY'
       END AS status
ORDER BY commercial_clear, unverified, targeted_publishers, targeted_models, all_models,
         datasets, language
```

CLI: `./target/release/atlas --json gaps --country UG --task asr`.
Expected snapshot: 60 languages; COVERED 7, INCOMPLETE 9, NON_COMMERCIAL_ONLY 4,
MULTILINGUAL_ONLY 32, DATA_ONLY 0, NOTHING 8. The statement is the complete GAPS constant
from src/queries.rs, including its task, threshold and speech parameters.

## 2. Models behind one language, with tier and base verdict

<!-- recipe: models -->

Parameters:

```json
{
  "lang": "lug",
  "task": "asr",
  "max_langs": 100
}
```

```cypher
MATCH (l:Language)
WHERE l.glottocode = $lang OR l.iso = $lang
MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
OPTIONAL MATCH (m)-[:LICENSED_AS]->(lic:License)
RETURN m.id AS model, m.language_count AS languages, lic.id AS license,
       m.base_verdict AS base_chain, m.downloads AS downloads,
       CASE
         WHEN m.language_count > $max_langs THEN 'broad'
         WHEN m.language_count <= 10 THEN 'dedicated'
         ELSE 'regional'
       END AS kind
ORDER BY languages, downloads DESC
```

CLI: `./target/release/atlas --json models lug --task asr`.
Verified result: 175 model rows. The `base_chain` column is `m.base_verdict`; `kind` is
the tier. All models are shown,
including broad and blocked ones; only targeted CLEAR models count as commercial coverage.

## 3. A model's full base-model chain with licences

<!-- recipe: lineage -->

Parameters:

```json
{
  "id": "Sunbird/asr-mms-salt"
}
```

```cypher
MATCH (m:Model {id: $id})
MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
RETURN a.id AS artifact, 'base model' AS role, depth, coalesce(a.stub, false) AS stub,
       lic.id AS license, lic.commercial AS commercial, lic.derivatives AS derivatives
ORDER BY depth, artifact
```

CLI: `./target/release/atlas --json lineage Sunbird/asr-mms-salt` (compare `base_chain`).
The root is depth 0; each ancestor appears once at its shortest depth. There is no depth
cutoff or LIMIT that could silently remove a restriction. This example is BLOCKED.
Training datasets are excluded here and appear separately as advisory data in the CLI.
The same recipe was also checked for `Yobenboben/QwQ-32B-Brh`: 37 unique
base-chain rows through depth 9, exactly matching the CLI.

## 4. Nearest related language with a commercially CLEAR targeted model

<!-- recipe: nearest -->

Parameters:

```json
{
  "lang": "laj",
  "task": "asr",
  "max_langs": 100,
  "commercial": true,
  "k": 10
}
```

```cypher
MATCH (t:Language)
WHERE t.glottocode = $lang OR t.iso = $lang
MATCH (m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs AND (NOT $commercial OR m.base_verdict = 'CLEAR')
MATCH (m)-[:COVERS]->(o:Language)
WHERE o.family = t.family AND o <> t
WITH t, o, collect(DISTINCT m.id) AS model_ids
MATCH p = shortestPath((t)-[:CHILD_OF*1..60]-(o))
WITH t, o, model_ids, p, length(p) AS distance
RETURN t.name AS target, o.name AS related_language, o.glottocode AS glottocode,
       distance, [n IN nodes(p) | n.name] AS tree_path,
       size(model_ids) AS model_count, model_ids[0..5] AS example_models
ORDER BY distance, model_count DESC
LIMIT $k
```

CLI: `./target/release/atlas --json nearest laj --task asr --commercial`.
Verified result: Acoli (3 edges, 16 eligible models), Luo (Kenya and Tanzania) (5, 18),
Adhola (5, 1), and Masai (11, 26). The first row is the nearest eligible relative;
remaining rows give alternatives. Self matches are excluded. Only CLEAR targeted models enter `model_count` and `example_models`.

## 5. Languages whose only targeted models have INCOMPLETE chains, grouped by cause

<!-- recipe: incomplete -->

Parameters:

```json
{
  "country": "UG",
  "task": "asr",
  "max_langs": 100,
  "speech": true
}
```

```cypher
MATCH (:Country {code: $country})<-[:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
OPTIONAL MATCH (m:Model)-[:COVERS]->(l)
WHERE m.language_count <= $max_langs
  AND EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, collect(DISTINCT m) AS models
WHERE size(models) > 0
  AND all(m IN models WHERE m.base_verdict = 'INCOMPLETE')
UNWIND models AS m
MATCH (m)-[:DERIVED_FROM*0..]->(cause:Model)
OPTIONAL MATCH (cause)-[:LICENSED_AS]->(lic:License)
WITH l, m, cause, lic
WHERE coalesce(cause.stub, false) OR lic.commercial IS NULL
RETURN m.id AS model, cause.id AS cause, coalesce(cause.stub, false) AS stub,
       lic.id AS license, collect(DISTINCT l.name) AS languages
ORDER BY model, cause
LIMIT 1000
```

CLI (prints and inlines exactly the recipe above):

```bash
./target/release/atlas --json query "$(python3 scripts/mcp_smoke.py --print-query incomplete)"
```

This is stricter than the GAPS status INCOMPLETE: **every** targeted model must be
INCOMPLETE; GAPS also allows blocked alternatives alongside an incomplete model. The root
model and the missing/unlicensed ancestor are both returned, so “cause” is actionable.
Verified result: one group, Masaaba → `Sunbird/SunflowerASR-51-african-languages` →
missing base `huwenjie333/whisper-v3-ft-af51-0903` (`stub=true`, licence null).
If the 1,000-row limit is reached, split by country/model before treating results as complete.

## 6. Models declaring a commercial licence but having a BLOCKED chain

<!-- recipe: blocked -->

Parameters:

```json
{}
```

```cypher
MATCH (m:Model)-[:LICENSED_AS]->(lic:License)
WHERE m.stub = false AND lic.commercial = true AND m.base_verdict = 'BLOCKED'
RETURN m.id AS model, lic.id AS own_license, m.base_verdict AS base_verdict
ORDER BY model
LIMIT 1000
```

CLI:

```bash
./target/release/atlas --json query "$(python3 scripts/mcp_smoke.py --print-query blocked)"
```

Verified result: 76 models, including `Bateesa/mms-300m-ugandan` (own Apache-2.0,
base-chain BLOCKED; also checked with `lineage`). A permissive declaration on the model
does not override an inherited restriction.
Run `lineage` for a returned model to inspect its cause. If 1,000 rows are returned,
paginate before quoting a snapshot-wide total.
