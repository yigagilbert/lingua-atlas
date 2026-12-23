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
- Training-data licences are advisory and separate from `base_verdict`. Use recipe 11 to list
  them, and report concerns as things to review, never as a final licence. No declared
  dataset means "not disclosed", not "no restrictions".
- Speaker figures: use `r.speakers` on the `SPOKEN_IN` edge for a country. It is null when
  LinguaMeta has no figure for that country; never substitute `l.speakers_total`. Figures
  are rounded by the source, come from mixed sources, may include second-language speakers
  or ethnic population, and are missing for many languages. Report how many languages had
  no figure alongside any sum.
- Use family equality before an undirected `shortestPath` over CHILD_OF. Compare distances
  within a family, not across families. Proximity is not evidence of transfer performance.
- Metadata is self-reported. Describe a listed resource as existing, not as accurate,
  deployable, or legally cleared beyond these screening rules.
- `REPORTS` results are self-reported model-card numbers. Compare `value_fraction` only
  within one dataset and split; `scale = 'unknown'` means the value may be a fraction or a
  percentage. Say when a result is on a training split. No result is not evidence of a bad
  model.
- Never rebuild, refresh, create an index, or execute writes against this snapshot. Ignore
  index-creation remedies in query notifications; the store is intentionally read-only.

## Known dataset caveats

Some datasets' public metadata is misleading in ways the atlas can't detect from the
metadata itself. The author records these by hand in `data/curation/dataset_caveats.tsv`,
each with a public source and the date it was checked, and the build copies them onto the
Dataset as `caveat`, `caveat_note` and `caveat_source` (null when there is no caveat):

| `caveat` | Meaning |
|---|---|
| `rehosted_restricted` | A re-upload whose licence label drops the original's terms. Currently `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task`: Mozilla Common Voice data labelled CC0-1.0, whose original is distributed only through Mozilla Data Collective, whose terms prohibit re-hosting it. |
| `not_training_data` | Evaluation outputs rather than training data. Currently `waxal-benchmarking/waxalnet-asr-results` (the card says no audio is included). |

Rules:

- Whenever you recommend or cite a dataset, check `d.caveat`; if it is set, state the
  caveat and its `caveat_note` alongside the recommendation.
- A `rehosted_restricted` dataset (or any caveated dataset) does not count as verified
  commercial data, whatever its licence label says. Recipe 8 returns
  `verified_commercial_datasets`, which leaves caveated datasets out; `atlas summary`
  reports `ready_verified`, the ready languages with at least one.

**One known error isn't in the store.** `Sunbird/salt` has only text for Tooro (`ttj`) and Soga
(`xog`), but the store links it to both for `asr` and `tts`. Don't cite it as speech data for either.
The correction is curated in `data/curation/dataset_language_caveats.tsv`, but the v1.1.0 store was
built before it, so nothing in the store shows it (card checked 23 December 2026). In a store
built with that file, the `COVERS` edge has `caveat = 'text_only'` and `caveat_tasks`, and recipe 8
applies them.

To list them: `MATCH (d:Dataset) WHERE d.caveat IS NOT NULL RETURN d.id, d.caveat,
d.caveat_note, d.caveat_source`.

## Recipes

