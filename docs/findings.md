# Findings: speech recognition coverage in Uganda, Kenya and Tanzania

Snapshot: Hugging Face Hub metadata fetched in early December 2026 (`data/raw/hf.jsonl`),
Glottolog v5.4 (`data/SOURCES.md`). Task: automatic speech recognition (`--task asr`).
Every number below comes from the committed store and the command shown with it.

## Summary

1. **Model listings overstate usable coverage six- to nine-fold.** 87% of the languages
   Glottolog lists for Uganda appear on at least one ASR model card. Only 12% have a
   targeted model whose whole licence chain clears commercial use. Kenya: 77% vs 13%.
   Tanzania: 59% vs 6%.
2. **About half of all languages are served only by models broader than the threshold**
   (by default, models listing more than 100 languages). This holds in all three countries
   at every threshold tested.
3. **A model's own licence isn't enough.** 714 models in the snapshot declare a licence that
   allows commercial use but either inherit a restriction (76) or can't be verified (638)
   through their base-model chains.
4. **Most of Uganda's gap is fixable metadata.** Nine Ugandan languages are `INCOMPLETE`:
   targeted models exist, but none has a verifiable chain. All nine trace back to three
   Sunbird models whose chains end in a missing or unlicensed base model.
5. **The family tree points to realistic transfer sources**, but fewer once licences
   count. 30 of Uganda's 40 languages without a targeted model have a resourced relative
   within distance 6. Requiring commercially clear models, 53 languages are gaps and only
   25 have a clear source within that distance.

## Method

**Languages.** All Glottolog languages (`level = language`) assigned to the country,
including extinct and cross-border languages. For speech tasks, sign languages are left out.

**Models.** Every Hugging Face model whose card or tags list the language, mapped from
ISO 639-1/639-3 tags to Glottolog. Umbrella codes with no single Glottolog language
(e.g. Luhya `luy`, Kalenjin `kln`) aren't mapped, which undercounts rather than overcounts.

**Targeted vs broad.** A model is *dedicated* if its card lists ≤ 10 languages, *regional*
if it lists ≤ 100 (default `--max-langs`), and *broad* above that. Dedicated and regional
models are *targeted*. Language counts on real cards cluster into 1–6, ~50 (a 50-language
African ASR model) and 129+ (MMS cards, 1,648-language Omnilingual ASR checkpoints), so
the default sits in a natural gap.

**Licence chain.** Each model's `base_verdict` walks its full `DERIVED_FROM` chain with no
depth limit: `BLOCKED` if any link is non-commercial or a base model forbids derivatives,
`INCOMPLETE` if any link has an unknown licence or couldn't be fetched, otherwise `CLEAR`.
Training-data licences are reported by `lineage` but don't affect coverage.

**Statuses.** `COVERED` (≥ 1 targeted model with a `CLEAR` chain), `INCOMPLETE` (targeted
models exist, none `CLEAR`, at least one `INCOMPLETE`), `NON_COMMERCIAL_ONLY` (all targeted
models `BLOCKED`), `MULTILINGUAL_ONLY` (only broad models), `DATA_ONLY`, `NOTHING`.

## 1. Listings vs usable coverage

| Country | Languages | Listed by ≥ 1 model | `COVERED` | Ratio |
|---|---|---|---|---|
| Uganda | 60 | 52 (87%) | 7 (12%) | 7.4× |
| Kenya | 82 | 63 (77%) | 11 (13%) | 5.7× |
| Tanzania | 142 | 84 (59%) | 9 (6%) | 9.3× |

`atlas summary --thresholds 100`

Uganda's covered languages are Swahili, Ganda, Kinyarwanda, Nyankole, Acoli, Soga and
Adhola. Adhola rests on a single commercially clear model.

## 2. Sensitivity to the threshold

`atlas summary` (thresholds 10, 50, 100, 200):

| Country | Threshold | Covered | Incomplete | Non-commercial only | Multilingual only | Data only | Nothing |
|---|---|---|---|---|---|---|---|
| Uganda | 10 | 7 | 2 | 10 | 33 | 0 | 8 |
| Uganda | 50 | 7 | 9 | 4 | 32 | 0 | 8 |
| Uganda | 100 | 7 | 9 | 4 | 32 | 0 | 8 |
| Uganda | 200 | 7 | 9 | 5 | 31 | 0 | 8 |
| Kenya | 10 | 10 | 1 | 2 | 50 | 1 | 18 |
| Kenya | 50 | 11 | 2 | 2 | 48 | 1 | 18 |
| Kenya | 100 | 11 | 2 | 2 | 48 | 1 | 18 |
| Kenya | 200 | 11 | 2 | 2 | 48 | 1 | 18 |
| Tanzania | 10 | 8 | 0 | 1 | 75 | 17 | 41 |
| Tanzania | 50 | 9 | 0 | 1 | 74 | 17 | 41 |
| Tanzania | 100 | 9 | 0 | 1 | 74 | 17 | 41 |
| Tanzania | 200 | 9 | 0 | 2 | 73 | 17 | 41 |

- **Covered counts barely move** (Uganda 7 at every threshold; Kenya 10–11; Tanzania 8–9).
- Between 10 and 50, seven Ugandan languages gain a targeted model, all from
  `Sunbird/SunflowerASR-51-african-languages` (50 languages): six move from
  `NON_COMMERCIAL_ONLY` and one (Masaaba) from `MULTILINGUAL_ONLY`. They move to
  `INCOMPLETE`, not `COVERED`, because that model's chain can't be verified (section 4).
