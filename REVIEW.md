# Lingua Atlas review

The entry is not ready to submit. GitHub has no `relate` topic, the copy-and-paste clone command fails, the subsequent `atlas` examples assume an installation step that is absent, and the required AI-use statement is still a placeholder. More seriously, “commercially usable” coverage uses only a model’s own license even when this same graph reports its inherited license chain as BLOCKED, lineage silently stops at eight hops, and the refresh/rebuild path retains old facts. All four required development checks pass and every published findings-table row reproduces against the committed store; that numerical agreement does not establish that the coverage interpretation is correct. Fix submission eligibility and reproducibility first, then reconcile license-aware coverage and transfer behavior before adding features.

## Verified findings

Severity: **blocker** prevents a stated submission requirement or the documented first-run path; **major** affects results, updates, licensing, or reproducibility; **minor** affects narrower behavior or documentation. Locations refer to the reviewed checkout, HEAD `a686d3749186bb0430adfb7743e420d6d8858675`.

| Severity | File:line | Problem | Suggested fix |
|---|---|---|---|
| blocker | GitHub repository settings (no file line) | Required `relate` topic is absent. Both `gh repo view --json repositoryTopics` and the explicit repository lookup returned `"repositoryTopics":null`. | Add the exact `relate` topic and recheck the public repository before submission. |
| blocker | README.md:62; README.md:73 | The first setup command literally contains `<you>` and fails with `zsh:1: no such file or directory: you`. After `cargo build --release`, the bare `atlas` examples fail with `zsh:1: command not found: atlas`; no install or PATH step is supplied. This breaks the required independent judge walkthrough. | Use the real repository URL and consistently use `./target/release/atlas`, or supply and test an explicit installation step. |
| blocker | README.md:186 | The capabilities statement still contains `<describe how AI assistants were used, as the rules require>`. It is an unfinished required disclosure, not a completed statement. | Fill it with an accurate account of actual AI use. Keep disclosure separate from commit attribution; no history rewrite is indicated by this audit. |
| major | src/queries.rs:29–45 | `targeted_commercial` checks only the artifact’s own `LICENSED_AS` edge. `Bateesa/mms-300m-ugandan` contributes commercial coverage for Acoli, Ganda and Nyankole, but `lineage Bateesa/mms-300m-ugandan` returns BLOCKED because `facebook/mms-300m` is CC-BY-NC-4.0. Two other qualifying Uganda ASR models also have non-commercial dependencies: `mahesh27/mms-300m-ipa-fleurs` and `Trendency/whisper-large-v3-hu`. This verifies wrong commercial model counts, not that those languages lose COVERED after correction. | Either compute inherited eligibility consistently in coverage queries, or rename these metrics and the README/findings claims to “own declared license permits commercial use” and expose inherited verdicts separately. Recompute all affected numbers. |
| major | src/queries.rs:73; README.md:77 | “Full chain” is bounded at eight relationships, with no truncation indication. For `Yobenboben/QwQ-32B-Brh`, `lineage` returns 103 rows with maximum depth 8 and omits `Epiculous/SynthRP-Gens-v1.1-Filtered-n-Cleaned`; a separate read query confirms that dependency at depth 9. Four roots in the raw records have dependencies first reachable at depth 9. The observed example already reports BLOCKED; a false CLEAR was not demonstrated. | Traverse with cycle protection to completion, or disclose the bound and return INCOMPLETE whenever an unexplored dependency remains. Deduplicate artifacts while preserving useful paths. |
| major | src/huggingface.rs:249–260; src/huggingface.rs:350–372; docs/findings.md:139 | The documented “re-run `fetch-hf` to update” is not a refresh. Completed languages are skipped using the progress file; when an existing record is encountered again, `merge` updates only its language set, retaining the earlier license, tasks, lineage, downloads and timestamps. `--fresh` is necessary for actual metadata replacement. This is verified by source inspection; no fetch was allowed to modify the snapshot. | Separate resume and refresh behavior, replace fetched metadata during refresh, and document the exact refresh command and country-scope behavior. |
| major | src/huggingface.rs:472–521; src/glottolog.rs:21–40 | Rebuilding an existing store is additive: licenses, coverage, tasks, derivation, training-data, parent and country edges are MERGEd without removing obsolete edges. A changed license leaves the old license edge alongside the new one; `GAPS` can then count an artifact as commercial if any retained license is commercial. Existing Language labels are never removed when a languoid’s level changes. This update behavior follows directly from the write statements; no store mutation was performed to demonstrate it. The present snapshot has no multiple-license artifacts or multiple-parent languoids. | Make a full rebuild create a new store and replace the previous artifact only after success, or reconcile each source’s obsolete labels/edges within an update transaction. Document which mode is supported. |
| major | src/licenses.rs:65; src/licenses.rs:84 | `cc-by-nd-4.0` is in NON_COMMERCIAL and therefore produces `commercial=false`, although the license permits commercial redistribution and separately restricts distribution of adaptations. The graph contains eight artifacts with this license, including `mythicgames/MAI-M4-Coder-Thinking`. [Creative Commons’ own deed](https://creativecommons.org/licenses/by-nd/4.0/) supports the distinction. | Model commercial permission and adaptation restrictions separately; correct and rebuild these license nodes. Also distinguish copyleft from “permissive” in the license-family taxonomy. |
| major | LICENSE (absent); Cargo.toml:7; README.md:176 | Apache-2.0 is asserted, but there is no tracked LICENSE/COPYING file. | Include the actual Apache-2.0 license text and applicable notices. |
| major | README.md:127–135; docs/findings.md:3 | The full Glottolog inputs are not committed, and the rebuild command clones an unpinned moving branch. There is no source revision/checksum manifest. The committed HF JSONL alone cannot reproduce the complete graph offline; the only committed CLDF is the seven-language test subset. | Pin the Glottolog revision, record source/checksum and fetch parameters, and provide an immutable input archive or exact download instructions. Qualify the offline claim as HF-loading only unless all required inputs are available. |
| minor | README.md:73; src/queries.rs:10 | `find acholi` returns `(no rows)` even when invoked using the built binary. The stored name is Acoli; FIND searches only its primary name, ISO code and glottocode, without alternate names. | Use `find ach` or `find acoli` in the walkthrough, or ingest and search alternate names. |
| minor | README.md:77 | `atlas lineage <org/model>` is shell syntax, not an executable example: `zsh:1: parse error near '>'`. | Supply a concrete model ID with an interesting reproducible verdict, such as the two IDs already in findings.md. |
| minor | docs/findings.md:12–13; docs/findings.md:74–76 | The summary describes languages served only by 1,000+ language models, whereas the sensitivity percentages measure models above the chosen threshold. At the default threshold, only-1,000+ cohorts are UG 28/61 (46%), KE 34/84 (40%), TZ 62/143 (43%); MULTILINGUAL_ONLY cohorts are 32/61, 48/84 and 74/143. Rundi, for example, also has 129-language models. These are different cohorts. | Use “models broader than the threshold” consistently, or report a separate explicitly computed 1,000+ analysis. |
| minor | docs/findings.md:70 | The text says seven languages move from NON_COMMERCIAL_ONLY to COVERED between thresholds 10 and 50. Actual: six make that transition; Masaaba moves from MULTILINGUAL_ONLY to COVERED. All seven are linked to the cited Sunflower model. | Correct the starting-status statement while retaining the verified total of seven newly covered languages. |
| minor | src/queries.rs:59–61 | NEAREST includes the target itself. `nearest ach --task asr` places Acoli first at distance 0, despite describing results as related languages. | Exclude `o = t`, or explicitly document self-coverage and offer an inclusion flag. |
| minor | src/queries.rs:85–99; README.md:14 | Transfer eligibility means “no targeted model,” rather than all commercially unserved languages. Uganda’s Kenyi, Kuku, Bukusu and Nubi are NON_COMMERCIAL_ONLY but excluded before any relative search. The default distance cutoff also silently drops languages. This matches the narrower source/findings definition, but the README’s broad gap framing does not explain it. | Explain the eligibility and cutoff, return exclusion reasons, or offer a commercial-gap mode with license-filtered sources. |
| minor | src/queries.rs:90–94; docs/findings.md:114 | Transfer sources have no license filter. The documented Bari → Kuku suggestion uses five targeted models, all CC-BY-NC-4.0. The current table establishes genealogical proximity, not commercial transfer readiness. | Show source license/lineage verdicts and allow filtering; state clearly which transfer use the ranking supports. |
| minor | docs/schema.md:12–13 | The schema omits `language_count`, although it is the main coverage/nearest/transfer filter and is present on Model and Dataset. The count is the normalized unique ISO-code set size, not a preserved raw card-tag count. | Document the property, normalization, missing-value behavior, and threshold semantics for agents. |
| minor | src/main.rs:42–85; README.md:67–137 | Several implemented controls are absent from the README: build `--dialects`, fetch `--out` and `--limit` (default cap 5,000 per tag), nearest `-k` (10), and transfer `--max-distance` (6). The task aliases beyond ASR are also not explained. | Add a concise command/flag reference and ingestion limits, including task normalization. |
| minor | src/main.rs:269–275 | Table output silently cuts every cell at 60 characters, including model IDs and tree paths. The Luganda model listing contains IDs that cannot be copied into `lineage`; nearest paths are visibly incomplete without a marker. | Wrap important identifiers/paths or mark truncation and make the JSON route explicit beside these examples. |
| minor | src/db.rs:88–98 | The converter comment says graph entities become property maps; they fall through to display strings. `query "MATCH (m:Model {id:'Sunbird/SunflowerASR-51-african-languages'}) RETURN m" --json` returns a string for `m`, not a JSON object. | Implement explicit node/relationship conversion or document the actual JSON contract and correct the comment. |

## Build and test check

Ran in the requested order, with Rust `1.100.1 (20ddd0171 2026-11-25)`:

| Command | Result |
|---|---|
| `cargo build --release` | PASS; cached release build, Cargo reported 0.33 s. This was not a clean-machine timing test. |
| `cargo test --release` | PASS; 4 integration tests, 0 failures; no unit or doctests. |
| `cargo clippy --release --all-targets` | PASS; no warnings; 12.39 s. |
| `cargo fmt --check` | PASS; exit 0, no output. |

There were no failures in these four commands to quote. The README’s 5–10 minute first-build estimate and 3-second full Glottolog build estimate were not verified.

## README command check

Commands were first run literally in zsh using the existing PATH and the unchanged store. Comments in the code blocks do not alter the commands.

| README command | Literal result |
|---|---|
| `git clone https://github.com/<you>/lingua-atlas && cd lingua-atlas` | FAIL, exit 1: `zsh:1: no such file or directory: you` |
| `cargo build --release` | PASS, 0.58 s wall time on repeat. |
| `./target/release/atlas stats` | PASS, 1.22 s. |
| `atlas find acholi` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas gaps --country UG --task asr` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas nearest laj --task asr` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas transfer --country UG --task asr` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas lineage <org/model>` | FAIL, exit 1: `zsh:1: parse error near '>'` |
| `atlas models lug --task asr` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas query "MATCH (t:Task) RETURN t.name"` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas build --glottolog ../glottolog-cldf/cldf` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas fetch-hf --countries UG,KE,TZ,RW,SS,CD --resolve-lineage` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `atlas build --hf data/raw/hf.jsonl` | FAIL, exit 127: `zsh:1: command not found: atlas` |
| `cargo test --release` | PASS again; 4 integration tests, 0.52 s wall time. |

To inspect functionality after those failures, reran the read commands with `./target/release/atlas` explicitly; these were follow-up diagnostics, not literal README successes:

| Invocation after binary-path correction | Result and wall time |
|---|---|
| `find acholi` | Exit 0 but no rows, 0.93 s. |
| `gaps --country UG --task asr` | 61 rows, 0.31 s. |
| `nearest laj --task asr` | Six relatives; Acoli first at distance 3, 0.29 s. |
| `transfer --country UG --task asr` | 30 candidates, 2.49 s. |
| `lineage Sunbird/asr-mms-salt` | BLOCKED, 0.26 s. |
| `lineage Sunbird/asr-whisper-large-v3-salt` | INCOMPLETE, 0.27 s. |
| `models lug --task asr` | 175 model rows, 0.27 s. |
| `query "MATCH (t:Task) RETURN t.name"` | Returned task names, 0.26 s. |

No successfully run README query exceeded 10 seconds. Did not execute `rustup update stable`, `curl -sSfL https://relatedb.ai/install.sh | bash`, or `git clone --depth 1 https://github.com/glottolog/glottolog-cldf ../glottolog-cldf`: these modify the toolchain, install software, or create a sibling checkout. Did not rerun build/fetch with a corrected binary path, since that would change the committed store/raw data. The Relate CLI is absent from PATH, so the supplied `relate serve --mcp stdio --database ./data/atlas.rl --read-only` configuration was not exercised. MCP compatibility is therefore unverified, not established by the Rust query tests.

## Findings numbers check

Ran all twelve combinations of:

```text
./target/release/atlas --json gaps --country COUNTRY --task asr --max-langs THRESHOLD
COUNTRY = UG, KE, TZ; THRESHOLD = 10, 50, 100, 200
```

Each completed in 0.31–0.36 s. Status counts use full JSON rows, not parsed/truncated tables. “PASS” below means agreement with the current implementation and committed snapshot; it does not resolve the commercial-eligibility issue above.

### Table 1 — raw counts vs targeted coverage

| Published row | Expected: languages / listed / covered | Actual | Check |
|---|---|---|---|
| Uganda | 61 / 52 (85%) / 16 (26%) | 61 / 52 (85%) / 16 (26%) | PASS |
| Kenya | 84 / 63 (75%) / 13 (15%) | 84 / 63 (75%) / 13 (15%) | PASS |
| Tanzania | 143 / 84 (59%) / 9 (6%) | 143 / 84 (59%) / 9 (6%) | PASS |

Percentages rounded to the nearest whole percent reproduce. Listed/covered ratios are 3.25×, 4.85×, and 9.33×, respectively, within the summary’s “3 to 10” range.

### Table 2 — threshold sensitivity

Counts are ordered **COVERED / NON_COMMERCIAL_ONLY / MULTILINGUAL_ONLY / DATA_ONLY / NOTHING**. INCOMPLETE is **0 in all twelve runs**, although omitted as a column in the published table.

| Country | Threshold | Expected | Actual | Check |
|---|---:|---|---|---|
| Uganda | 10 | 9 / 10 / 33 / 0 / 9 | 9 / 10 / 33 / 0 / 9 | PASS |
| Uganda | 50 | 16 / 4 / 32 / 0 / 9 | 16 / 4 / 32 / 0 / 9 | PASS |
| Uganda | 100 | 16 / 4 / 32 / 0 / 9 | 16 / 4 / 32 / 0 / 9 | PASS |
| Uganda | 200 | 16 / 5 / 31 / 0 / 9 | 16 / 5 / 31 / 0 / 9 | PASS |
| Kenya | 10 | 11 / 2 / 50 / 2 / 19 | 11 / 2 / 50 / 2 / 19 | PASS |
| Kenya | 50 | 13 / 2 / 48 / 2 / 19 | 13 / 2 / 48 / 2 / 19 | PASS |
| Kenya | 100 | Not printed as a table row | 13 / 2 / 48 / 2 / 19 | PASS: agrees with the stated default/bracketing claim |
| Kenya | 200 | 13 / 2 / 48 / 2 / 19 | 13 / 2 / 48 / 2 / 19 | PASS |
| Tanzania | 10 | 8 / 1 / 75 / 17 / 42 | 8 / 1 / 75 / 17 / 42 | PASS |
| Tanzania | 50 | 9 / 1 / 74 / 17 / 42 | 9 / 1 / 74 / 17 / 42 | PASS |
| Tanzania | 100 | Not printed as a table row | 9 / 1 / 74 / 17 / 42 | PASS: agrees with default table 1 |
| Tanzania | 200 | 9 / 2 / 73 / 17 / 42 | 9 / 2 / 73 / 17 / 42 | PASS |

Additional numerical claims:

| Claim | Expected | Actual | Check |
|---|---|---|---|
| UG new coverage, threshold 10→50 | Seven NON_COMMERCIAL_ONLY→COVERED | Six such transitions: Amba (Uganda), Ruuli, Lendu, Konzo, Tooro, Chiga; plus Masaaba MULTILINGUAL_ONLY→COVERED | **FAIL: starting status; total seven is correct** |
| Those seven linked to the Sunflower model | Seven | All seven are covered by `Sunbird/SunflowerASR-51-african-languages`; normalized language_count 50 | PASS |
| Changes from threshold 50→200 | Rundi only | Rundi moves MULTILINGUAL_ONLY→NON_COMMERCIAL_ONLY in UG and TZ; none in KE | PASS |
| Broad-only percentage ranges, all thresholds | UG 51–54%; KE 57–60%; TZ 51–52% | UG 50.82–54.10%; KE 57.14–59.52%; TZ 51.05–52.45%, giving the stated whole-percent ranges | PASS |
| Summary’s only-1,000+ cohort versus broad-only table cohort | The summary uses 1,000+; table counts models above each threshold | At default: strictly only-1,000+ is UG 28 (46%), KE 34 (40%), TZ 62 (43%); broad-only is 32 (52%), 48 (57%), 74 (52%). Verified using minimum ASR model language_count per language. | **Definition mismatch**; “about half” is qualitative, but the table does not measure that cohort |
| UG NOTHING endangerment counts | One extinct, one nearly extinct, one moribund | Early East African Pidgin Arabic / Nyang'i / Soo respectively | PASS |

### Table 3 — fragile coverage

| Published row | Expected | Actual | Check |
|---|---|---|---|
| One publisher | Adhola, Masaaba, Lugbara, Teso | Same four; each has targeted_publishers=1 | PASS |
| One commercially usable targeted model | Adhola, Masaaba, Amba, Ruuli, Lendu, Konzo, Tooro, Chiga | Same eight (stored name “Amba (Uganda)”); each has targeted_commercial=1 | PASS under own-license definition |
| Four or more publishers | Acoli (4), Nyankole (9), Kinyarwanda (33), Ganda (45), Swahili (482) | Exact names/counts | PASS |
| Nubi explanation | 17 targeted models, 1 publisher, all non-commercial | 17 / 1; all 17 raw records have CC-BY-NC-4.0 | PASS |

Eight of sixteen covered languages have one qualifying commercial model, reproducing “half.” Publisher counts include all targeted publishers, not just publishers of commercially usable models; the findings table’s “One publisher” label itself does not claim otherwise.

### Table 4 — license inheritance

| Published row | Expected | Actual | Check |
|---|---|---|---|
| `Sunbird/asr-mms-salt` | Own CC-BY-NC-4.0; BLOCKED; `facebook/mms-1b-all` CC-BY-NC-4.0 | Exact agreement | PASS |
| `Sunbird/asr-whisper-large-v3-salt` | Own MIT; INCOMPLETE; `jq/whisper-large-v3-salt-plus-xog-myx-kin-swa` unknown | Exact agreement; `Sunbird/salt` also appears with CC-BY-SA-4.0 and commercial=true | PASS |

### Table 5 — transfer candidates

Ran `./target/release/atlas transfer --country UG --task asr` and compared every published pair.

| Uncovered language | Expected nearest / distance | Actual | Check |
|---|---|---|---|
| Aringa | Lugbara / 2 | Lugbara / 2 | PASS |
| Bari | Kuku / 2 | Kuku / 2 | PASS; source models are non-commercial |
| Nyoro | Tooro / 2 | Tooro / 2 | PASS |
| Nande | Konzo / 2 | Konzo / 2 | PASS |
| Lango | Acoli / 3 | Acoli / 3, stored target “Lango (Uganda)” | PASS |
| Kumam | Acoli / 3 | Acoli / 3 | PASS |
| Karamojong | Teso / 3 | Teso / 3 | PASS |
| Rundi | Kinyarwanda / 3 | Kinyarwanda / 3 | PASS |
| Gwere | Ganda / 4 | Ganda / 4 | PASS |

The extra prose example Gungu→Logooli / 3 also reproduces. Transfer returns 30 rows out of 45 languages without COVERED status; 16 returned rows have distance 2 or 3. This supports the limited “most”/“usually” statement for this country and implementation, not measured transfer performance.

## Source and query audit

Read every Rust file in src/, the complete tests/atlas.rs, and all files under tests/fixtures/. No production `unwrap()`, `expect()`, `panic!`, TODO or unimplemented macro was found; test unwraps are assertions/setup. The classification-chain indexing is guarded against an empty input value and split always produces an element. No definite real-data panic or dead-code defect was identified. Clippy reported none, although that does not prove every public library item is externally used.

GAPS uses DISTINCT artifact IDs and publishers; the current store has no model with COVERS but missing language_count, no stub model with COVERS, no artifact with more than one license, and no languoid with multiple parents. The actual country runs preserve NOTHING and DATA_ONLY rows, so an OPTIONAL MATCH/null-elimination failure was not observed. Missing language_count would fail the targeted test and could be presented as MULTILINGUAL_ONLY; this is a documented-data-contract gap, not an observed snapshot defect. Unknown own licenses become INCOMPLETE and unknown/stub lineage artifacts are not treated as CLEAR.

`atlas query` passes arbitrary Cypher to Relate, but its branch opens the database through `Store::open(..., true)` (src/main.rs:179,211; src/db.rs:35–36). The existing persistence test actually rejects CREATE on a temporary read-only store. Relate 1.4.0’s cached source also has a shared `ensure_writable` commit gate refusing read-only handles. No store-write bypass was found. No write statement was attempted against the committed store, and arbitrary procedure/export side effects were not exhaustively tested.

Error chains generally retain causes: a deliberately invalid `query "NOT CYPHER"` exited 1 with the query context followed by `Caused by:` and the syntax error/caret. `read_jsonl` does not add the JSONL record number to parse errors (src/huggingface.rs:279–281). Fetch reports failed languages, but it still returns a successful process outcome when individual languages fail; strict completeness is not enforced (src/main.rs:159–176). Its lineage resolver follows missing base models for three rounds and never fetches missing training datasets; remaining dependencies stay stubs. Those limits should be explicit in the reproducibility documentation.

## Documentation and capabilities check

- Storage mode and justification: present at README.md:25–37; code actually uses embedded Relate 1.4.0 and opens the single file. Data model and default store location are present. Setup instructions exist but are broken as described above.
- All ten advertised CLI subcommands exist. Global `--store`, `--json`, `--max-langs`, `--fresh`, countries and lineage resolution are implemented. Missing flag documentation is listed above. `--max-langs` counts only models at or below the threshold; when set below 10, MODELS can still label an excluded model “dedicated.” The tested thresholds 10/50/100/200 do not hit that inconsistency.
- README capabilities for constraints/indexes, parameterized batched UNWIND, variable-length paths, shortestPath, EXISTS and CALL subqueries have direct code implementations and run through actual Relate in the tests/CLI. The listed third-party crates match Cargo.toml. MCP is a separate Relate CLI configuration, not an implementation or dependency shipped by this binary; runtime verification remains outstanding.
- Graph labels/properties/edges otherwise match docs/schema.md. The family count includes all `level='family'` subgroups, not just top-level families. 8,623 languages + 4,879 family-level languoids = the stated 13,502; Glottolog edges are 13,074 CHILD_OF + 11,321 SPOKEN_IN = 24,395, consistent with “24,000+.” The total graph additionally has 708,576 relationships.
- Self-reported metadata, genealogy-versus-performance, no model weights/dataset contents, and country-limited fetching are reflected in the implementation. License triage is disclosed, but that limitation does not correct the inconsistent commercial metric or the incorrect CC-BY-ND classification. Generic ISO macrolanguage mappings in src/codes.rs also make assumptions beyond merely copying tags.
- The coverage denominator includes sign languages: UG has Ugandan Sign Language, KE has Kenya-Somali Sign Language and American Sign Language, TZ has Tanzanian Sign Language. They appear in ASR gap output. Document this denominator issue alongside extinct/cross-border inclusion; these rows do not establish actionable speech-recognition demand.
- The unmapped umbrella-code limitation is supported: no Language node with ISO `luy`, `kln` or `orm` exists. Dialects are skipped by default and `--dialects` does not add the Language label, so coverage queries still operate at language level.
- Vector search, a browser explorer, and a global ISO build are explicitly roadmap items. No implementation of the first two or global ingestion is present; they must not be counted as current capabilities.

## Hackathon compliance check

Evaluated against the requirements supplied with this review, not an independently fetched full Devpost ruleset.

| Requirement/check | Result |
|---|---|
| Public repository | PASS: `gh repo view yigagilbert/lingua-atlas --json nameWithOwner,isPrivate,url,repositoryTopics` returned isPrivate=false. |
| Exact GitHub topic `relate` | **FAIL**: repositoryTopics=null. |
| README names/justifies mode | PASS: single file, persistence, portability, and no server explained. |
| README graph model/store location | PASS: sections present, default `data/atlas.rl`. |
| Judge can clone/build/query without asking | **FAIL as written**: placeholder clone URL and uninstalled bare `atlas` examples. Building and reading the existing checkout using the explicit binary works. A fresh clone was not performed. |
| Persistent store committed | PASS: actual Git blob, not an LFS pointer, and working copy bytes equal HEAD. |
| Relate actually running | PASS: compiled relate 1.4.0; persistent-store queries and tests executed. |
| LICENSE file | **FAIL**: none tracked. |
| AI-use statement | **FAIL**: unfilled placeholder. |
| `ls -lh data/atlas.rl data/raw/hf.jsonl` | `73M` and `12M`, respectively; exact sizes 76,840,960 and 12,565,500 bytes. Both below the supplied 100 MB file limit. |
| Snapshot consistency | Store and raw data match committed blobs. 16,829 raw model records contain 16,799 distinct IDs (30 duplicate records); all distinct raw models are non-stub graph models and their final normalized language counts match. 5,710 datasets; 2,723 additional stubs. No synthetic `example-org` records were used in the committed raw input. |
| Secrets/tokens | No actual credential found in the scoped scan described below; absence cannot be certified. |

The first restricted-network `gh` attempts failed verbatim:

```text
error connecting to api.github.com
check your internet connection or https://githubstatus.com
```

Read-only network access then succeeded. Its relevant outputs were:

```json
{"repositoryTopics":null}
{"isPrivate":false,"nameWithOwner":"yigagilbert/lingua-atlas","repositoryTopics":null,"url":"https://github.com/yigagilbert/lingua-atlas"}
```

Secrets scan: inspected all 38 historical blobs (180,785,916 bytes) reachable from local branches, remote-tracking branches and tags, plus 27 current working files excluding `.git` and `target`. Searched for HF, GitHub, OpenAI and AWS credential signatures, private-key headers, credential URLs and quoted secret assignments. The only matches were `sk-...` substrings inside ordinary Hugging Face artifact names/URLs containing words such as “task,” “mask,” and “Dusk”; contexts were checked and were false positives. Gitleaks and TruffleHog are not installed. An initial scan including private Codex capture refs was stopped because those refs include thousands of build-artifact objects; those private refs and unreachable/reflog-only objects were not exhaustively scanned. This is a scoped signature check, not proof that every possible secret is absent.

## Git history check

Ran the requested `git log --format='%H %an %s%n%b'`. Published main history has five commits:

```text
a686d3749186bb0430adfb7743e420d6d8858675 gilbertyiga Add findings: coverage, threshold sensitivity, licence inheritance, transfer
a5e37d9261201a704124445c2b342e8e9669c8ae gilbertyiga Classify models as dedicated, regional or broad; count publishers
99280d935ede53807befdd3544d6960fe7c80acf gilbertyiga Separate dedicated from broad multilingual coverage; add models and query commands
999aa8e1c3a8de82d5ae9a9163d1c2524fedf6d4 gilbertyiga Initial atlas: Glottolog loader, Hugging Face loader, query pack and CLI
a8c4211f53c807ef427adeddf4862344e82bb862 Yiga Gilbert Initial commit
```

No commit body is present in those entries. A case-insensitive `git log --all` scan covering authors, committers, subjects and bodies found no `Co-Authored-By`, ChatGPT, OpenAI, Claude, Anthropic, Copilot, Codex, Gemini, AI-assist or generated-by attribution. No commit needs to be flagged for the requested attribution check. This checks Git metadata, not the actual origin of the code. The local main and origin/main references point to the reviewed HEAD.

## Judging assessment

These are three evidence-based weaknesses per criterion and the corresponding competitive bar; they are review judgments, not claims about an actual competing submission.

| Criterion | Three weakest points | What a competing entry would do better |
|---|---|---|
| Relate and connected context — 30 | (1) Coverage ignores the connected license context that lineage exposes. (2) Lineage stops at eight hops without reporting incompleteness. (3) The claimed agent/MCP route has no exercised integration in the repo; the browser/vector workflows remain roadmap text. | Make license context change coverage and transfer decisions, expose provenance and traversal limits, and demonstrate one complete agent workflow against the delivered store. |
| Functionality and completeness — 25 | (1) Literal quickstart/query examples fail. (2) Fetch refresh and additive rebuild cannot faithfully replace changed facts. (3) Four tests cover fixture library paths, but no CLI walkthrough, refresh/reconciliation, long-lineage, or coverage-versus-inheritance regression is present. | Deliver a tested first-run command path and repeatable fresh build, then regression-test updates and the edge cases that change conclusions. |
| Usefulness — 20 | (1) Commercial coverage counts include blocked models. (2) Bari’s transfer suggestion is entirely non-commercial and commercially unserved languages with targeted models are omitted. (3) The code has no performance/evaluation data, and ASR denominators include sign languages; existence and distance alone do not select a deployable model. | Give users actionable, task-appropriate candidates with license verdicts, exclusion reasons, evaluation evidence where available, and explicit denominator choices. |
| Documentation and reproducibility — 15 | (1) Required topic/AI statement and actual LICENSE are unfinished. (2) Source revision and full offline inputs are unavailable. (3) The first-use examples, threshold-transition prose and schema/flag reference are incomplete or wrong. | Supply a clean-room-tested README, immutable source manifest, complete disclosure/license material, and a generated numerical report tied to snapshot checksums. |
| Creativity — 10 | (1) The three ranking ideas currently reduce to existence counts, tree distance and license walks. (2) Transfer has no evidence beyond family proximity and does not incorporate the available license chain. (3) The proposed vector/browser extensions are absent, so they add no demonstrated originality. | Turn these connections into a concrete decision workflow—for example, an explained, license-aware transfer shortlist with an evaluated example—and demonstrate that workflow end to end. |

## Top 5 improvements by expected score gain per hour

Ranked for roughly eight working days. Effort bands are planning estimates, not measured implementation times or promised judging points.

| Rank | Improvement | Estimated effort | Expected score leverage |
|---|---|---|---|
| 1 | Finish eligibility and first-run documentation: topic `relate`, real clone URL, explicit binary path/install step, concrete lineage/find examples, accurate AI-use statement, LICENSE. Validate every read example from a clean clone. | 1–2 h | Highest: removes immediate eligibility/judge-access failures and recovers documentation/completeness credit. |
| 2 | Reconcile license-aware coverage and transfer: own versus inherited verdicts, commercial-source filtering, explicit inclusion of commercial gaps, corrected CC-BY-ND treatment, and complete-or-INCOMPLETE lineage traversal. Add focused regressions and regenerate findings. | 6–10 h | High across the 30-point connected-context, 25-point functionality and 20-point usefulness criteria; makes the graph’s central context affect decisions. |
| 3 | Make refresh and rebuilding deterministic: explicit refresh mode, replace changed records, build into a fresh store, pin Glottolog, publish source/fetch/checksum metadata and an exact reproduction command. | 5–8 h | High: fixes silent stale-data behavior and makes claimed reproducibility reviewable. |
| 4 | Automate the existing evidence: snapshot smoke checks for all CLI commands and all findings rows; fix the six-versus-seven transition prose; document flags, limits, language_count, denominators and truncation. | 3–5 h | Medium-high documentation/completeness gain for limited implementation work; prevents report drift. |
| 5 | Produce one complete judge-facing decision example using the corrected logic: country gap → excluded/eligible models → nearest usable relative → provenance/license chain, with a short recorded or scripted demo. Exercise the advertised MCP configuration if it remains claimed. | 4–6 h | Medium: demonstrates usefulness and connected context, and gives creativity a concrete outcome. Prioritize this over the unimplemented vector/browser roadmap. |

## Review integrity and limits

Only REVIEW.md was intentionally authored. No source, data, documentation input, commit, branch, topic or remote setting was changed; nothing was committed or pushed. Cargo generated ordinary build/test artifacts and tests wrote temporary stores. At the start, the working tree already had a modified `.DS_Store` and untracked `.gitignore`, `gaps.log`, and `target/`; these were left in place.

Store SHA-256 before review: `aa2846bd664c8ae5b5ea5734ad84cd87d3def7c638ec68b0b03c3b2f51d2e44e`.
Raw HF SHA-256 before review: `18e11883ceeb0226cfd97e5ebb951a491c963f1e2b5c5613d208fc25baf507b0`. Both hashes were rechecked after the review and are unchanged.

No fresh full-source build, live HF refresh, full Glottolog rebuild, Relate CLI/MCP run, real model inference, or independently fetched full hackathon-rules review was performed. Findings that follow only from source inspection are identified as such above; no update mutation was used to test them.
