# Findings: speech recognition coverage in Uganda, Kenya and Tanzania

Snapshot: Hugging Face Hub metadata fetched in early December 2026 (`data/raw/hf.jsonl`),
Glottolog v5.4, LinguaMeta speaker figures at commit `452a21a` (`data/SOURCES.md`).
Task: automatic speech recognition (`--task asr`).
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
6. **In people, Uganda and Kenya look better than in languages; Tanzania can't be measured
   yet.** Where LinguaMeta has a country figure, `COVERED` languages account for 12.6
   million of 31.5 million counted speakers in Uganda and 24.3 million of 41.8 million in
   Kenya. In Tanzania none of the nine `COVERED` languages has a Tanzanian figure, so the
   people view says nothing about coverage there. 53% of Uganda's languages, 41% of
   Kenya's and 33% of Tanzania's have no figure for that country.
7. **24 country-language pairs are data-ready** (14 in Uganda, 6 in Kenya, 4 in Tanzania):
   no commercially clear targeted model, but at least one commercially licensed targeted
   ASR dataset. They include Sukuma (5.1 million in Tanzania), Gusii (2.6 million in Kenya)
   and Chiga (2.3 million in Uganda).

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
| Uganda | COVERED | 7 | 5 | 12,560,000 |
| Uganda | INCOMPLETE | 9 | 7 | 8,590,000 |
| Uganda | NON_COMMERCIAL_ONLY | 4 | 1 | 3,100,000 |
| Uganda | MULTILINGUAL_ONLY | 32 | 15 | 7,212,000 |
| Uganda | NOTHING | 8 | 0 | 0 |
| Uganda | **all** | **60** | **28** | **31,462,000** |
| Kenya | COVERED | 11 | 8 | 24,320,000 |
| Kenya | INCOMPLETE | 2 | 0 | 0 |
| Kenya | NON_COMMERCIAL_ONLY | 2 | 1 | 1,400,000 |
| Kenya | MULTILINGUAL_ONLY | 48 | 31 | 13,091,000 |
| Kenya | DATA_ONLY | 1 | 1 | 270,000 |
| Kenya | NOTHING | 18 | 7 | 2,680,590 |
| Kenya | **all** | **82** | **48** | **41,761,590** |
| Tanzania | COVERED | 9 | 0 | 0 |
| Tanzania | NON_COMMERCIAL_ONLY | 1 | 1 | 5,100,000 |
| Tanzania | MULTILINGUAL_ONLY | 74 | 57 | 24,796,000 |
| Tanzania | DATA_ONLY | 17 | 15 | 3,120,500 |
| Tanzania | NOTHING | 41 | 22 | 2,963,700 |
| Tanzania | **all** | **142** | **95** | **35,980,200** |

Statuses with no languages are omitted. `with_speaker_figure` is the same at every
threshold; the per-status sums move with the statuses (e.g. Kenya's `COVERED` sum is
23,880,000 at threshold 10).

**Largest languages without a commercially usable model, by speakers in the country**
(`atlas gaps --country <CC> --task asr`, status other than `COVERED`):

| Country | Language (status, speakers in country) |
|---|---|
| Uganda | Kenyi (NON_COMMERCIAL_ONLY, 3,100,000 ⚠), Chiga (INCOMPLETE, 2,300,000), Lugbara (INCOMPLETE, 1,700,000), Teso (INCOMPLETE, 1,700,000), Lango (MULTILINGUAL_ONLY, 1,600,000), Southern Ma'di (MULTILINGUAL_ONLY, 1,600,000), Masaaba (INCOMPLETE, 1,300,000) |
| Kenya | Gusii (MULTILINGUAL_ONLY, 2,600,000), Chuka (NOTHING, 2,000,000 ⚠), Kipsigis (MULTILINGUAL_ONLY, 1,900,000), Bukusu (NON_COMMERCIAL_ONLY, 1,400,000), Turkana (MULTILINGUAL_ONLY, 990,000), Nandi (MULTILINGUAL_ONLY, 950,000) |
| Tanzania | Sukuma (NON_COMMERCIAL_ONLY, 5,100,000), Segeju (MULTILINGUAL_ONLY, 2,600,000 ⚠), Nyamwezi (MULTILINGUAL_ONLY, 1,900,000), Makonde (MULTILINGUAL_ONLY, 1,500,000), Machinga (NOTHING, 1,400,000), Ndonde Hamba (DATA_ONLY, 1,400,000 ⚠), Gogo and Nyakyusa-Ngonde (MULTILINGUAL_ONLY, 1,400,000 each) |