- Between 100 and 200, one language moves: Rundi. Its extra models are MMS-family cards
  (129 languages) and speech-translation cards (195 languages), all non-commercial.
- The share served only by models broader than the threshold stays at 52–55% (Uganda),
  59–61% (Kenya) and 51–53% (Tanzania). **Finding 2 doesn't depend on the threshold.**

## 3. Licence inheritance across the snapshot

All non-stub models in the snapshot, by their own declared licence and their base-chain
verdict:

| Own licence allows commercial use | Chain `CLEAR` | Chain `INCOMPLETE` | Chain `BLOCKED` |
|---|---|---|---|
| yes | 11,746 | 638 | 76 |
| no | — | — | 1,309 |
| unknown | — | 3,004 | 36 |

```text
atlas query "MATCH (m:Model)-[:LICENSED_AS]->(l:License) WHERE m.stub = false
  RETURN l.commercial AS own_licence_commercial, m.base_verdict AS chain_verdict,
  count(*) AS models ORDER BY own_licence_commercial, chain_verdict"
```

714 of 12,460 models (5.7%) that declare a commercial-use licence either inherit a
restriction or can't be verified. A coverage count based on the models' own licences
would include all of them.

Examples (`atlas lineage <model>`):

| Model | Own licence | Chain | Why |
|---|---|---|---|
| `Sunbird/asr-mms-salt` | CC-BY-NC-4.0 | BLOCKED | Base `facebook/mms-1b-all` is CC-BY-NC-4.0 |
| `Sunbird/asr-whisper-large-v3-salt` | MIT | INCOMPLETE | Base `jq/whisper-large-v3-salt-plus-xog-myx-kin-swa` declares no licence |
| `Sunbird/SunflowerASR-51-african-languages` | Apache-2.0 | INCOMPLETE | Base `huwenjie333/whisper-v3-ft-af51-0903` couldn't be fetched (private, gated or deleted) |

## 4. Uganda's `INCOMPLETE` languages

`atlas gaps --country UG --task asr`

| Languages | Targeted models with an unverifiable chain |
|---|---|
| Masaaba, Amba, Ruuli, Lendu, Konzo, Tooro, Chiga | `Sunbird/SunflowerASR-51-african-languages` (only) |
| Lugbara, Teso | the above, `Sunbird/asr-whisper-large-v3-salt`, and `Sunbird/asr-whisper-large-v2-salt` (no licence on its card) |

All nine depend on three models from one publisher, and the cause in each case is missing
metadata, not a restrictive licence. If those chains were published with licences that
allow commercial use, Uganda's `COVERED` count would rise from 7 to 16. That conditional is
the point: the gap between 7 and 16 is a documentation gap, and the graph shows exactly
which links close it.

## 5. Fragility

Coverage counts hide how few sources stand behind a language:

| Pattern | Languages (Uganda, default threshold) |
|---|---|
| One commercially clear model | Adhola |
| One targeted publisher | Adhola, Masaaba, Lugbara, Teso, Kenyi, Kuku, Bukusu, Nubi |
| Many models, one publisher | Nubi: 17 targeted models, all from one researcher's fine-tuning sweep, all non-commercial |

## 6. Transfer candidates

`atlas transfer --country UG --task asr` ranks each language without a targeted model by its
nearest relative that has one. 30 of 40 such languages have a relative within distance 6.
Examples that match established classification:

| Language | Nearest resourced relative | Distance |
|---|---|---|
| Aringa | Lugbara | 2 |
| Bari | Kuku | 2 |
| Nyoro | Tooro | 2 |
| Nande | Konzo | 2 |
| Lango, Kumam | Acoli | 3 |
| Karamojong | Teso | 3 |
| Rundi | Kinyarwanda | 3 |
| Gwere | Ganda | 4 |

`--commercial` asks a stricter question: which languages lack a commercially clear
targeted model, and which relatives have one? 53 languages are gaps under that rule, and
only 25 have a clear source within distance 6. The answers change accordingly:

| Language | Any targeted source | Commercially clear source |
|---|---|---|
| Bari | Kuku (2) | none within 6 |
| Karamojong | Teso (3) | none within 6 |
| Teso | (has targeted models) | Masai (6) |
| Tooro | (has targeted models) | Nyankole (4) |
| Nubi | (has targeted models) | Sudanese Arabic (2) |

Distance counts edges through the nearest common ancestor. Glottolog's tree depth varies by
family, so distances compare within a family, not across families. Some suggestions need
expert review (e.g. Gungu → Logooli).

## Limitations

- **Existence, not quality.** The atlas records that a model exists, not how well it
  performs. A `COVERED` language may still have a poor model.
- **Self-reported metadata.** Language, task and licence tags on Hugging Face are written
  by authors and are sometimes wrong or missing. `INCOMPLETE` means "can't be verified from
  public metadata", not "unusable".
- **Licences are screened, not interpreted.** This is a triage aid, not legal advice.
  Training-data licences don't affect coverage.
- **Who is counted.** Country lists include extinct and cross-border languages. Uganda's
  `NOTHING` group includes one extinct, one nearly extinct and one moribund language.
- **Unmapped codes.** Umbrella codes such as Luhya (`luy`), Kalenjin (`kln`) and Oromo
  (`orm`) don't resolve to a single Glottolog language, and dialect-level languoids (e.g.
  Thur, listed under Labwor) aren't treated as languages. Both cause undercounting.
- **Snapshot.** Hugging Face changes daily. `data/SOURCES.md` says how to refresh it.