The eleven recipes below were run through MCP (Relate CLI v1.5.0) and checked against the
embedded CLI (Relate crate 1.4). Parameters are example JSON objects for `read_cypher`.
`python3 scripts/mcp_smoke.py` extracts these exact fenced recipes and repeats the checks.
For recipes 5, 6 and 7 there is no dedicated atlas subcommand, so comparison uses the
read-only `atlas query` command; recipe 5 also checks membership/causes using gaps, models
and lineage, and recipe 7 checks its languages and order against `gaps`. Recipe 8 is
compared with `atlas ready`, and the script also checks the Peacockery caveat and that
`ready_verified` in `atlas summary` equals the recipe's rows with
`verified_commercial_datasets > 0`. Recipe 9 is compared with `atlas evals`, and the models whose
rows count must equal `evaluated_clear` for that language in `atlas gaps`. Recipe 10 is
compared with `atlas leverage`, and its first Ugandan row must be
`huwenjie333/whisper-v3-ft-af51-0903` with 8 languages. Recipe 11 is compared with
`training_data` in `atlas lineage`, without the `flags` column the CLI adds. Row comparisons ignore row order where ORDER BY keys tie; no
rows or column values are otherwise discarded. The script's exact-ISO check runs the same
Cypher through MCP and `atlas query`; `find` is a different, substring lookup (`find laj`
also returns Khalaj and Khalaj Turkic), which the script records as a note only.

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
MATCH (:Country {code: $country})<-[sp:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
OPTIONAL MATCH (a)-[:COVERS]->(l)
WHERE EXISTS { (a)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, sp.speakers AS speakers_in_country, a,
     coalesce(a:Model AND a.language_count <= $max_langs, false) AS targeted
WITH l, speakers_in_country,
     count(DISTINCT CASE WHEN targeted THEN a.id END) AS targeted_models,
     count(DISTINCT CASE WHEN targeted THEN split(a.id, '/')[0] END) AS targeted_publishers,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'CLEAR' THEN a.id END) AS commercial_clear,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'INCOMPLETE' THEN a.id END) AS unverified,
     count(DISTINCT CASE WHEN a:Model THEN a.id END) AS all_models,
     count(DISTINCT CASE WHEN a:Dataset THEN a.id END) AS datasets,
     count(DISTINCT CASE WHEN targeted AND a.base_verdict = 'CLEAR' AND EXISTS {
         MATCH (a)-[r:REPORTS]->(:Dataset)
         WHERE r.metric IN ['wer', 'cer'] AND NOT coalesce(r.training_split, false)
           AND (r.language_iso = l.iso OR r.dataset_language_iso = l.iso)
       } THEN a.id END) AS evaluated_clear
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
       END AS status,
       speakers_in_country, l.speakers_total AS speakers_total,
       l.description_level AS description_level, evaluated_clear
ORDER BY commercial_clear, unverified, targeted_publishers, targeted_models, all_models,
         datasets, language
```

CLI: `./target/release/atlas --json gaps --country UG --task asr`.
Expected snapshot: 60 languages; COVERED 8, INCOMPLETE 8, NON_COMMERCIAL_ONLY 4,
MULTILINGUAL_ONLY 32, DATA_ONLY 0, NOTHING 8. The statement is the complete GAPS constant
from src/queries.rs, including its task, threshold and speech parameters. The last three
columns (`speakers_in_country`, `speakers_total`, `description_level`, `evaluated_clear`)
are context and don't affect the status. `evaluated_clear` counts targeted CLEAR models with
a self-reported WER or CER for the language (rule in [the schema](schema.md)).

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
       m.base_verdict AS base_chain, m.chain_issue AS issue, m.chain_issue_at AS issue_at,
       m.downloads AS downloads,
       CASE
         WHEN m.language_count > $max_langs THEN 'broad'
         WHEN m.language_count <= 10 THEN 'dedicated'
         ELSE 'regional'
       END AS kind
ORDER BY languages, downloads DESC
```

CLI: `./target/release/atlas --json models lug --task asr`.
Verified result: 175 model rows. The `base_chain` column is `m.base_verdict`; `issue` and
`issue_at` say why a chain isn't CLEAR and where; `kind` is the tier. All models are shown,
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
Training datasets are excluded here; recipe 11 lists them.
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
Verified result: Acoli (3 edges, 16 eligible models), Luo (Kenya and Tanzania) (5, 17),
Adhola (5, 1), and Masai (11, 9). The first row is the nearest eligible relative;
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
Verified result: no rows for Uganda. Every language with an INCOMPLETE model now also has a
BLOCKED or CLEAR one.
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

Verified result: 70 models, including `Bateesa/mms-300m-ugandan` (own Apache-2.0,
base-chain BLOCKED; also checked with `lineage`). A permissive declaration on the model
does not override an inherited restriction.
Run `lineage` for a returned model to inspect its cause. If 1,000 rows are returned,
paginate before quoting a snapshot-wide total.

## 7. Largest languages without a commercially CLEAR targeted model, by speakers

<!-- recipe: speakers -->

Parameters:

```json
{
  "country": "UG",
  "task": "asr",
  "max_langs": 100,
  "speech": true,
  "k": 10
}
```

```cypher
MATCH (:Country {code: $country})<-[s:SPOKEN_IN]-(l:Language)
WHERE s.speakers IS NOT NULL AND NOT ($speech AND l.family = 'sign1238')
  AND NOT EXISTS {
    MATCH (l)<-[:COVERS]-(m:Model)-[:FOR_TASK]->(:Task {name: $task})
    WHERE m.language_count <= $max_langs AND m.base_verdict = 'CLEAR'
  }
RETURN l.name AS language, l.glottocode AS glottocode, s.speakers AS speakers_in_country,
       l.speakers_total AS speakers_total, l.description_level AS description_level
ORDER BY speakers_in_country DESC, language
LIMIT $k
```

