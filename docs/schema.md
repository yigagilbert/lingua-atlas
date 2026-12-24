# Graph schema

Give this file to an agent that queries the atlas over MCP.

## Nodes

| Label | Key | Properties |
|---|---|---|
| `Languoid` | `glottocode` | `name` (Glottolog primary name), `level` (`family` / `language` / `dialect`), `iso` (ISO 639-3), `macroarea`, `lat`, `lon`, `endangerment`, `family` (top-level family glottocode; the node itself if top-level), `description_level`, `speakers_total`, `speakers_source` |
| `Language` | | extra label on every `Languoid` with `level = 'language'` |
| `Country` | `code` (ISO 3166 alpha-2) | `name` |
| `Model` | `id` (Hugging Face repo id) | `url`, `downloads`, `likes`, `last_modified`, `stub`, `language_count`, `base_verdict`, `chain_issue`, `chain_issue_at`, `data_disclosure`, `data_flags`, `unresolvable_refs`, declared terms (see below) |
| `Dataset` | `id` (Hugging Face repo id, or the name a model card gave) | `url`, `downloads`, `likes`, `last_modified`, `stub`, `language_count`, `source` (`'model-index'` on stubs created from evaluation results), `caveat`, `caveat_note`, `caveat_source`, `caveat_checked` (curated; see below), `source_datasets`, declared terms (see below) |
| `Task` | `name` | e.g. `asr`, `tts`, `mt`, `speech-to-speech`, `language-modelling` |
| `License` | `id` | `commercial` (true / false / null), `derivatives` (true / false / null), `family` (`permissive`, `copyleft`, `no-derivatives`, `restricted-use`, `non-commercial`, `unknown`, `mixed`) |

`level = 'family'` covers every grouping node in Glottolog, top-level families and subgroups
alike.

### Computed properties

- **`stub`**: `true` when the node was referenced (as a base model, training set or
  evaluation dataset) but its own metadata wasn't fetched. A stub has no licence; treat it
  as unknown. Evaluation-dataset stubs (`source = 'model-index'`) keep the dataset as the
  card named it; when that isn't a repo ID (e.g. "Kenyan Swahili held-out test set") the
  stub has no `url`.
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
  model isn't publicly fetchable: deleted, renamed or private) or `unknown-licence` (none
  stated, not recognised, or several that disagree). A
  blocking issue anywhere in the chain is reported before a nearer unverifiable one.
  Missing when the verdict is `CLEAR`.

