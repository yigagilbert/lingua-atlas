# Findings: speech recognition coverage in Uganda, Kenya and Tanzania

All figures refer to snapshot v1.2.0 (digest `bdb0f3b1e743…`), data fetched 23–24 December 2026.

**Changed since v1.1.0.** No language in Uganda, Kenya or Tanzania changes status, and the same 24
country-language pairs are data-ready. The totals for the whole snapshot change a lot, for three reasons:

- **Missing Arabic models.** v1.1.0 stopped at 5,000 results per language tag, which cut off
  Arabic without saying so. With the limit raised, the snapshot has 22,252 models (12,041 before) and
  8,236 datasets (7,463).
- **Renamed repos.** A base model or dataset that a card names by its old Hugging Face name was
  treated as unavailable. It is now linked to its current name. In this snapshot that moved 61 models
  from `INCOMPLETE` to `CLEAR` and one to `BLOCKED`; v1.1.0 has the same error.
- **Licences.** v1.1.0 kept only the first licence a card listed. All are now kept, more
  licence names are recognised, and declared training data is flagged for review (section 3).

The store now also includes the correction that `Sunbird/salt` has no Tooro speech (section 8).

**Changed in v1.1.0, since v1.0.0.** Two language-labelling errors and one wrong task tag were
fixed, and the data refetched.
Logooli is no longer `COVERED` in Kenya and Tanzania: its code, `rag`, is also the tag for
retrieval-augmented generation, and 2,239 of v1.0.0's 16,809 models were wrongly given to it
(119 of 22,252 now). Masaaba is now `COVERED`: models trained on the WAXAL corpus label it
`mas`, the code for Maasai. Taita is no longer `COVERED` in Kenya and Tanzania: its only
targeted model, `UBC-NLP/Simba-SLID-49`, is tagged as speech recognition but identifies which
language is spoken. The rules are in [`docs/schema.md`](schema.md#language-tags).

Snapshot: Hugging Face Hub metadata fetched 23–24 December 2026 (`data/raw/hf.jsonl`),
Glottolog v5.4, LinguaMeta speaker figures at commit `452a21a` (`data/SOURCES.md`).
Task: automatic speech recognition (`--task asr`).
Every number below comes from the committed store and the command shown with it, except where
section 8 leaves out a wrong dataset link by hand.

## Summary

1. **Model listings overstate usable coverage six- to twelve-fold.** 87% of the languages
   Glottolog lists for Uganda appear on at least one ASR model card. Only 13% have a
   targeted model whose whole licence chain clears commercial use. Kenya: 77% vs 12%.
   Tanzania: 59% vs 5%. Most of the drop comes from leaving out broad models, not from
   licences (section 1).
2. **About half of all languages are served only by models broader than the threshold**
   (by default, models listing more than 100 languages). This holds in all three countries
   at every threshold tested.
3. **A model's own licence isn't enough.** 1,052 models in the snapshot declare a licence that
   allows commercial use but either inherit a restriction (108) or can't be verified (944)
   through their base-model chains. Among targeted ASR models only 61 of 2,681 (2.3%) do, yet
   across the three countries they are the only commercially licensed targeted models of 8
   of 25 languages (section 3).
4. **A fixable part of Uganda's gap is metadata.** Eight Ugandan languages are `INCOMPLETE`:
   targeted models exist, but none has a verifiable chain. All eight trace back to three
   Sunbird models whose chains end in a missing or unlicensed base model.
5. **The family tree gives transfer candidates, but fewer once licences count.** 29 of
   Uganda's 40 languages without a targeted model have a resourced relative within
   distance 6. Requiring commercially clear models, 52 languages are gaps and only
   26 have a clear source within that distance.
6. **The gaps include languages with millions of speakers.** Uganda's eight `INCOMPLETE`
   languages have at least 7.3 million speakers between them (LinguaMeta, where a Uganda
   figure exists: six of the eight). Tanzania's largest language without a commercially
   usable model, Sukuma, has 5.1 million; Kenya's, Gusii, 2.6 million. These are lower
   bounds for specific groups. Speaker figures are missing for 53% of Uganda's languages,
   41% of Kenya's and 33% of Tanzania's, and for Swahili everywhere, so no share of
   speakers covered is given.
7. **14 country-language pairs are data-ready without relying on one questionable
   upload** (4 in Uganda, 5 in Kenya, 5 in Tanzania): no commercially clear targeted model,
   but at least one commercially licensed targeted ASR dataset. They include Sukuma (5.1
   million in Tanzania), Gusii (2.6 million in Kenya), and Lugbara and Teso (1.7 million
   each in Uganda). Counting everything, 24 pairs qualify (13, 6, 5). The other 10 rest
   only on a Hugging Face re-upload of Mozilla Common Voice data labelled CC0-1.0, whose
   original terms forbid re-hosting; they are unverified. Of the 14, five (Bukusu, Logooli and
   Marachi) have only audio whose published columns include no transcripts (section 8).

8. **Few covered languages have a usable self-reported error rate.** 4 of Uganda's 8
   `COVERED` languages, 4 of Kenya's 10 and 5 of Tanzania's 7 have at least one
   commercially clear targeted model whose card reports a WER or CER that can be tied to
   the language (by its dataset config, or by a dataset whose only language in common with
   the model is this one), on a split that isn't a training split. Acoli, Soga, Masaaba and
   Adhola, all `COVERED` in Uganda, have none. Every result is self-reported and none is verified
   by Hugging Face (section 9).

## Method

**Languages.** All Glottolog languages (`level = language`) assigned to the country,
including extinct and cross-border languages. For speech tasks, sign languages are left out.

**Models.** Every Hugging Face model whose card or tags list the language, mapped from
ISO 639-1/639-3 tags to Glottolog. Umbrella codes with no single Glottolog language
(e.g. Luhya `luy`, Kalenjin `kln`) aren't mapped, which undercounts rather than overcounts.

**Targeted vs broad.** A model is *dedicated* if its card lists ≤ 10 languages, *regional*
if it lists ≤ 100 (default `--max-langs`), and *broad* above that. Dedicated and regional
models are *targeted*. On real cards, language counts
peak at 1, at 14 (mostly copies of Cohere Transcribe) and at 98–99; the broadest cluster is at
1,648. The 693 targeted models at 98–99 are mostly Whisper copies that list all of Whisper's languages, so at the default threshold they count as targeted for
Swahili and Somali. Country counts are the same at 50 and 100 (section 2), because every
language they cover also has narrower models.

**Licence chain.** Each model's `base_verdict` walks its full `DERIVED_FROM` chain with no
depth limit: `BLOCKED` if any link is non-commercial or a base model forbids derivatives,
`INCOMPLETE` if any link has an unknown licence or couldn't be fetched, otherwise `CLEAR`.
Training-data licences are reported as flags for review but don't affect coverage (section 3).

**Statuses.** `COVERED` (≥ 1 targeted model with a `CLEAR` chain), `INCOMPLETE` (targeted
models exist, none `CLEAR`, at least one `INCOMPLETE`), `NON_COMMERCIAL_ONLY` (all targeted
models `BLOCKED`), `MULTILINGUAL_ONLY` (only broad models), `DATA_ONLY`, `NOTHING`.

## Related work

**Language coverage inventories.** Joshi et al. (2020) relate languages' resources to
their representation in NLP and find that only a very small number of the world's 7,000+
languages are represented in language technologies. Ranathunga and de Silva (2022) probe the disparity using speaker
population and vitality categories, across data, research volume, multilingual platforms
and pre-trained models. Occhini et al. (2026) analyse AI resources for 6,003 languages and
report a widening gap. These studies count resources per language. Lingua Atlas measures
usable coverage: targeted rather than broad models, licence-clear through the whole
base-model chain, with publisher counts.

**Licences in the Hugging Face supply chain.** Stalnaker et al. (2025) study
documentation, supply chains and licensing across 760,460 models and 175,000 datasets.
Jewitt et al. (2025) find that 35.5% of model-to-application transitions drop restrictive
clauses by relicensing under permissive terms. Jewitt et al. (2026) name
*permissive-washing*: artifacts labelled free to use without the licence text, notices and
upstream attribution that make the label actionable, in 124,278 supply chains. Wang et al.
(2026) detect licence incompatibilities in LLM supply chains. Licence inheritance is
therefore established. Our addition is joining it to language coverage: to our knowledge,
prior work hasn't asked which languages lose usable coverage once inheritance is applied.
The Peacockery re-upload in section 8 shows the same pattern on the data side: a CC0-1.0
label on a copy whose source forbids re-hosting.

**Choosing transfer languages.** Dhasmana, Srivastava and Chiang (2026) rank donor
languages for low-resource ASR and find that effective donors are not always the closest
linguistic relatives. Prud'hommeaux et al. (2026) find, for endangered-language ASR, that
adding data from unrelated languages lowered error rates more than adding related-language
data. `transfer` therefore produces licence-filtered genealogical candidates: a baseline
for experiments, not a donor recommendation.

**Data sources.** Glottolog 5.4 (Hammarström et al., 2026) for languages, classification,
countries, endangerment and description level; LinguaMeta (Ritchie et al., 2024) for
speaker figures. The broadest models in the snapshot include Omnilingual ASR checkpoints
(Omnilingual ASR team, 2025), which cover over 1,600 languages.

### References

- Dhasmana, A., Srivastava, A. and Chiang, D. 2026. DonorRank: Donor Language Selection
  for Low-Resource Cross-Lingual Speech Recognition. arXiv:2608.11441.
- Hammarström, H., Forkel, R., Haspelmath, M. and Bank, S. 2026. Glottolog 5.4. Leipzig:
  Max Planck Institute for Evolutionary Anthropology. https://glottolog.org
- Jewitt, J., Li, H., Adams, B., Rajbahadur, G. K. and Hassan, A. E. 2025. From Hugging Face
  to GitHub: Tracing License Drift in the Open-Source AI Ecosystem. arXiv:2509.09873.
- Jewitt, J., Rajbahadur, G. K., Li, H., Adams, B. and Hassan, A. E. 2026. Permissive-Washing
  in the Open AI Supply Chain: A Large-Scale Audit of License Integrity. arXiv:2602.08816.
- Joshi, P., Santy, S., Budhiraja, A., Bali, K. and Choudhury, M. 2020. The State and Fate of
  Linguistic Diversity and Inclusion in the NLP World. In *Proceedings of ACL 2020*,
  pp. 6282–6293. https://aclanthology.org/2020.acl-main.560/
- Occhini, G., Tanaka-Ishii, K., Barford, A., et al. 2026. Artificial intelligence is
  creating a new global linguistic hierarchy. arXiv:2602.12018.
- Omnilingual ASR team (Keren, G., Kozhevnikov, A., Meng, Y., et al.). 2025. Omnilingual
  ASR: Open-Source Multilingual Speech Recognition for 1600+ Languages. arXiv:2511.09690.
- Prud'hommeaux, E., Scheppat, H., Hernandez, N. and Le Ferrand, E. 2026. A Family Affair:
  Counterintuitive transfer effects in ASR for endangered languages. In *Proceedings of
  EMNLP 2026*, pp. 28389–28397. https://aclanthology.org/2026.emnlp-main.1246/
- Ranathunga, S. and de Silva, N. 2022. Some Languages are More Equal than Others: Probing
  Deeper into the Linguistic Disparity in the NLP World. In *Proceedings of AACL-IJCNLP
  2022*, pp. 823–848. https://aclanthology.org/2022.aacl-main.62/
- Ritchie, S., van Esch, D., Okonkwo, U., Vashishth, S. and Drummond, E. 2024. LinguaMeta:
  Unified Metadata for Thousands of Languages. In *Proceedings of LREC-COLING 2024*,
  pp. 10530–10538. https://aclanthology.org/2024.lrec-main.921/
- Stalnaker, T., Wintersgill, N., Chaparro, O., Heymann, L. A., Di Penta, M., German, D. M.
  and Poshyvanyk, D. 2025. An Empirical Analysis of Machine Learning Model and Dataset
  Documentation, Supply Chain, and Licensing Challenges on Hugging Face. arXiv:2502.04484.
- Wang, B., Chen, Y., Shi, J., Li, M., Lyu, Y., Wu, Y., Lin, Y. and Yang, Z. 2026. Hidden
  Licensing Risks in the LLMware Ecosystem. arXiv:2602.10758.

## 1. Listings vs usable coverage

| Country | Languages | Listed by ≥ 1 model | `COVERED` | Ratio |
|---|---|---|---|---|
| Uganda | 60 | 52 (87%) | 8 (13%) | 6.5× |
| Kenya | 82 | 63 (77%) | 10 (12%) | 6.3× |
| Tanzania | 142 | 84 (59%) | 7 (5%) | 12.0× |

`atlas summary --thresholds 100`

Uganda's covered languages are Swahili, Ganda, Kinyarwanda, Nyankole, Acoli, Soga, Masaaba
and Adhola. Adhola rests on a single commercially clear model. Taita, spoken in Kenya
and Tanzania, isn't covered: only broad models list it.

Where languages drop out (threshold 100):

| Languages with at least one… | Uganda | Kenya | Tanzania |
|---|---|---|---|
| model listing them | 52 | 63 | 84 |
| model of any breadth with a `CLEAR` chain | 45 | 44 | 50 |
| targeted model | 20 | 13 | 8 |
| targeted model whose own licence allows commercial use | 16 | 11 | 7 |
| targeted model with a `CLEAR` chain (`COVERED`) | 8 | 10 | 7 |

## 2. Sensitivity to the threshold

`atlas summary` (thresholds 10, 50, 100, 200):

| Country | Threshold | Covered | Incomplete | Non-commercial only | Multilingual only | Data only | Nothing |
|---|---|---|---|---|---|---|---|
| Uganda | 10 | 8 | 2 | 10 | 32 | 0 | 8 |
| Uganda | 50 | 8 | 8 | 4 | 32 | 0 | 8 |
| Uganda | 100 | 8 | 8 | 4 | 32 | 0 | 8 |
| Uganda | 200 | 8 | 8 | 5 | 31 | 0 | 8 |
| Kenya | 10 | 10 | 1 | 2 | 50 | 1 | 18 |
| Kenya | 50 | 10 | 1 | 2 | 50 | 1 | 18 |
| Kenya | 100 | 10 | 1 | 2 | 50 | 1 | 18 |
| Kenya | 200 | 10 | 1 | 2 | 50 | 1 | 18 |
| Tanzania | 10 | 7 | 0 | 1 | 76 | 17 | 41 |
| Tanzania | 50 | 7 | 0 | 1 | 76 | 17 | 41 |
| Tanzania | 100 | 7 | 0 | 1 | 76 | 17 | 41 |
| Tanzania | 200 | 7 | 0 | 2 | 75 | 17 | 41 |

- **Covered counts don't move** (Uganda 8, Kenya 10 and Tanzania 7 at every threshold).
- Between 10 and 50, six Ugandan languages gain a model from
  `Sunbird/SunflowerASR-51-african-languages` (50 languages) and move from
  `NON_COMMERCIAL_ONLY`. They move to `INCOMPLETE`, not `COVERED`, because that model's chain can't be verified (section 4).
- Between 100 and 200, one language moves: Rundi. Its extra models are MMS-family cards
  (129 languages) and speech-translation cards (195 languages), all non-commercial.
- The share served only by models broader than the threshold stays at 52–53% (Uganda),
  61% (Kenya) and 53–54% (Tanzania). **Finding 2 doesn't depend on the threshold.**

## 3. Licence inheritance across the snapshot

All non-stub models in the snapshot, by their own declared licence and their base-chain
verdict:

| Own licence allows commercial use | Chain `CLEAR` | Chain `INCOMPLETE` | Chain `BLOCKED` |
|---|---|---|---|
| yes | 14,748 | 944 | 108 |
| no | — | — | 1,689 |
| unknown | — | 4,716 | 47 |

```text
atlas query "MATCH (m:Model)-[:LICENSED_AS]->(l:License) WHERE m.stub = false
  RETURN l.commercial AS own_licence_commercial, m.base_verdict AS chain_verdict,
  count(*) AS models ORDER BY own_licence_commercial, chain_verdict"
```

1,052 of 15,800 models (6.7%) that declare a commercial-use licence either inherit a
restriction or can't be verified. A coverage count based on the models' own licences
would include all of them.

**Which languages that costs.** Counting a language as covered when a targeted model's own
licence allows commercial use, then requiring the whole chain to be `CLEAR`, for the distinct
languages of Uganda, Kenya and Tanzania:

| Task | Own licence | Whole chain | Lost |
|---|---|---|---|
| Speech recognition | 25 | 17 | 8: Amba, Chiga, Konzo, Lendu, Lugbara, Ruuli, Teso, Tooro |
| Speech synthesis | 16 | 16 | 0 |
| Translation | 47 | 45 | 2: Masai, Tooro |

Only 61 of 2,681 targeted ASR models with such a licence (2.3%) fail the chain, but all eight
languages depend on one of them, `Sunbird/SunflowerASR-51-african-languages` (Lugbara and Teso
also on `Sunbird/asr-whisper-large-v3-salt`). This shows how fragile thin coverage is; it
isn't a general rate. That model is also access-gated on Hugging Face (`gated = 'auto'`),
which doesn't affect its status.

Examples (`atlas lineage <model>`):

| Model | Own licence | Chain | Why |
|---|---|---|---|
| `Sunbird/asr-mms-salt` | CC-BY-NC-4.0 | BLOCKED | Base `facebook/mms-1b-all` is CC-BY-NC-4.0 |
| `Sunbird/asr-whisper-large-v3-salt` | MIT | INCOMPLETE | Base `jq/whisper-large-v3-salt-plus-xog-myx-kin-swa` declares no licence |
| `Sunbird/SunflowerASR-51-african-languages` | Apache-2.0 | INCOMPLETE | Base `huwenjie333/whisper-v3-ft-af51-0903` couldn't be fetched (private, gated or deleted) |

**Declared training data.** A `CLEAR` chain says nothing about the data. Whether a dataset's licence
binds the models trained on it is legally unsettled, so the atlas flags what to check instead of
changing the verdict ([meaning of each flag](schema.md#training-data-licences)). For models with a
`CLEAR` chain (a model can have several flags):

| | All `CLEAR` models | Targeted ASR, `CLEAR` |
|---|---:|---:|
| Models | 14,748 | 2,620 |
| No model in the chain names its training data | 9,962 | 1,584 |
| At least one model in the chain names none (`undisclosed_data`) | 12,751 | 2,291 |
| Names non-commercial data | 371 | 44 |
| Names no-derivatives data | 62 | 13 |
| Names share-alike data | 777 | 132 |
| Names data under custom terms | 512 | 12 |
| Names data with no recognised licence | 1,564 | 355 |
| Names data that isn't publicly available | 1,220 | 459 |
| No flags | 674 | 44 |

```text
atlas query "MATCH (m:Model) WHERE m.stub = false AND m.base_verdict = 'CLEAR'
  UNWIND m.data_flags AS flag RETURN flag, count(*) AS models ORDER BY models DESC"
```

The main finding is missing information: 86% of `CLEAR` models have at least one undisclosed link. The
flags see only what cards declare, so 371 is a lower bound, and "no flags" isn't a clearance.

## 4. Uganda's `INCOMPLETE` languages

`atlas gaps --country UG --task asr`

| Languages | Targeted models with an unverifiable chain |
|---|---|
| Amba, Ruuli, Lendu, Konzo, Tooro, Chiga | `Sunbird/SunflowerASR-51-african-languages` and a LoRA derivative of it (only) |
| Lugbara, Teso | the above, `Sunbird/asr-whisper-large-v3-salt`, and `Sunbird/asr-whisper-large-v2-salt` (no licence on its card) |

All eight depend on three models from one publisher, and the cause in each case is missing
metadata, not a restrictive licence. If those chains were published with licences that
allow commercial use, Uganda's `COVERED` count would rise from 8 to 16. That conditional is
the point: the gap between 8 and 16 is a documentation gap, and the graph shows exactly
which links close it. The single highest-leverage fix (`atlas leverage --country UG --task
asr`) is `huwenjie333/whisper-v3-ft-af51-0903`: made public with a licence allowing
commercial use and derivatives, it would move all eight languages to `COVERED`, since
SunflowerASR-51 covers all eight, while licensing either Sunbird whisper model would move
two (Lugbara, Teso). The risk is that huwenjie333's own base, unseen today, proves
non-commercial, which would leave them without a commercially usable model.

## 5. Fragility

Coverage counts hide how few sources stand behind a language:

| Pattern | Languages (Uganda, default threshold) |
|---|---|
| One commercially clear model | Adhola |
| One targeted publisher | Adhola, Lugbara, Teso, Kenyi, Kuku, Bukusu, Nubi |
| One publisher for every commercially clear model | Adhola, Masaaba (17 models, all `waxal-benchmarking`) |
| Many models, one publisher | Nubi: 17 targeted models, all from one researcher's fine-tuning sweep, all non-commercial |

## 6. Transfer candidates

`atlas transfer --country UG --task asr` ranks each language without a targeted model by its
nearest relative that has one. 29 of 40 such languages have a
relative within distance 6.
These are genealogical candidates, not donor recommendations: recent ASR work finds that
the closest relatives are not always the best donors (see Related work). Examples that
match established classification:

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
targeted model, and which relatives have one? 52 languages are gaps under that rule, and
only 26 have a clear source within distance 6. The answers change accordingly:

| Language | Any targeted source | Commercially clear source |
|---|---|---|
| Bari | Kuku (2) | none within 6 |
| Karamojong | Teso (3) | none within 6 |
| Teso | (has targeted models) | Masai (6) |
| Tooro | (has targeted models) | Nyankole (4) |
| Nubi | (has targeted models) | Sudanese Arabic (2) |

Distance counts edges through the nearest common ancestor. Glottolog's tree depth varies by
family, so distances compare within a family, not across families. 

## 7. People, not just languages

Speaker figures are LinguaMeta's, attached to the Glottolog `SPOKEN_IN` edge for that
country (`speakers_in_country`). Glottolog still decides which languages a country has;
LinguaMeta adds no languages. A language without a figure for the country is left out of
the sums, never filled from its worldwide total.

`atlas summary --thresholds 100` (sums and `with_speaker_figure`), with the per-status
counts of languages that have a figure from:

```bash
./target/release/atlas --json gaps --country UG --task asr | python3 -c "import json,sys,collections as c; n=c.Counter(); f=c.Counter(); [ (n.update([r['status']]), f.update([r['status']] if r['speakers_in_country'] is not None else [])) for r in json.load(sys.stdin)]; print({k:(n[k],f[k]) for k in n})"
```

| Country | Status | Languages | With a country figure | Speakers (where a figure exists) |
|---|---|---|---|---|
| Uganda | COVERED | 8 | 6 | 13,860,000 |
| Uganda | INCOMPLETE | 8 | 6 | 7,290,000 |
| Uganda | NON_COMMERCIAL_ONLY | 4 | 1 | 3,100,000 |
| Uganda | MULTILINGUAL_ONLY | 32 | 15 | 7,212,000 |
| Uganda | NOTHING | 8 | 0 | 0 |
| Uganda | **all** | **60** | **28** | **31,462,000** |
| Kenya | COVERED | 10 | 6 | 23,260,000 |
| Kenya | INCOMPLETE | 1 | 0 | 0 |
| Kenya | NON_COMMERCIAL_ONLY | 2 | 1 | 1,400,000 |
| Kenya | MULTILINGUAL_ONLY | 50 | 33 | 14,151,000 |
| Kenya | DATA_ONLY | 1 | 1 | 270,000 |
| Kenya | NOTHING | 18 | 7 | 2,680,590 |
| Kenya | **all** | **82** | **48** | **41,761,590** |
| Tanzania | COVERED | 7 | 0 | 0 |
| Tanzania | NON_COMMERCIAL_ONLY | 1 | 1 | 5,100,000 |
| Tanzania | MULTILINGUAL_ONLY | 76 | 57 | 24,796,000 |
| Tanzania | DATA_ONLY | 17 | 15 | 3,120,500 |
| Tanzania | NOTHING | 41 | 22 | 2,963,700 |
| Tanzania | **all** | **142** | **95** | **35,980,200** |

Statuses with no languages are omitted. `with_speaker_figure` is the same at every
threshold; the per-status sums move with the statuses (e.g. Uganda's `INCOMPLETE` sum is
3,400,000 at threshold 10).

**Largest languages without a commercially usable model, by speakers in the country**
(`atlas gaps --country <CC> --task asr`, status other than `COVERED`):

| Country | Language (status, speakers in country) |
|---|---|
| Uganda | Kenyi (NON_COMMERCIAL_ONLY, 3,100,000 ⚠), Chiga (INCOMPLETE, 2,300,000), Lugbara (INCOMPLETE, 1,700,000), Teso (INCOMPLETE, 1,700,000), Lango (MULTILINGUAL_ONLY, 1,600,000), Southern Ma'di (MULTILINGUAL_ONLY, 1,600,000), Tooro (INCOMPLETE, 820,000) |
| Kenya | Gusii (MULTILINGUAL_ONLY, 2,600,000), Chuka (NOTHING, 2,000,000 ⚠), Kipsigis (MULTILINGUAL_ONLY, 1,900,000), Bukusu (NON_COMMERCIAL_ONLY, 1,400,000), Turkana (MULTILINGUAL_ONLY, 990,000), Nandi (MULTILINGUAL_ONLY, 950,000) |
| Tanzania | Sukuma (NON_COMMERCIAL_ONLY, 5,100,000), Segeju (MULTILINGUAL_ONLY, 2,600,000 ⚠), Nyamwezi (MULTILINGUAL_ONLY, 1,900,000), Makonde (MULTILINGUAL_ONLY, 1,500,000), Machinga (NOTHING, 1,400,000), Ndonde Hamba (DATA_ONLY, 1,400,000 ⚠), Gogo and Nyakyusa-Ngonde (MULTILINGUAL_ONLY, 1,400,000 each) |

Read every sum here as a lower bound for that group, not as a share of a country's
speakers: the `all` rows leave out the languages with no figure, including Swahili. For
example, Uganda's eight `INCOMPLETE` languages have at least 7,290,000 speakers (six have a
Uganda figure); they are the languages whose models section 4 traces to missing licence
metadata.

**What the numbers can't say.**

- **Missing figures are not zero.** 32 of Uganda's 60 languages, 34 of Kenya's 82 and 47 of
  Tanzania's 142 have no figure for that country. Some of them are large: 21 Ugandan, 15
  Kenyan and 19 Tanzanian languages have a LinguaMeta total but no figure for that country
  (e.g. Nande, 10 million total, and Kinyarwanda, 9.8 million, in Uganda; Somali, 9.2
  million, in Kenya; Nyanja, 13 million, and Luo, 5.2 million, in Tanzania).
- **Swahili has no figure anywhere.** LinguaMeta puts its Swahili figures on the
  macrolanguage record (`swa`: Tanzania 53 million, DR Congo 51 million, Kenya 35 million,
  Uganda 32 million), which has no glottocode and doesn't match Glottolog's Swahili
  (`swh`). The individual-language record `swh` has no figures. Those figures evidently
  include second-language speakers, and they aren't loaded.
- **Don't divide one row by another.** Because coverage of figures differs by status (6
  of 8 `COVERED` languages in Uganda, 0 of 7 in Tanzania), the ratio of `COVERED` speakers
  to the `all` row reflects which languages LinguaMeta covers as much as which are served.
- **Tanzania's `COVERED` sum of 0** means no figure, not no people: none of the seven covered
  languages (including Swahili, Luo and Kinyarwanda) has a Tanzanian figure.
- **Rounding and sources.** LinguaMeta rounds by order of magnitude and cites CLDR,
  Wikipedia or Google Research per figure; figures may mix first- and second-language
  speakers. Sums across languages count multilingual people more than once, so they can't
  be compared with national populations.

**Figures that look implausible** (kept in the store, flagged here):

| Country | Language | Figure | Why it looks wrong |
|---|---|---|---|
| Uganda | Kenyi | 3,100,000 | Glottolog's most extensive description is a wordlist or less; a single Wikipedia-sourced figure, equal to its total |
| Kenya | Chuka | 2,000,000 | Single Wikipedia-sourced figure; Glottolog has no grammar for it (phonology or text only) |
| Tanzania | Segeju | 2,600,000 | Glottolog endangerment: *shifting*; Wikipedia-sourced |
| Tanzania | Ndonde Hamba | 1,400,000 | Glottolog endangerment: *threatened*; description: wordlist or less |
| Tanzania | Zaramo | 290,000 | Glottolog endangerment: *nearly extinct* |
| Tanzania | Mbunga, Hehe, Luguru | 820,000, 810,000, 690,000 | Glottolog endangerment: *threatened* |
| Kenya | Terik, Sabaot, Markweeta | 300,000, 240,000, 180,000 | Glottolog endangerment: *shifting* |

```text
atlas query "MATCH (l:Language)-[s:SPOKEN_IN]->(c:Country) WHERE c.code IN ['UG','KE','TZ']
  AND s.speakers >= 100000 AND l.endangerment IS NOT NULL AND l.endangerment <> 'not_endangered'
  RETURN c.code AS country, l.name AS language, l.endangerment AS endangerment,
  s.speakers AS speakers_in_country ORDER BY speakers_in_country DESC"
```

That query returns 15 pairs; the table lists those that are *shifting* or worse, and the
*threatened* ones over 500,000. Kenyi and Chuka are flagged for the reasons given, not by
this query. These figures likely count ethnic
population rather than speakers. No in-country figure exceeds its language's total, and
the largest in each country (Ganda 5.6 million, Kikuyu 9.1 million, Sukuma 5.1 million)
is well below the national population. Kenyi's 3.1 million makes it Uganda's largest
uncovered language in this table; without that figure, Chiga leads.

## 8. Data-ready gaps

A language is *data-ready* for a task when it has no targeted model with a `CLEAR` chain,
but at least one targeted dataset for the task (≤ 100 languages on its card) whose own
licence allows commercial use. Someone could train a commercially usable model from public
data now.

`atlas ready --country <CC> --task asr` (datasets listed most-downloaded first; "other" is
the count of targeted datasets with a non-commercial or unknown licence):

| Country | Language | Status | Speakers in country | Commercial targeted datasets | Other |
|---|---|---|---|---|---|
| Uganda | Kenyi | NON_COMMERCIAL_ONLY | 3,100,000 ⚠ | Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task | 0 |
| Uganda | Chiga | INCOMPLETE | 2,300,000 | Peacockery/…-asr-shared-task | 2 |
| Uganda | Lugbara | INCOMPLETE | 1,700,000 | Sunbird/salt | 2 |
| Uganda | Teso | INCOMPLETE | 1,700,000 | Sunbird/salt | 2 |
| Uganda | Tooro | INCOMPLETE | 820,000 | Peacockery/…-asr-shared-task (`atlas ready` also lists Sunbird/salt †) | 2 |
| Uganda | Konzo | INCOMPLETE | 610,000 | Peacockery/…-asr-shared-task | 2 |
| Uganda | Ruuli | INCOMPLETE | 160,000 | Peacockery/…-asr-shared-task | 2 |
| Uganda | Bukusu | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task, Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Uganda | Amba (Uganda) | INCOMPLETE | — | Peacockery/…-asr-shared-task | 2 |
| Uganda | Kuku | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Uganda | Lendu | INCOMPLETE | — | Peacockery/…-asr-shared-task | 2 |
| Uganda | Nubi | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Uganda | Rundi | MULTILINGUAL_ONLY | — | alba-dataset/ALBA, DigitalUmuganda/Afrivoice_V2 | 1 |
| Kenya | Gusii | MULTILINGUAL_ONLY | 2,600,000 | Digital-Divide-Data/Gusii-ASR-Data-Subset-470H | 7 |
| Kenya | Bukusu | NON_COMMERCIAL_ONLY | 1,400,000 | Peacockery/…-asr-shared-task, Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Kenya | Logooli | MULTILINGUAL_ONLY | 620,000 | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Kenya | Marachi | MULTILINGUAL_ONLY | 160,000 | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Kenya | Nubi | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Kenya | Teso | INCOMPLETE | — | Sunbird/salt | 2 |
| Tanzania | Sukuma | NON_COMMERCIAL_ONLY | 5,100,000 | joseph-telemala/sukuma-speech-corpus, sartifyllc/Sukuma-Voices, sartifyllc/Sukuma-Voices-ACL | 0 |
| Tanzania | Matengo | DATA_ONLY | 150,000 | AfriSpeech/open-bible-speech-african | 0 |
| Tanzania | Logooli | MULTILINGUAL_ONLY | — | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Tanzania | Gusii | MULTILINGUAL_ONLY | — | Digital-Divide-Data/Gusii-ASR-Data-Subset-470H | 7 |
| Tanzania | Rundi | MULTILINGUAL_ONLY | — | alba-dataset/ALBA, DigitalUmuganda/Afrivoice_V2 | 1 |

`Peacockery/…-asr-shared-task` is `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task`.
"—" means LinguaMeta has no figure for that country.

† **Correction.** The atlas links a dataset to every language and every task on its card, so a
dataset for several tasks is credited with each task in each language. The
[`Sunbird/salt` card](https://huggingface.co/datasets/Sunbird/salt) lists speech recognition,
speech synthesis and translation, but its language table gives Tooro (`ttj`) and Soga (`xog`)
translated text only, and none of its 15 configs holds speech for either. Swahili has studio speech but no
multi-speaker speech. Only Tooro's result changes here: Soga and Swahili are `COVERED`. Lugbara and
Teso have both kinds of speech. (Public card and API; checked 23 December 2026.) The store
keeps the Tooro link but marks it `text_only`: `atlas ready` still lists the dataset, and
`ready_verified` doesn't count it. The text and tables here leave it out.

`atlas summary --thresholds 100`: `ready` 13 (Uganda), 6 (Kenya), 5 (Tanzania), with
`ready_speakers` of 10,390,000, 4,780,000 and 5,250,000 over the languages that have a
figure. At threshold 10 the counts fall to 5, 5 and 4 (4, 5 and 4 without the Tooro link, since
the Peacockery set lists 26 languages); at 200 they are 14, 6 and 9.

**With and without the Peacockery upload** (threshold 100). Some languages' only commercial
targeted dataset is `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task`:

| Country | Data-ready | Only via Peacockery | Not dependent on it | Speakers (not dependent, where a figure exists) |
|---|---|---|---|---|
| Uganda | 13 | 9: Kenyi, Chiga, Tooro, Konzo, Ruuli, Amba, Kuku, Lendu, Nubi | 4: Lugbara, Teso, Bukusu, Rundi | 3,400,000 |
| Kenya | 6 | 1: Nubi | 5: Gusii, Bukusu, Logooli, Marachi, Teso | 4,780,000 |
| Tanzania | 5 | 0 | 5: Sukuma, Matengo, Logooli, Gusii, Rundi | 5,250,000 |
| **All** | **24** | **10** | **14** | |

```bash
for c in UG KE TZ; do ./target/release/atlas --json ready --country $c --task asr | python3 -c "import json,sys; P='Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task'; r=json.load(sys.stdin); rest=[x for x in r if x['example_datasets']!=[P]]; print('$c', len(r), len(r)-len(rest), [x['language'] for x in rest], sum(x['speakers_in_country'] or 0 for x in rest))"; done
```

(Every data-ready row lists at most three commercial datasets, so `example_datasets`,
capped at five, is the full list. For Uganda the command prints 8 and 5, with Tooro and 4,220,000
speakers, because of the link corrected above.)

**What the original's terms say.** The Peacockery card declares CC0-1.0 and says the
archives were "uploaded unchanged" from Mozilla Data Collective (MDC), which it says
reports them as CC0-1.0. MDC's own pages for the source datasets
([train/dev](https://mozilladatacollective.com/datasets/cmfzu8u8wa555eq8onrk334h4),
[test](https://mozilladatacollective.com/datasets/cminc35no007no707hql26lzk)) do give
CC0-1.0, but add conditions: users agree they "will not re-host or re-share this dataset"
and will not try to identify speakers. MDC's [terms](https://mozilladatacollective.com/terms)
forbid mirroring datasets elsewhere, and its
[FAQ](https://community.mozilladatacollective.com/faq-can-i-get-the-common-voice-or-other-mdc-datasets-from-other-platforms-like-github-or-hugging-face/)
says Common Voice is available only through MDC. So the re-upload's bare CC0 label doesn't
carry the original's conditions. MDC's terms prohibit re-hosting, and this copy is
hosted on Hugging Face. Treat the
ten pairs that depend on it as unverified. The data may still be usable by downloading it
from MDC under MDC's terms; the atlas sees only Hugging Face, so it can't count that route.
(Public pages only; checked 2 December 2026; not legal advice.) This caveat is now recorded
in the graph (`Dataset.caveat = 'rehosted_restricted'`, from
`data/curation/dataset_caveats.tsv`), and `ready_verified` in `atlas summary`, which leaves
out caveated datasets, gives the same 14 (4, 5 and 5).

The datasets' licences (`atlas query` over `LICENSED_AS`): CC0-1.0 (the Peacockery set and ALBA),
CC-BY-4.0 (KenCorpus, Gusii, Afrivoice, Sukuma corpus, Sukuma-Voices), Apache-2.0
(Sukuma-Voices-ACL) and CC-BY-SA-4.0 (Sunbird/salt,
AfriSpeech/open-bible-speech-african).

Readings:

- **Sukuma is the clearest case.** Tanzania's largest language without a commercially
  usable model has three dedicated, permissively licensed speech datasets and only
  non-commercial targeted models.
- **Two of Uganda's eight `INCOMPLETE` languages are data-ready without the Peacockery
  upload** (Lugbara, Teso); all eight are with it. For those two, fixing
  the Sunbird metadata (section 4) and training on the listed data are two independent
  routes.
- **One upload carries most of Uganda's list.** The Peacockery set (26 languages) is the
  only commercial dataset with speech for 9 of the 13 Ugandan languages, including the two largest by
  figure, Kenyi (flagged in section 7) and Chiga. See above for why it doesn't count as
  verified.
- **Not every "dataset" is training data.** The
  [`waxal-benchmarking/waxalnet-asr-results`](https://huggingface.co/datasets/waxal-benchmarking/waxalnet-asr-results)
  card describes per-utterance transcripts and analysis outputs behind a paper's scores and
  says no audio is included. It is recorded as a caveat; no language above depends on it.
- **Audio isn't always transcribed.** `Kencorpus/KenCorpus_audio` and its copy
  `AndyOnyango/KenCorpus_audio` publish audio with a language, genre, source, title, ID and
  duration, but no transcript column. Bukusu (Uganda, Kenya), Logooli (Kenya, Tanzania) and Marachi
  (Kenya) have no other uncaveated dataset, so these 5 of the 14 pairs need transcripts from
  elsewhere before supervised training. ALBA's card also says it has none, but Rundi has transcribed
  speech in Afrivoice_V2. Gusii's dataset is access-gated and its card doesn't mention
  transcripts, so its two pairs are unconfirmed. The other 7 have a transcribed dataset.
  (Public cards and dataset viewer; checked 23 December 2026.)
- **Share-alike still applies.** Two of the datasets are CC-BY-SA-4.0. That allows
  commercial use but can impose terms on derived works; how they apply to trained models is
  unsettled.

## 9. Evidence of quality

Sections 1–8 count models that exist. This section asks which of them publish an error
rate. The source is the `model-index` block of each model card, requested for the 3,225
targeted ASR models in the snapshot (`atlas fetch-evals --task asr`, 23–24 December 2026;
`data/SOURCES.md`). 626 of them report at least one result; 1,832 results were loaded.

A language counts as *evaluated* when at least one targeted model with a `CLEAR` chain
reports a WER or CER for it on a split that isn't a training split (`evaluated_clear` in
`atlas gaps`). A result is for the language only if its dataset config names the language,
or it has no language config, its dataset is one the atlas fetched that lists the language,
and that is the only language both the model's card and the dataset list. A result with no
config on a dataset that shares several languages with the model is "language ambiguous";
one that matches nothing is "language unknown". Both stay in `atlas evals` and neither
counts. A card that lists only one language is not enough on its own (rule in
`docs/schema.md`).

`atlas summary` (column `covered_evaluated`, threshold 100; the same at 10, 50 and 200):

| Country | `COVERED` | with a self-reported WER/CER from a CLEAR targeted model |
|---|---:|---:|
| Uganda | 8 | 4 (Ganda, Kinyarwanda, Nyankole, Swahili) |
| Kenya | 10 | 4 (Kikuyu, Luo, Somali, Swahili) |
| Tanzania | 7 | 5 (Kinyarwanda, Luo, Nyankole, Swahili, Standard Arabic) |

The names come from `atlas gaps --country <CC> --task asr` (`status = COVERED`,
`evaluated_clear > 0`). Some rest on one result. Luo's only counted result is from
`Clement33/whisper-small-dv` on `google/fleurs` with no language config. The card lists
only Luo, and Luo is one of the languages FLEURS lists, so Luo is the only language the two
share and the result is attributed to it; the card itself doesn't say which FLEURS language
was measured. Somali's is one result from `khederwaaOne/whisper-small-somali-01`
(`google/fleurs`, config `so_so`, no split given). Kikuyu's counted results come from two
models reporting on `google/WaxalNLP` with config `kik_tts`, the name of a text-to-speech
subset (`atlas evals luo|som|kik --task asr`).

Uganda's evaluated `COVERED` languages, with the lowest WER among counted results on the
**percent** scale (`atlas evals <iso> --task asr`, rows with `counts = true`,
`metric = 'wer'`, `scale = 'percent'`). "–" means the card gave no config or split.

| Language | models counted | lowest WER (percent) | dataset | config | split | model |
|---|---:|---:|---|---|---|---|
| Ganda (`lug`) | 10 | 7.53 % | `common_voice` | `lg` | – | `indonesian-nlp/wav2vec2-luganda` |
| Kinyarwanda (`kin`) | 8 | 9.31 % | `almugabo/kinyarwanda_asr_clean_v1` | – | test | `almugabo/gemma-4-E2B-kinyarwanda-asr` |
| Nyankole (`nyn`) | 2 | 55.48 % | `tericlabs` | `nyn` | test | `Tobius/Fine_tuned_kinyarwanda` |
| Swahili (`swh`) | 40 | 13.52 % | `keystats/swahili_asr_data` | – | test | `Finiflowlabs/sauti-asr-v1` |

Readings:

- **The rows measure different things.** Ganda's 7.53 % is on an old Common Voice release
  with no split stated; Kinyarwanda's 9.31 % is on a dataset the model's author prepared, and
  the same card gives 24.05 % on Common Voice clips; Swahili's 13.52 % is on a dataset that lists
  Swahili, with no config. None of these can be compared with each other.
- **Nyankole's best is weak.** Both counted models report on `tericlabs` with config
  `nyn`; the lower one is named `Fine_tuned_kinyarwanda`, and its card lists only Nyankole.
- **Self-reported tags shape all of this.** The language list on a card is whatever its
  author entered, and some lists don't match what the model's name suggests:
  `Clement33/whisper-small-dv` lists only Luo, and `MubarakB/whisper-base-en-v1` lists only
  Nyankole. The atlas takes card metadata as given. Such entries are illustrations of the
  self-reported-metadata limitation, not judgments about the models or their authors.
- **Scale is often unstated.** Of the 1,350 WER results loaded, 198 have an unknown scale (a
  value below 2 with no `%`, or a placeholder such as 99999999999999). They are listed in
  `atlas evals` with their scale and ranked only against other unknown-scale values; the
  table above uses percent-scale values only.
- **Acoli, Soga, Masaaba and Adhola have no error rate in a card's `model-index`** from any
  commercially clear targeted model, though all four are `COVERED`. Some cards state one in
  their text, which the atlas doesn't read: `waxal-benchmarking/whisper-small-waxal-mas`
  gives 75.5% WER for Masaaba.

What the attribution rule changed (counts from before v1.1.0). An earlier version of this section also counted a result when
the card listed only one language, and counted training splits. That gave Kenya 5 evaluated
languages instead of 4 and attributed results that were plainly about something else: a
Kinyarwanda card's 8.1 % on LibriSpeech (English), and a Somali card's result whose config
reads "config: hi, split: test". Under the current rule Giryama drops out (its only results
are on training splits), and the per-language counts fall: Ganda 14 → 10, Kinyarwanda
9 → 6, Swahili 43 → 36, Kikuyu 5 → 2, Somali 5 → 1, Nyankole 3 → 2, Standard Arabic
192 → 128. Which languages are evaluated in Uganda and Tanzania didn't change. A further
tightening, requiring the dataset route to point to a single shared language, relabelled
10 results from two models elsewhere as "language ambiguous" and changed no number in this
section (`atlas summary` and `atlas gaps`, compared before and after).

Caveats, plainly:

- **Self-reported.** These are numbers authors wrote on their own cards. Hugging Face marks
  every one of the 1,832 results unverified. Nothing here re-ran a model.
- **Not comparable across rows.** Different datasets, splits and text normalisation. A
  lower number in one row doesn't mean a better model than another row. Compare only
  within one dataset, split and scale, and even then check the normalisation.
- **A missing result doesn't mean a bad model.** Most cards carry no `model-index`,
  or none with results (2,599 of the 3,225 targeted models), including well-known Ugandan models: Sunbird's
  `asr-whisper-large-v3-salt` card has a `model-index` with no results.

## Limitations

- **Existence, not quality.** The atlas records that a model exists, not how well it
  performs. A `COVERED` language may still have a poor model. The only quality signal is
  the self-reported WER/CER on model cards (section 9): unverified, measured on whatever
  data and split the author chose, often without a stated scale, attributed to a language
  only through the dataset config or the dataset's own language list, and absent for most
  models.
- **Self-reported metadata.** Language, task and licence tags on Hugging Face are written by
  authors and are sometimes wrong or missing. Two systematic language errors and one wrong task
  tag are corrected; others
  may remain, and a model with an undeclared base can be `CLEAR` by mistake. `INCOMPLETE` means "can't be verified from
  public metadata", not "unusable".
- **Licences are screened, not interpreted.** This is a triage aid, not legal advice.
  Training-data licences are flagged for review and don't affect coverage; most cards name no
  training data.
- **Who is counted.** Country lists include extinct and cross-border languages. Uganda's
  `NOTHING` group includes one extinct, one nearly extinct and one moribund language.
- **Unmapped codes.** Umbrella codes such as Luhya (`luy`), Kalenjin (`kln`) and Oromo
  (`orm`) don't resolve to a single Glottolog language, and dialect-level languoids (e.g.
  Thur, listed under Labwor) aren't treated as languages. Both cause undercounting.
- **Dataset tasks aren't checked per language.** A dataset that lists several tasks and languages
  is credited with every pairing. The commercial datasets behind section 8's list were checked by
  hand against their public cards; one wrong link was found (Tooro in `Sunbird/salt`). The "other"
  datasets and those behind `DATA_ONLY` weren't.
- **Dataset licences are taken as declared.** A re-upload's licence may not carry the
  original's terms (section 8). Only the Peacockery upload was traced to its source.
- **Speaker figures are approximate and partial.** See section 7: rounded, mixed sources,
  some apparently counting ethnic population, and missing for a third to a half of the
  languages in each country.
- **Snapshot.** Hugging Face changes daily. `data/SOURCES.md` says how to refresh it.