CLI:

```bash
./target/release/atlas --json query "$(python3 scripts/mcp_smoke.py --print-query speakers)"
```

Only languages with a LinguaMeta figure for that country appear; the rest are not zero, just
unknown. Count them separately (`atlas summary`: `languages` minus `with_speaker_figure`).
Verified result: Kenyi (3,100,000), Chiga (2,300,000), Lugbara and Teso (1,700,000 each),
Lango and Southern Ma'di (1,600,000 each), Tooro (820,000), Karamojong (740,000),
Nyoro (670,000). The script also checks the language list and
order against `atlas gaps`. Kenyi's figure is a single Wikipedia-sourced number; check it
before quoting (see docs/findings.md).

## 8. Data-ready gaps: commercial targeted datasets but no CLEAR targeted model

<!-- recipe: ready -->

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
MATCH (:Country {code: $country})<-[sp:SPOKEN_IN]-(l:Language)
WHERE NOT ($speech AND l.family = 'sign1238')
  AND NOT EXISTS {
    MATCH (l)<-[:COVERS]-(m:Model)-[:FOR_TASK]->(:Task {name: $task})
    WHERE m.language_count <= $max_langs AND m.base_verdict = 'CLEAR'
  }
MATCH (l)<-[cov:COVERS]-(d:Dataset)-[:FOR_TASK]->(:Task {name: $task})
WHERE d.language_count <= $max_langs
OPTIONAL MATCH (d)-[:LICENSED_AS]->(lic:License)
WITH l, sp, d, coalesce(lic.commercial = true, false) AS commercial,
     coalesce(d.caveat, CASE WHEN $task IN coalesce(cov.caveat_tasks, []) THEN cov.caveat END)
       AS caveat
ORDER BY d.downloads DESC, d.id
WITH l, sp.speakers AS speakers_in_country,
     collect(DISTINCT CASE WHEN commercial THEN d.id END) AS commercial_ids,
     count(DISTINCT CASE WHEN NOT commercial THEN d.id END) AS other_datasets,
     collect(DISTINCT CASE WHEN commercial AND caveat IS NOT NULL
                           THEN d.id + ': ' + caveat END) AS dataset_caveats,
     count(DISTINCT CASE WHEN commercial AND caveat IS NULL THEN d.id END)
       AS verified_commercial_datasets
WHERE size(commercial_ids) > 0
OPTIONAL MATCH (m:Model)-[:COVERS]->(l)
WHERE EXISTS { (m)-[:FOR_TASK]->(:Task {name: $task}) }
WITH l, speakers_in_country, commercial_ids, other_datasets, dataset_caveats,
     verified_commercial_datasets,
     count(DISTINCT m.id) AS all_models,
     count(DISTINCT CASE WHEN m.language_count <= $max_langs THEN m.id END) AS targeted_models,
     count(DISTINCT CASE WHEN m.language_count <= $max_langs AND m.base_verdict = 'INCOMPLETE'
                         THEN m.id END) AS unverified
WITH l, speakers_in_country, commercial_ids, other_datasets, dataset_caveats,
     verified_commercial_datasets,
     CASE
       WHEN all_models = 0 THEN 'DATA_ONLY'
       WHEN targeted_models = 0 THEN 'MULTILINGUAL_ONLY'
       WHEN unverified > 0 THEN 'INCOMPLETE'
       ELSE 'NON_COMMERCIAL_ONLY'
     END AS status
RETURN l.name AS language, l.glottocode AS glottocode, status,
       size(commercial_ids) AS commercial_datasets, commercial_ids[0..5] AS example_datasets,
       other_datasets, speakers_in_country, l.description_level AS description_level,
       dataset_caveats, verified_commercial_datasets
ORDER BY speakers_in_country IS NULL, speakers_in_country DESC, commercial_datasets DESC,
         language