- **`data_disclosure`** and **`data_flags`** (fetched models only): what the cards say about
  training data; see [Training-data licences](#training-data-licences).
- **`description_level`** (Languoids): Glottolog's most extensive description (`med`), one
  of `long_grammar`, `grammar`, `grammar_sketch`, `phonology_or_text`, `wordlist_or_less`.
  Missing when Glottolog has no value.
- **`speakers_total`** and **`speakers_source`** (`Language` only): LinguaMeta's total speaker
  population and `'LinguaMeta'`. Set only on languages matched to a LinguaMeta record
  (glottocode first, then ISO 639-3). `speakers_total` can be null when LinguaMeta has
  per-country figures but no total.
- **`speakers`** on `SPOKEN_IN` edges: LinguaMeta's figure for that language in that
  country, or missing. LinguaMeta never adds `SPOKEN_IN` edges; Glottolog decides which
  languages a country has.

Speaker figures are rounded by order of magnitude by the source, come from mixed sources
(CLDR, Wikipedia, Google Research), may include second-language speakers, and are missing
for many languages. Sum `r.speakers` only over languages that have one and report how many
don't; never substitute `speakers_total` for a missing country figure.

All Hugging Face data is fetched without authentication: the store holds only public
metadata.

### Declared licence terms

Copied from the card or the API as declared, on models and datasets alike:

| Property | Meaning |
|---|---|
| `declared_licenses` | every licence ID on the card, in its order; `[]` when it states none |
| `license_name`, `license_link`, `license_details` | custom terms, as written; the link may be a path inside the repo |
| `gated` | `no`, `auto` or `manual`: whether access needs accepting terms or approval |
| `revision` | commit the metadata was read from |
| `source_datasets` (datasets) | what the card says the dataset was built from, e.g. `extended\|squad` |

A card can list several licences without saying whether they are alternatives or cover
different parts. The artifact still has one `LICENSED_AS` edge, to a `License` whose `id`
lists them all, sorted (`cc-by-4.0 + cc-by-nc-4.0`). Its `commercial` and `derivatives` are
set only when all of them agree on both; otherwise they are null, never the first one's.

These properties are new in snapshot v1.2.0. In v1.1.0 each licence is only the first one the card
listed.

A repo renamed on Hugging Face is stored under its current name, and cards that use the old name
are linked to it. Before v1.2.0 the old name became a stub, so it looked unavailable.

### Training-data licences

Whether a dataset's licence binds the models trained on it is legally unsettled, so training
data never affects `base_verdict` and there is no combined "final" licence. Two properties,
computed at build time over the model's whole `DERIVED_FROM` chain, say what to check:

- **`data_disclosure`**: `none_declared`, `some_links_declare` or `every_link_declares`,
  by how many links of the chain name at least one training dataset. A link that wasn't
  fetched, or names only local files or URLs (`unresolvable_refs`), doesn't count as
  declaring; nor does a quantised copy that doesn't repeat its base's list. Even
  `every_link_declares` doesn't mean the lists are complete.
- **`data_flags`**: a list of reasons to look closer, possibly empty:

| Flag | A declared dataset... |
|---|---|
| `non_commercial_data` | has a non-commercial licence, alone or among several |
| `no_derivatives_data` | has a no-derivatives licence |
| `share_alike_data` | has a share-alike or copyleft licence |
| `custom_terms` | is `other` (terms only in the card or a file) or has a `restricted-use` licence |
| `unknown_licence` | states no licence, or one the atlas doesn't recognise |
| `dataset_unavailable` | isn't publicly fetchable, so its licence is unseen |
| `undisclosed_data` | (about the chain) at least one link declares no training data |

A flag is a prompt for review, not a finding of a breach, and an empty list means nothing was
found in the declared data, not that the model is cleared. Both properties are missing on
stubs, and in stores before v1.2.0; `atlas lineage` computes them
for any store and lists the dataset behind each flag.

### Curated dataset caveats

`data/curation/dataset_caveats.tsv` (columns `dataset_id`, `caveat`, `note`, `source_url`,
`checked`) is curated by the author: each row cites a public page and the date it was
checked. `atlas build ... --caveats <tsv>` copies each row onto its Dataset as `caveat`,
`caveat_note`, `caveat_source` and `caveat_checked`; the build reports how many rows matched
and fails if any row names a dataset that isn't in the store. The properties are missing on
every other dataset. Codes:

- `rehosted_restricted`: a re-upload whose licence label drops the original's terms (e.g.
  the original's terms forbid re-hosting it).
- `not_training_data`: the repository holds evaluation outputs, not training data.

**Caveats on one language of a dataset.** `data/curation/dataset_language_caveats.tsv` (columns
`dataset_id`, `language_iso`, `tasks`, `caveat`, `note`, `source_url`, `checked`) records what is
wrong for one language only. `atlas build ... --language-caveats <tsv>` sets `caveat`,
`caveat_tasks` (a list), `caveat_note`, `caveat_source` and `caveat_checked` on that dataset's
`COVERS` edge, and fails if the store doesn't link the dataset to the language and to every task
named. It counts as a caveat only for that language and those tasks. The only code is
`text_only`: the dataset has text but no speech in that language. Stores before v1.2.0
don't have these properties.

A caveat never changes a licence, a status or `commercial_datasets`. `atlas ready` adds two
columns: `dataset_caveats` (the counted commercial datasets that carry a caveat, as
`id: caveat`) and `verified_commercial_datasets` (the commercial datasets with none).
`summary` adds `ready_verified`: data-ready languages with at least one verified commercial
dataset.

## Relationships

| Pattern | Meaning |
|---|---|
| `(:Languoid)-[:CHILD_OF]->(:Languoid)` | parent in the Glottolog classification |
| `(:Languoid)-[:SPOKEN_IN {speakers}]->(:Country)` | Glottolog country assignment; `speakers` from LinguaMeta when available |
| `(:Model\|Dataset)-[:COVERS {caveat, caveat_tasks, caveat_note, caveat_source, caveat_checked}]->(:Language)` | language tags declared on Hugging Face; the caveat properties are curated, on a few dataset edges only |
| `(:Model\|Dataset)-[:FOR_TASK]->(:Task)` | pipeline tag or task category |
| `(:Model\|Dataset)-[:LICENSED_AS]->(:License)` | declared licence (exactly one edge per fetched artifact, also when the card lists several) |
| `(:Model)-[:DERIVED_FROM {how}]->(:Model)` | base model; `how` is `finetune`, `adapter`, `quantized`, `merge` or `base` |
| `(:Model)-[:TRAINED_ON]->(:Dataset)` | training data the card declares; may be incomplete |
| `(:Model)-[:REPORTS {metric, value, value_fraction, scale, split, config, language_iso, training_split, shared_language_count, dataset_language_iso, raw_metric, metric_name, dataset_name, task_type, verified, source}]->(:Dataset)` | an evaluation result from the model card's `model-index` (one edge per reported metric); `source = 'model-card'` |

### Language tags

Hugging Face keeps language codes in the same list as every other tag, so `rag` can mean
Logooli or retrieval-augmented generation. `COVERS` follows these rules:

1. The card's `language` field and explicit `language:` tags decide.
2. Only when a repo has neither are bare two- or three-letter tags used, and never ones the
   author typed into the card's free-form `tags`, nor library and architecture names
   (`rag`, `led`, `vit` and similar).
3. In WAXAL and repos trained on it, `mas` is read as Masaaba (`myx`) and `sog` as Soga
   (`xog`). WAXAL uses the codes of Maasai and Sogdian for them; its card says so for `sog`.

Rejected tags are kept in `data/raw/hf.jsonl` as `ignored_language_tags`.

### Task tags

`COVERS` and `FOR_TASK` are separate edges, so an artifact is credited with every task in every
language on its card. No edge says which task applies to which language. `Sunbird/salt`, for example,
is linked to `asr` and to Tooro but has only Tooro text. Known cases are curated as language caveats (above).

`FOR_TASK` follows the task the publisher chose, with one exception, made by hand in
`TASK_CORRECTIONS` ([`src/huggingface.rs`](../src/huggingface.rs)). `UBC-NLP/Simba-SLID-49` is tagged as speech
recognition, but its card gives its task as spoken language identification, and its config is a
`HubertForSequenceClassification` whose outputs are 49 language labels. The store records it as
`audio-classification`. `data/raw/hf.jsonl` keeps the publisher's tag; the correction is
applied when the store is built. Other wrong task tags may remain.

### Evaluation results (`REPORTS`)

Loaded only when the store is built with `--evals`. Every result is **self-reported** by the
model's author (`verified` is Hugging Face's flag and is almost always false); nothing in the
atlas re-runs or checks it.

