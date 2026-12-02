# Findings: speech recognition coverage in Uganda, Kenya and Tanzania

Snapshot: Hugging Face Hub metadata fetched in early December 2026 (`data/raw/hf.jsonl`),
Glottolog CLDF (`data/atlas.rl`). Task: automatic speech recognition (`--task asr`).
Every number below can be reproduced with the command shown next to it.

## Summary

1. **Raw model counts overstate coverage by a factor of 3 to 10.** 85% of the languages
   Glottolog lists for Uganda appear on at least one ASR model card. Only 26% have a
   targeted model that can be used commercially. In Tanzania the gap is 59% vs 6%.
2. **About half of all languages are served only by models built for 1,000+ languages.**
   This holds in all three countries and at every threshold tested.
3. **Where coverage exists, it is fragile.** Half of Uganda's covered languages rely on a
   single commercially usable targeted model; four rely on a single publisher.
4. **Licences don't survive inheritance.** A model published under a permissive licence
   can sit on a non-commercial base; the graph makes that visible in one query.
5. **The family tree points to realistic transfer sources** for most uncovered languages,
   usually within two or three steps.

## Method

**Languages.** All Glottolog languages (`level = language`) assigned to the country.
This includes extinct and cross-border languages; both are reported, not filtered.

**Models.** Every Hugging Face model whose card or tags list the language, mapped from
ISO 639-1/639-3 tags to Glottolog. Umbrella codes with no single Glottolog language
(e.g. Luhya `luy`, Kalenjin `kln`) are not mapped, which undercounts rather than overcounts.

**Targeted vs broad.** A model is *dedicated* if its card lists ≤ 10 languages, *regional*
if it lists ≤ 100 (default `--max-langs`), and *broad* above that. Dedicated and regional
models are *targeted* and count as coverage. Language counts on real cards cluster into
1–6, ~50 (e.g. a 50-language African ASR model) and 129+ (MMS cards, 1,648-language
Omnilingual ASR checkpoints), so the default sits in a natural gap.

**Statuses.** `COVERED` (≥ 1 targeted, commercially usable model), `NON_COMMERCIAL_ONLY`,
`INCOMPLETE` (licence unknown), `MULTILINGUAL_ONLY` (only broad models),
`DATA_ONLY`, `NOTHING`.

## 1. Raw counts vs targeted coverage

| Country | Languages | Listed by ≥ 1 model | Targeted + commercial (`COVERED`) |
|---|---|---|---|
| Uganda | 61 | 52 (85%) | 16 (26%) |
| Kenya | 84 | 63 (75%) | 13 (15%) |
| Tanzania | 143 | 84 (59%) | 9 (6%) |

`atlas gaps --country UG --task asr` (and `KE`, `TZ`).

## 2. Sensitivity to the threshold

Status counts at four values of `--max-langs`:

| Country | Threshold | Covered | Non-commercial only | Multilingual only | Data only | Nothing |
|---|---|---|---|---|---|---|
| Uganda | 10 | 9 | 10 | 33 | 0 | 9 |
| Uganda | 50 | 16 | 4 | 32 | 0 | 9 |
| Uganda | 100 | 16 | 4 | 32 | 0 | 9 |
| Uganda | 200 | 16 | 5 | 31 | 0 | 9 |
| Kenya | 10 | 11 | 2 | 50 | 2 | 19 |
| Kenya | 50 | 13 | 2 | 48 | 2 | 19 |
| Kenya | 200 | 13 | 2 | 48 | 2 | 19 |
| Tanzania | 10 | 8 | 1 | 75 | 17 | 42 |
| Tanzania | 50 | 9 | 1 | 74 | 17 | 42 |
| Tanzania | 200 | 9 | 2 | 73 | 17 | 42 |

For Kenya and Tanzania, 50 and 200 bracket the default of 100. Kenya's counts are identical
at both; Tanzania's differ by one language (Rundi).

- Between 10 and 50, seven Ugandan languages move from `NON_COMMERCIAL_ONLY` to `COVERED`.
  All seven come from one regional model (`Sunbird/SunflowerASR-51-african-languages`).
- Between 50 and 200, one language moves: Rundi. Its extra models are MMS-family cards
  (129 languages) and speech-translation cards (195 languages), all non-commercial.
- The share of languages served only by broad models stays at 51–54% (Uganda),
  57–60% (Kenya) and 51–52% (Tanzania) across all thresholds. **Finding 2 doesn't depend
  on the choice of threshold.**

## 3. Fragile coverage

Of Uganda's 16 covered languages (`--max-langs 100`):

| Fragility | Languages |
|---|---|
| One publisher | Adhola, Masaaba, Lugbara, Teso |
| One commercially usable targeted model | Adhola, Masaaba, Amba, Ruuli, Lendu, Konzo, Tooro, Chiga |
| Four or more publishers | Acoli (4), Nyankole (9), Kinyarwanda (33), Ganda (45), Swahili (482) |

Model counts alone would hide this. Nubi has 17 targeted models, all from one researcher's
fine-tuning sweep, all non-commercial: 17 models, 1 publisher.

## 4. Licence inheritance

`atlas lineage <model>` follows `DERIVED_FROM` and `TRAINED_ON` edges and returns a
verdict.

| Model | Own licence | Verdict | Why |
|---|---|---|---|
| `Sunbird/asr-mms-salt` | CC-BY-NC-4.0 | BLOCKED | Base `facebook/mms-1b-all` is CC-BY-NC-4.0 |
| `Sunbird/asr-whisper-large-v3-salt` | MIT | INCOMPLETE | Base `jq/whisper-large-v3-salt-plus-xog-myx-kin-swa` declares no licence |

The second case is the useful one: the model itself is MIT and its training data
(`Sunbird/salt`, CC-BY-SA-4.0) is commercially usable, but a licence check can't be
completed because an intermediate checkpoint declares nothing.

## 5. Transfer candidates

`atlas transfer --country UG --task asr` ranks each uncovered language by its nearest
relative in the Glottolog tree that has a targeted model. Examples that match established
classification:

| Uncovered language | Nearest resourced relative | Tree distance |
|---|---|---|
| Aringa | Lugbara | 2 |
| Bari | Kuku | 2 |
| Nyoro | Tooro | 2 |
| Nande | Konzo | 2 |
| Lango | Acoli | 3 |
| Kumam | Acoli | 3 |
| Karamojong | Teso | 3 |
| Rundi | Kinyarwanda | 3 |
| Gwere | Ganda | 4 |

Distance counts edges through the nearest common ancestor. Glottolog's tree depth varies
by family, so distances are comparable within a family but not across families.
Some suggestions need expert review (e.g. Gungu → Logooli at distance 3).

## Limitations

- **Existence, not quality.** The atlas records that a model exists, not how well it
  performs. A `COVERED` language may still have a poor model.
- **Self-reported metadata.** Language, task and licence tags on Hugging Face are written
  by authors and are sometimes wrong or missing.
- **Country lists include extinct and cross-border languages.** Uganda's `NOTHING` group
  includes one extinct, one nearly extinct and one moribund language; Kenya's includes
  several extinct ones. They are reported, not filtered.
- **Unmapped umbrella codes.** Codes such as Luhya (`luy`), Kalenjin (`kln`) and Oromo
  (`orm`) don't resolve to a single Glottolog language, and dialect-level languoids (e.g.
  Thur, listed under Labwor) aren't loaded by default. Both cause undercounting.
- **Snapshot.** Hugging Face changes daily; re-run `fetch-hf` to update.