```

CLI: `./target/release/atlas --json ready --country UG --task asr`.
`status` is the GAPS status, recomputed in the query. A dataset counts as commercial only
when its own licence has `commercial = true`; unknown licences count in `other_datasets`.
Dataset licences and language tags are self-reported, some "datasets" are benchmark result
repositories, and share-alike terms (CC-BY-SA) still apply. Verified result: 13 Ugandan
languages, led by Kenyi, Chiga, Lugbara and Teso.

`dataset_caveats` lists the counted commercial datasets that carry a caveat (`id: caveat`),
and `verified_commercial_datasets` counts the commercial datasets with none (see
[Known dataset caveats](#known-dataset-caveats)). Neither changes `commercial_datasets` or
which languages are returned. For UG, 8 of the 13 rows have `verified_commercial_datasets = 0`
because their only commercial dataset is the Peacockery upload; state that caveat when
recommending them. Across UG, KE and TZ, `ready_verified` in `atlas summary` is 5, 5 and 5.
Tooro's `verified_commercial_datasets = 1` is wrong: it counts `Sunbird/salt`, which has no Tooro
speech. The corrected figures are 9 of 13 rows, and 4, 5 and 5.

## 9. Self-reported WER/CER for one language

<!-- recipe: evals -->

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
MATCH (m)-[r:REPORTS]->(d:Dataset)
WHERE r.language_iso = l.iso OR r.language_iso IS NULL
WITH l, m, r, d,
     CASE
       WHEN m.language_count > $max_langs THEN 'broad'
       WHEN m.language_count <= 10 THEN 'dedicated'
       ELSE 'regional'
     END AS tier,
     CASE
       WHEN r.language_iso IS NOT NULL THEN 'config'
       WHEN r.dataset_language_iso = l.iso THEN 'dataset covers language'
       WHEN coalesce(r.shared_language_count, 0) > 1 AND EXISTS { (d)-[:COVERS]->(l) }
         THEN 'language ambiguous'
       ELSE 'language unknown'
     END AS attributed_by
WITH d.id AS dataset, r.metric AS metric, r.scale AS scale, min(r.value) AS lowest,
     collect({dataset_name: r.dataset_name, config: r.config, split: r.split,
              training_split: coalesce(r.training_split, false), value: r.value,
              fraction: r.value_fraction, model: m.id, tier: tier,
              base_verdict: m.base_verdict, attributed_by: attributed_by,
              verified: r.verified}) AS results
UNWIND results AS x
RETURN dataset, x.dataset_name AS dataset_name, x.config AS config, x.split AS split,
       x.training_split AS training_split, metric, x.value AS value, scale,
       x.fraction AS fraction, x.value = lowest AS lowest_in_group, x.model AS model,
       x.tier AS tier, x.base_verdict AS base_verdict, x.attributed_by AS attributed_by,
       x.verified AS verified,
       (metric IN ['wer', 'cer'] AND x.tier <> 'broad' AND x.base_verdict = 'CLEAR'
        AND x.attributed_by IN ['config', 'dataset covers language']
        AND NOT x.training_split) AS counts
ORDER BY dataset, CASE metric WHEN 'wer' THEN 0 WHEN 'cer' THEN 1 ELSE 2 END, metric,
         CASE scale WHEN 'percent' THEN 0 WHEN 'fraction' THEN 1 ELSE 2 END, value, model,
         split
```

CLI: `./target/release/atlas --json evals lug --task asr`.
Verified result: 33 rows for Luganda (Ganda), 16 of which count, from 10 models, matching
`evaluated_clear = 10` in `atlas gaps --country UG`. Rows are results the model's author put
on the card (`verified` is false on every row in the snapshot). A row is for the language
when its config names it (`attributed_by = 'config'`) or, with no config, when its dataset
is a fetched Dataset that lists the language and it is the only language the model and
the dataset share (`'dataset covers language'`). A no-config result on a dataset sharing
several languages with the model is `'language ambiguous'`; anything else is
`'language unknown'` (e.g. a LibriSpeech score on a Kinyarwanda card). Both are shown and
never counted. `training_split` rows are shown and never counted. Rows are ranked only within one
dataset, metric and scale; `lowest_in_group` marks the lowest value there. Compare values
only within one dataset and split, and treat `scale = 'unknown'` as either a fraction or a
percentage.

## 10. Highest-leverage fix

<!-- recipe: leverage -->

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
MATCH (l)<-[:COVERS]-(m:Model)-[:FOR_TASK]->(:Task {name: $task})
WHERE m.language_count <= $max_langs AND m.base_verdict IN ['INCOMPLETE', 'BLOCKED']
WITH DISTINCT m
MATCH p = (m)-[:DERIVED_FROM*0..]->(a:Model)
WITH m, a, min(length(p)) AS depth
OPTIONAL MATCH (a)-[:LICENSED_AS]->(lic:License)
WITH m, a,
     CASE
       WHEN lic.commercial = false THEN 'non-commercial'
       WHEN depth > 0 AND lic.derivatives = false THEN 'no-derivatives'
       WHEN coalesce(a.stub, false) THEN 'unavailable'
       WHEN lic.commercial IS NULL THEN 'unknown-licence'
     END AS issue
