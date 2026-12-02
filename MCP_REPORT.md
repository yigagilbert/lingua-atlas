# MCP verification report

Verified 2 December 2026. Relate MCP works against the unchanged snapshot. Check 4a
fails as an exact comparison because `atlas find` also searches name substrings; 4b–4d
and all six documented recipes pass. Claude Code loads the project config, but its server
approval is pending, so a Claude agent's query round trip remains unverified.

## Installation and serve command

Ran the [official installer](https://relatedb.ai):

```bash
curl -sSfL https://relatedb.ai/install.sh | bash
```

The release signature verified and `relate-darwin-arm64: OK` confirmed its checksum.
Installed binary: `/Users/sunbird/.local/bin/relate` (`~/.local/bin/relate`).
`relate --version`, invoked by its absolute path, returned:

```text
Relate v1.5.0
License: Apache 2.0 (binary)
```

Working serve command, from the repository root:

```bash
export PATH="$HOME/.local/bin:$PATH"
relate serve --mcp stdio --database ./data/atlas.rl --read-only
```

`relate serve --help` confirms each flag: `serve` hosts the store, `--mcp stdio` selects
newline-delimited JSON-RPC on stdin/stdout, `--database` accepts a single `.rl` file, and
bare `--read-only` opens a frozen existing snapshot without a writer lease. No flag
correction was needed. The installer did not add its directory to PATH; the export above
is for the current shell, with no profile edit. The smoke test uses the absolute binary.
The project's embedded crate remains Relate 1.4; the installed CLI is 1.5.0. The read-only
comparisons below verify this combination against this store.

## Protocol and exposed tools

Sent `initialize` (protocol `2025-03-26`), then `notifications/initialized`, then
`tools/list`, using Python's standard library. Initialization returned:

```json
{
  "protocolVersion": "2025-03-26",
  "capabilities": {
    "tools": {}
  },
  "serverInfo": {
    "name": "relate-mcp",
    "version": "1.5.0"
  }
}
```

Exactly two tools were exposed; no `write_cypher` tool. Their actual input schemas:

```json
[
  {
    "name": "read_cypher",
    "inputSchema": {
      "type": "object",
      "properties": {
        "statement": {
          "type": "string",
          "description": "The Cypher statement."
        },
        "parameters": {
          "type": "object",
          "description": "The statement's parameters; a `rows` array feeds `$rows`.",
          "default": {}
        },
        "timeout_seconds": {
          "type": "number",
          "description": "The statement's time budget in seconds; it replaces the server default. 0 asks for no bound (a server ceiling may still apply). A statement over its budget is cancelled."
        }
      },
      "required": [
        "statement"
      ]
    }
  },
  {
    "name": "get_schema",
    "inputSchema": {
      "type": "object",
      "properties": {
        "sample_size": {
          "type": "integer",
          "description": "The sample size used to infer the graph schema. Larger samples are slower, but more accurate. Smaller samples are faster, but might miss information. -1 samples the whole graph."
        }
      }
    }
  }
]
```

`read_cypher` returns a JSON envelope in its text content; comparisons use its `rows`,
not elapsed times, plans or diagnostic notifications. `get_schema({"sample_size":100})`
was also called successfully. It returned Country, Dataset, Language, Languoid, License,
Model and Task schema entries, including Model.base_verdict. Sampling omitted some
relationship information, including CHILD_OF; the agent guide warns against treating
sampled absence as proof. MCP stdout contained protocol JSON; banners went to stderr.
Closing stdin shut the server down with exit 0.

## Step 4a — language lookup: FAIL (exact comparison)

MCP query:

```cypher
MATCH (l:Language {iso:'laj'}) RETURN l.name AS name
```

Actual MCP rows:

```json
[
  {
    "name": "Lango (Uganda)"
  }
]
```

Actual `./target/release/atlas find laj` output:

```text
glottocode  name            level     iso  countries
----------  --------------  --------  ---  ---------
lang1324    Lango (Uganda)  language  laj  UG
khal1270    Khalaj          language  kjf  IR > AZ
turk1303    Khalaj Turkic   language  klj  IR
```

Even after projecting just the name column, the row sets differ. `find` is a name
substring/ISO/glottocode search, not an exact ISO-only query. No extra CLI rows were
filtered out to manufacture a pass. Running the exact MCP Cypher through
`./target/release/atlas --json query` returns precisely `[{"name":"Lango (Uganda)"}]`.
No application search behavior was changed in this MCP task.

## Step 4b — full GAPS: PASS

Sent the complete GAPS constant extracted directly from src/queries.rs with
`{"country":"UG","task":"asr","max_langs":100,"speech":true}` using the tool's
`parameters` object. Compared against
`./target/release/atlas --json gaps --country UG --task asr`.
All **60 rows and every returned column match**, ignoring row order only. Actual status
counts (identical on both sides):

```json
{
  "COVERED": 7,
  "INCOMPLETE": 9,
  "MULTILINGUAL_ONLY": 32,
  "NON_COMMERCIAL_ONLY": 4,
  "NOTHING": 8
}
```

DATA_ONLY is 0. Actual per-language output, reduced to the requested status comparison
(the full rows are emitted by the smoke script):

| Glottocode | Language | MCP status = CLI status |
|---|---|---|
| acol1236 | Acoli | COVERED |
| adho1243 | Adhola | COVERED |
| alur1250 | Alur | MULTILINGUAL_ONLY |
| amba1263 | Amba (Uganda) | INCOMPLETE |
| arin1244 | Aringa | MULTILINGUAL_ONLY |
| bari1284 | Bari | MULTILINGUAL_ONLY |
| buku1249 | Bukusu | NON_COMMERCIAL_ONLY |
| chig1238 | Chiga | INCOMPLETE |
| didi1258 | Didinga | MULTILINGUAL_ONLY |
| earl1245 | Early East African Pidgin Arabic | NOTHING |
| gand1255 | Ganda | COVERED |
| gung1250 | Gungu | MULTILINGUAL_ONLY |
| gwer1238 | Gwere | MULTILINGUAL_ONLY |
| haya1250 | Haya | MULTILINGUAL_ONLY |
| hema1238 | Hema | MULTILINGUAL_ONLY |
| ikkk1242 | Ik | MULTILINGUAL_ONLY |
| kakw1240 | Kakwa | MULTILINGUAL_ONLY |
| kara1483 | Karamojong | MULTILINGUAL_ONLY |
| keli1248 | Keliko | MULTILINGUAL_ONLY |
| keny1278 | Kenyi | NON_COMMERCIAL_ONLY |
| khay1238 | Khayo | NOTHING |
| kiny1244 | Kinyarwanda | COVERED |
| konz1239 | Konzo | INCOMPLETE |
| kuku1285 | Kuku | NON_COMMERCIAL_ONLY |
| kuma1275 | Kumam | MULTILINGUAL_ONLY |
| kups1238 | Kupsabiny | MULTILINGUAL_ONLY |
| lang1324 | Lango (Uganda) | MULTILINGUAL_ONLY |
| lang1322 | Lango-Logire-Logir | NOTHING |
| lend1245 | Lendu | INCOMPLETE |
| lugb1240 | Lugbara | INCOMPLETE |
| madi1260 | Ma'di | MULTILINGUAL_ONLY |
| masa1299 | Masaaba | INCOMPLETE |
| mvub1239 | Mvuba | MULTILINGUAL_ONLY |
| nand1264 | Nande | MULTILINGUAL_ONLY |
| ndoo1242 | Ndo | MULTILINGUAL_ONLY |
| ngit1239 | Ngiti | MULTILINGUAL_ONLY |
| nubi1253 | Nubi | NON_COMMERCIAL_ONLY |
| nyam1277 | Nyambo | NOTHING |
| nyan1313 | Nyang'i | NOTHING |
| nyan1307 | Nyankole | COVERED |
| nyol1238 | Nyole | MULTILINGUAL_ONLY |
| nyor1246 | Nyoro | MULTILINGUAL_ONLY |
| orop1234 | Oropom | NOTHING |
| otuh1238 | Otuho | MULTILINGUAL_ONLY |
| poko1263 | Pökoot | MULTILINGUAL_ONLY |
| rund1242 | Rundi | MULTILINGUAL_ONLY |
| ruul1235 | Ruuli | INCOMPLETE |
| saam1283 | Saamia | MULTILINGUAL_ONLY |
| saba1262 | Sabaot | MULTILINGUAL_ONLY |
| soga1242 | Soga | COVERED |
| sooo1256 | Soo | NOTHING |
| sout2828 | Southern Ma'di | MULTILINGUAL_ONLY |
| suba1238 | Suba | MULTILINGUAL_ONLY |
| swah1253 | Swahili | COVERED |
| syan1242 | Syan | NOTHING |
| tali1258 | Talinga-Bwisi | MULTILINGUAL_ONLY |
| teso1249 | Teso | INCOMPLETE |
| toor1238 | Tooro | INCOMPLETE |
| topo1242 | Toposa | MULTILINGUAL_ONLY |
| turk1308 | Turkana | MULTILINGUAL_ONLY |

## Step 4c — Sunflower verdict: PASS

```cypher
MATCH (m:Model {id:'Sunbird/SunflowerASR-51-african-languages'})
RETURN m.base_verdict AS verdict
```

Actual MCP output: `[{"verdict":"INCOMPLETE"}]`. Actual
`./target/release/atlas lineage Sunbird/SunflowerASR-51-african-languages` output:

```text
base-model chain: INCOMPLETE   (decides commercial coverage)
training data:    INCOMPLETE   (advisory)

artifact                                            role           depth  stub   license     commercial  derivatives
--------------------------------------------------  -------------  -----  -----  ----------  ----------  -----------
Sunbird/SunflowerASR-51-african-languages           base model     0      false  apache-2.0  true        true
huwenjie333/whisper-v3-ft-af51-0903                 base model     1      true
huwenjie333/speech-cer-filtered-0.4-full            training data  1      true
huwenjie333/speech-cer-filtered-0.4-top200-cer-gap  training data  1      true
```

The MCP verdict equals the CLI's base-chain verdict; the training-data verdict is
separate and advisory.

## Step 4d — write refusal: PASS

Called `read_cypher` with `{"statement":"CREATE (:X)"}`. Actual response:

```json
{
  "content": [
    {
      "type": "text",
      "text": "Only MATCH queries are allowed for read-query"
    }
  ],
  "isError": true
}
```

`MATCH (n:X) RETURN count(n) AS count` returned `[{"count":0}]` both before and after.
The read tool rejected the statement; this is not evidence of a write attempt reaching
the database engine. The server itself was opened read-only throughout, and data hashes,
file sizes and modification times stayed unchanged.

## Claude Code config check

Added project-scoped `.mcp.json`, with command `${HOME}/.local/bin/relate` and the verified
arguments including the relative `./data/atlas.rl`. Claude Code supports this command
variable expansion ([official MCP docs](https://code.claude.com/docs/en/mcp#environment-variable-expansion-in-mcp-json));
actual startup through Claude remains untested until approval.
`claude mcp list` exited 0 and reported:

```text
Checking MCP server health…

magic: npx -y @21st-dev/magic@latest - ✘ Failed to connect — MCP server "magic" connection timed out after 30000ms
lingua-atlas: ${HOME}/.local/bin/relate serve --mcp stdio --database ./data/atlas.rl --read-only - ⏸ Pending approval (run `claude` to approve)
```

`claude mcp get lingua-atlas` confirmed `Scope: Project config (shared via .mcp.json)`,
`Type: stdio`, the command and all arguments. The unrelated pre-existing `magic` entry
was attempted by the requested listing; it was not added or changed. No project trust approval, global client setting, or system setting was changed. To finish the client-specific test, run `claude` in
this repo, approve this project server, and ask it to use the tested recipes. No Claude
agent message or inference was run here.

## Six agent recipes

The smoke script extracts the exact parameter/query fences in docs/agent.md, calls each
through MCP, and compares full rows with the CLI. CLI queries are read-only. For the two
recipes without dedicated subcommands, scalar parameters are inlined into `atlas query`.

| Recipe | Result | Actual output summary | CLI comparison |
|---|---|---|---|
| coverage | PASS | 60 languages; 7 COVERED, 9 INCOMPLETE, 4 NON_COMMERCIAL_ONLY, 32 MULTILINGUAL_ONLY, 8 NOTHING | gaps |
| models | PASS | 175 Luganda ASR model rows, with kind and base_chain | models |
| lineage | PASS | 2 base-chain rows: Sunbird/asr-mms-salt and facebook/mms-1b-all; BLOCKED | lineage.base_chain |
| nearest | PASS | Acoli (distance 3, 16 models); Luo (5, 18); Adhola (5, 1); Masai (11, 26) | nearest --commercial |
| incomplete | PASS | 1 group: Masaaba; Sunflower root; huwenjie333/whisper-v3-ft-af51-0903 cause; stub=true, license=null | query, independently checked via gaps + models + lineage |
| blocked | PASS | 76 rows; Bateesa/mms-300m-ugandan declares apache-2.0 but base_verdict=BLOCKED | query, plus Bateesa lineage verdict |

The lineage recipe was also run for `Yobenboben/QwQ-32B-Brh`: 37 unique base-model
rows through depth 9, exactly matching the CLI, verifying an existing chain beyond
eight hops without modifying the store.

Recipe 5 deliberately follows “only targeted models have INCOMPLETE chains” literally:
every targeted model must be INCOMPLETE. That returns Masaaba, not all nine languages with
the broader GAPS status INCOMPLETE (which permits blocked alternatives). The guide states
this distinction and groups by both the targeted model and missing/unlicensed ancestor.

## Files changed

- README.md — verified MCP setup, client routes, tools, capabilities and current limitations.
- .mcp.json — project-scoped read-only stdio configuration.
- scripts/mcp_smoke.py — stdlib JSON-RPC client, discovery, four requested checks, six recipe
  comparisons, write refusal and before/after data-integrity assertions.
- docs/agent.md — store rules, six tested parameterized Cypher recipes and verified results.
- MCP_REPORT.md — this report.

No source code or files under data/ were changed. Existing unrelated working-tree files
were left in place. No commit, push or git-config change was made. Only the Relate CLI
installer was explicitly run; no MCP skill installer or additional explicit software-install
command was run.
The existing unrelated magic entry's npx command was launched by `claude mcp list` as
shown above; whether that client attempted a package download was not verified.

## Reproduce and remaining failures

```bash
cargo build --release
python3 scripts/mcp_smoke.py
```

The build passed. The smoke script prints JSON including actual rows and input schemas,
then **exits 1 because check 4a fails**; all six recipe checks and the other three checks
pass. This exit is intentional and is not hidden as a successful full smoke run.
`python3 scripts/mcp_smoke.py --discover` exits 0 for initialization/tool discovery alone.
The initial restricted-network installer download failed with `curl: (6) Could not
resolve host: relatedb.ai`; read/download access with network permission then succeeded.
The installed CLI printed a feedback-not-enabled hint; no feedback configuration was
changed and nothing was submitted.

Claude Code approval and an actual Claude agent round trip remain outstanding. No other
MCP clients were exercised. No graph index remedies suggested by query notifications were
executed, and no store rebuild/refresh was run.

Integrity: all six data files have the same paths, sizes, modification times and SHA-256
hashes as before the first server start. data/atlas.rl remains 73,248,768 bytes with SHA-256
`1537a0f91921c676055b038d8f6e91483bf0e4dd16bc599bed082b7c809a0a32`.