- **`metric`**: `wer` or `cer` when the card's metric type is `wer`/`cer` (any case) or
  spelled out ("word error rate"); otherwise the type lower-cased. `raw_metric` is the type
  exactly as written; `metric_name` is the card's display name.
- **`value`**: the number as written. A string such as `"13.72%"` is read as 13.72.
- **`scale`**: `percent`, `fraction` or `unknown`, decided per result from evidence in that
  result only: `percent` if the value was written with `%`, the metric's type or name
  contains `%`, or the value is from 2 to 1,000 (a fraction of 2 or more would mean two or
  more errors per reference word); `fraction` if the type or name says "fraction";
  otherwise `unknown`. A value below 2 without such a marker is `unknown`: 0.2 may be a
  fraction or 0.2 %. So is anything above 1,000: some cards use 99999999999999 as a
  placeholder. Metrics other than WER and CER are always `unknown`.
- **`value_fraction`**: `value / 100` for `percent`, `value` for `fraction`, null for
  `unknown`. Values are never rescaled otherwise. Compare `value_fraction`, not `value`.
- **`config`**: the dataset config the card gave (`dataset.config`, or `dataset.args` when
  there is no config, as older cards do).
- **`language_iso`**: the language of `config` when it parses as a language code
  (`lg`, `sw`, `lug_asr`, via the same code mapping as language tags) and names a `Language`
  in the store; null otherwise. Some cards pack both fields into one string
  ("config: hi, split: test"); then the `config:` part is used. Never inferred from the
  dataset name.