Uganda's nine `INCOMPLETE` languages (seven with a figure) hold 8,590,000 counted
speakers. If the Sunbird chains in section 4 cleared, the counted speakers of `COVERED`
languages in Uganda would rise from 12,560,000 to 21,150,000.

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
- **Tanzania's `COVERED` sum of 0** means no figure, not no people: none of the nine covered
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
| Uganda | Masaaba | INCOMPLETE | 1,300,000 | waxal-benchmarking/waxalnet-asr-results, Professor/masaaba-speech-data | 2 |
| Uganda | Tooro | INCOMPLETE | 820,000 | Sunbird/salt, Peacockery/…-asr-shared-task | 2 |
| Uganda | Konzo | INCOMPLETE | 610,000 | Peacockery/…-asr-shared-task | 2 |
| Uganda | Ruuli | INCOMPLETE | 160,000 | Peacockery/…-asr-shared-task | 2 |
| Uganda | Bukusu | NON_COMMERCIAL_ONLY | — | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio, Peacockery/…-asr-shared-task | 0 |
| Uganda | Amba (Uganda) | INCOMPLETE | — | Peacockery/…-asr-shared-task | 2 |
| Uganda | Kuku | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Uganda | Lendu | INCOMPLETE | — | Peacockery/…-asr-shared-task | 2 |
| Uganda | Nubi | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Uganda | Rundi | MULTILINGUAL_ONLY | — | DigitalUmuganda/Afrivoice_V2 | 1 |
| Kenya | Gusii | MULTILINGUAL_ONLY | 2,600,000 | Digital-Divide-Data/Gusii-ASR-Data-Subset-470H | 7 |
| Kenya | Bukusu | NON_COMMERCIAL_ONLY | 1,400,000 | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio, Peacockery/…-asr-shared-task | 0 |
| Kenya | Marachi | MULTILINGUAL_ONLY | 160,000 | Kencorpus/KenCorpus_audio, AndyOnyango/KenCorpus_audio | 0 |
| Kenya | Masaaba | INCOMPLETE | — | waxal-benchmarking/waxalnet-asr-results, Professor/masaaba-speech-data | 2 |
| Kenya | Nubi | NON_COMMERCIAL_ONLY | — | Peacockery/…-asr-shared-task | 0 |
| Kenya | Teso | INCOMPLETE | — | Sunbird/salt | 2 |
| Tanzania | Sukuma | NON_COMMERCIAL_ONLY | 5,100,000 | joseph-telemala/sukuma-speech-corpus, sartifyllc/Sukuma-Voices, sartifyllc/Sukuma-Voices-ACL | 0 |
| Tanzania | Matengo | DATA_ONLY | 150,000 | AfriSpeech/open-bible-speech-african | 0 |
| Tanzania | Gusii | MULTILINGUAL_ONLY | — | Digital-Divide-Data/Gusii-ASR-Data-Subset-470H | 7 |
| Tanzania | Rundi | MULTILINGUAL_ONLY | — | DigitalUmuganda/Afrivoice_V2 | 1 |

`Peacockery/…-asr-shared-task` is `Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task`.
"—" means LinguaMeta has no figure for that country.

`atlas summary --thresholds 100`: `ready` 14 (Uganda), 6 (Kenya), 4 (Tanzania), with
`ready_speakers` of 11,690,000, 4,160,000 and 5,250,000 over the languages that have a
figure. At threshold 10 the counts fall to 6, 5 and 3; at 200 they are 15, 6 and 8.

The datasets' licences (`atlas query` over `LICENSED_AS`): CC0-1.0 (the Peacockery set),
CC-BY-4.0 (KenCorpus, Gusii, Afrivoice, Sukuma corpus, Sukuma-Voices, waxalnet), Apache-2.0
(Sukuma-Voices-ACL) and CC-BY-SA-4.0 (Sunbird/salt, Professor/masaaba-speech-data,
AfriSpeech/open-bible-speech-african).

Readings:

- **Sukuma is the clearest case.** Tanzania's largest language without a commercially
  usable model has three dedicated, permissively licensed speech datasets and only
  non-commercial targeted models.
- **All nine of Uganda's `INCOMPLETE` languages are also data-ready.** Fixing the Sunbird
  metadata (section 4) or training on the listed data are two independent routes.
- **One dataset carries most of Uganda's list.** The Peacockery shared-task set (26
  languages, CC0-1.0) is the only commercial dataset for 8 of the 14 Ugandan languages. It
  appears to be a third-party upload of a Mozilla Common Voice shared task; whether its
  licence matches the original's isn't checked here.
- **Not every "dataset" is training data.** `waxal-benchmarking/waxalnet-asr-results` is,
  by its name, a benchmark-results repository; Masaaba still qualifies through
  `Professor/masaaba-speech-data`.
- **Share-alike still applies.** Three of the datasets are CC-BY-SA-4.0. That allows
  commercial use but can impose terms on derived works; how they apply to trained models is
  unsettled.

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
- **Speaker figures are approximate and partial.** See section 7: rounded, mixed sources,
  some apparently counting ethnic population, and missing for a third to a half of the
  languages in each country.
- **Snapshot.** Hugging Face changes daily. `data/SOURCES.md` says how to refresh it.