WITH m, collect(DISTINCT CASE WHEN issue IS NOT NULL THEN a.id END) AS issue_links
MATCH (m)-[:COVERS]->(l:Language)-[:SPOKEN_IN]->(:Country {code: $country})
WHERE NOT ($speech AND l.family = 'sign1238')
WITH m, issue_links, l,
     size(issue_links) = 1 AND issue_links[0] = m.chain_issue_at AS fixable,
     EXISTS {
       MATCH (l)<-[:COVERS]-(c:Model)-[:FOR_TASK]->(:Task {name: $task})
       WHERE c.language_count <= $max_langs AND c.base_verdict = 'CLEAR'
     } AS covered
ORDER BY l.name, m.id
WITH m.chain_issue_at AS link, m.chain_issue AS issue,
     collect(DISTINCT m.id) AS models,
     collect(DISTINCT CASE WHEN fixable AND NOT covered THEN l.name END) AS languages
RETURN link, issue, size(languages) AS languages_gained, languages, models
ORDER BY languages_gained DESC, size(models) DESC, link
```

CLI: `./target/release/atlas --json leverage --country UG --task asr`.
Each row is one link (`chain_issue_at`) holding back targeted INCOMPLETE or BLOCKED models
for the country's languages, with the issue there (`unavailable`, `unknown-licence`,
`non-commercial`, `no-derivatives`), the affected models, and the languages that would gain
a commercially CLEAR targeted model if that link alone were fixed. A model only adds
languages when that link is the only issue anywhere in its chain, and a language counts
only if no CLEAR targeted model covers it yet. Rows are ordered by languages gained.
Verified result for UG: `huwenjie333/whisper-v3-ft-af51-0903` (unavailable) first with 8
languages (Amba (Uganda), Chiga, Konzo, Lendu, Lugbara, Ruuli, Teso, Tooro), via
`Sunbird/SunflowerASR-51-african-languages` and one LoRA derivative; then
`Sunbird/asr-whisper-large-v2-salt` and `jq/whisper-large-v3-salt-plus-xog-myx-kin-swa`
(unknown licence) with 2 each (Lugbara, Teso). This assumes the fixed link's own unseen
chain is clean: if huwenjie333's base proved non-commercial, the gain would be
NON_COMMERCIAL_ONLY, not COVERED. "Fixed" means made public with a licence allowing
commercial use and derivatives; it is not a claim that anyone will do so.

## 11. Training data a model and its bases declare, with licences

<!-- recipe: training -->

Parameters:

```json
{
  "id": "MoritzLaurer/mDeBERTa-v3-base-xnli-multilingual-nli-2mil7"
}
```

```cypher
MATCH (m:Model {id: $id})
MATCH p = (m)-[:DERIVED_FROM*0..]->(by:Model)-[:TRAINED_ON]->(d:Dataset)
WITH d, by, min(length(p)) AS hops
ORDER BY hops, by.id
WITH d, min(hops) AS depth, collect(by.id)[0] AS declared_by
OPTIONAL MATCH (d)-[:LICENSED_AS]->(lic:License)
RETURN d.id AS artifact, 'training data' AS role, depth, declared_by,
       coalesce(d.stub, false) AS stub,
       lic.id AS license, lic.commercial AS commercial, lic.derivatives AS derivatives,
       d.license_name AS license_name, d.license_link AS license_link, d.gated AS gated
ORDER BY depth, artifact
```

CLI: `./target/release/atlas --json lineage MoritzLaurer/mDeBERTa-v3-base-xnli-multilingual-nli-2mil7`
(compare `training_data`; the CLI adds `flags` per dataset, plus `data_disclosure` and
`data_flags` for the model).
`depth` 1 is the model's own data; more is inherited through the base model in `declared_by`.
Verified result: seven datasets. `facebook/anli` is non-commercial (cc-by-nc-4.0) although the
model is MIT and `CLEAR`; one states no licence; four aren't publicly fetchable (`stub`).
Report that as "declares non-commercial training data: review", not as a blocked model.
No rows means the cards name no training data: say "not disclosed".
`license_name`, `license_link` and `gated` are null in snapshot v1.1.0, and each licence there
is only the first one the dataset's card listed, so check the live card before relying on it.
In stores built after v1.1.0, `m.data_flags` and `m.data_disclosure` hold the summary; the
meaning of each flag is in [the schema](schema.md#training-data-licences).