- **`split`**: as written.
- **`training_split`**: true when the split starts with "train", ignoring case ("train",
  "training", "train (held-out)", "train[:10%]"), or, with no split, when a packed config
  says "split: train...". Such results are kept and shown, but never count as evidence.
- **`shared_language_count`** and **`dataset_language_iso`** (computed at build time, only
  for results with no `language_iso` on a fetched, non-stub dataset): how many languages
  both the model and the dataset `COVER`, and that language's ISO code when there is
  exactly one (null otherwise).
- Datasets are matched by repo ID, exactly, or ignoring case when that picks out one
  dataset already in the store. Old canonical names such as `common_voice` are not mapped to
  `mozilla-foundation/...` repos.

**`evaluated_clear`** (a GAPS column, no effect on the status): the number of targeted
(`language_count <= $max_langs`) models with `base_verdict = 'CLEAR'` that cover the
language for the task and have at least one `REPORTS` edge with `metric` `wer` or `cer`,
not on a training split (`training_split = false`), that is for the language. A result is
for language L only if:

1. its `language_iso` equals L's `iso`, or
2. it has no `language_iso`, its dataset is a fetched (non-stub) `Dataset` that `COVERS`
   L in the store, and L is the only language that both the model and the dataset `COVER`
   (`dataset_language_iso = L.iso`).

Nothing else counts: not a result whose config names another language, not one on a stub
dataset with no language config (e.g. a local test set), not one on a dataset that doesn't
list L (e.g. LibriSpeech for a Kinyarwanda model), and not one with no config on a
dataset that shares several languages with the model (e.g. FLEURS for a model listing two
of its languages). `atlas evals` labels the last kind `attributed_by = 'language ambiguous'`
and the others `'language unknown'`; both are shown and never counted. Rule 2 still trusts
the card's and the dataset's language lists. The scale doesn't matter for the count. `summary`'s `covered_evaluated` is the number of COVERED languages
with `evaluated_clear > 0`.

## Query rules for agents

- Commercial use: use `m.base_verdict = 'CLEAR'`, not the model's own licence. To explain a
  non-CLEAR verdict, return `m.chain_issue` and `m.chain_issue_at`.
- Training data: report `m.data_flags` and `m.data_disclosure` next to `base_verdict`, never
  as part of it. Say "not disclosed", not "none", when nothing is declared.
- Tree distance between two languages: `shortestPath((a)-[:CHILD_OF*..60]-(b))`, filtered
  first by `a.family = b.family`.
- Sign languages are under family `sign1238`; leave them out of speech-task counts.
- Never treat `commercial IS NULL` or `stub = true` as permitted. Report it as INCOMPLETE.
- Hugging Face language tags are self-reported by authors. Say so when it matters.
- Data-ready: a language with no targeted `CLEAR` model but a targeted dataset
  (`d.language_count <= 100`) whose `License.commercial = true`. A null licence is never
  commercial. When recommending a dataset, state its `caveat` if it has one; a caveated
  dataset doesn't count as verified commercial data.
- Highest-leverage fix (`atlas leverage`): targeted `INCOMPLETE`/`BLOCKED` models covering
  the country's languages, grouped by `chain_issue_at`. A model adds languages only when
  that link is the only issue in its chain; a language counts only if no `CLEAR` targeted
  model covers it yet. It assumes the fixed link's own unseen chain is clean.
- Evaluation results are self-reported and measured on different datasets, splits and text
  normalisations: don't rank models across rows, compare values only within one dataset,
  split, metric and scale, and never read a missing result as a bad model.

## Content digest

`atlas digest` prints a SHA-256 over a canonical export of the store: one line per node
(sorted labels, properties as a key-sorted map) and per relationship (type, start and end
node by key property, properties), sorted bytewise. Integers are written in decimal, floats
in shortest round-trip scientific form (`4.159e1`), strings JSON-escaped. Two builds from
the same inputs give the same digest; their `.rl` files differ byte for byte because of
Relate's storage layout.
