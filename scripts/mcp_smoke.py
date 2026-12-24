#!/usr/bin/env python3
"""Exercise Relate MCP over stdio without opening a writable store (stdlib only)."""

import argparse
import hashlib
import json
from pathlib import Path
import queue
import re
import shutil
import subprocess
import threading
import time

ROOT = Path(__file__).resolve().parents[1]


def query_constant(name):
    source = (ROOT / "src/queries.rs").read_text()
    match = re.search(r'pub const ' + re.escape(name) + r': &str = r#"(.*?)"#;',
                      source, re.S)
    if not match:
        raise ValueError(f"Missing query constant: {name}")
    return match.group(1).strip()


def inline_parameters(statement, parameters):
    """atlas query has no parameter flag; bind scalar recipe examples as literals."""
    def replace(match):
        value = parameters[match.group(1)]
        if isinstance(value, str):
            return "'" + value.replace("\\", "\\\\").replace("'", "\\'") + "'"
        return json.dumps(value)
    return re.sub(r"\$([A-Za-z_][A-Za-z_0-9]*)", replace, statement)


def atlas(*arguments):
    process = subprocess.run([str(ROOT / "target/release/atlas"), *arguments],
                             cwd=ROOT, capture_output=True, text=True, timeout=45)
    if process.returncode:
        raise RuntimeError(f"atlas {arguments}: {process.stderr}")
    return process.stdout


def atlas_json(*arguments):
    return json.loads(atlas("--json", *arguments))


def same_rows(left, right):
    # Cypher does not order rows tied on all ORDER BY keys.
    encode = lambda row: json.dumps(row, sort_keys=True, ensure_ascii=False)
    return sorted(map(encode, left)) == sorted(map(encode, right))


def tool_result(response):
    if "error" in response:
        raise RuntimeError(json.dumps(response["error"]))
    result = response["result"]
    if result.get("isError"):
        raise RuntimeError(json.dumps(result))
    return json.loads(result["content"][0]["text"])


def read(client, statement, parameters=None):
    response = client.request("tools/call", {
        "name": "read_cypher", "arguments": {
            "statement": statement, "parameters": parameters or {},
        },
    })
    envelope = tool_result(response)
    if envelope.get("error"):
        raise RuntimeError(json.dumps(envelope["error"]))
    return envelope["rows"]


def core_checks(client):
    checks = {}
    # Like with like: the same exact-ISO Cypher through MCP and through `atlas query`.
    exact = "MATCH (l:Language {iso:'laj'}) RETURN l.name AS name"
    name = read(client, exact)
    exact_cli = atlas_json("query", exact)
    found = atlas_json("find", "laj")
    checks["4a_language"] = {
        "pass": same_rows(name, exact_cli) and len(name) == 1,
        "statement": exact, "mcp": name, "cli": exact_cli,
        # Informational, not part of the pass condition: `find` is a lookup that also
        # matches name substrings, so it can return more rows than an exact ISO match.
        "note": "`atlas find laj` also returns languages whose names contain 'laj'",
        "find_rows": found,
    }
    parameters = {"country": "UG", "task": "asr", "max_langs": 100, "speech": True}
    gaps = read(client, query_constant("GAPS"), parameters)
    cli_gaps = atlas_json("gaps", "--country", "UG", "--task", "asr")
    statuses = lambda rows: {row["glottocode"]: row["status"] for row in rows}
    checks["4b_gaps"] = {
        "pass": statuses(gaps) == statuses(cli_gaps) and same_rows(gaps, cli_gaps),
        "parameters": parameters, "rows": gaps,
        "status_matches": statuses(gaps) == statuses(cli_gaps),
        "all_columns_match": same_rows(gaps, cli_gaps),
    }
    model = "Sunbird/SunflowerASR-51-african-languages"
    verdict = read(client, "MATCH (m:Model {id:'" + model +
                   "'}) RETURN m.base_verdict AS verdict")
    lineage = atlas_json("lineage", model)
    checks["4c_verdict"] = {
        "pass": verdict == [{"verdict": lineage["base_chain_verdict"]}],
        "mcp": verdict, "cli": lineage, "cli_text": atlas("lineage", model),
    }
    before = read(client, "MATCH (n:X) RETURN count(n) AS count")
    refused = client.request("tools/call", {
        "name": "read_cypher", "arguments": {"statement": "CREATE (:X)"},
    })
    after = read(client, "MATCH (n:X) RETURN count(n) AS count")
    checks["4d_write_refused"] = {
        "pass": refused.get("result", {}).get("isError") is True and before == after,
        "response": refused, "before": before, "after": after,
    }
    return checks


def documented_recipes():
    source = (ROOT / "docs/agent.md").read_text()
    pattern = (r"<!-- recipe: ([a-z]+) -->.*?```json\n(.*?)\n```"
               r".*?```cypher\n(.*?)\n```")
    recipes = [(key, json.loads(parameters), statement)
               for key, parameters, statement in re.findall(pattern, source, re.S)]
    if [key for key, _, _ in recipes] != [
            "coverage", "models", "lineage", "nearest", "incomplete", "blocked",
            "speakers", "ready", "evals", "leverage", "training"]:
        raise ValueError("Expected exactly the eleven documented agent recipes")
    return recipes


def incomplete_from_cli(parameters):
    """Independent grouping using the dedicated gaps, models and lineage commands."""
    grouped = {}
    gaps = atlas_json("gaps", "--country", parameters["country"],
                      "--task", parameters["task"],
                      "--max-langs", str(parameters["max_langs"]))
    for language in gaps:
        if language["status"] != "INCOMPLETE":
            continue
        targeted = [model for model in atlas_json(
            "models", language["glottocode"], "--task", parameters["task"],
            "--max-langs", str(parameters["max_langs"]))
            if model["languages"] is not None
            and model["languages"] <= parameters["max_langs"]]
        if not targeted or not all(m["base_chain"] == "INCOMPLETE" for m in targeted):
            continue
        for model in targeted:
            chain = atlas_json("lineage", model["model"])["base_chain"]
            for cause in chain:
                if cause["stub"] or cause["commercial"] is None:
                    key = (model["model"], cause["artifact"], cause["stub"], cause["license"])
                    grouped.setdefault(key, set()).add(language["language"])
    return [dict(model=m, cause=c, stub=stub, license=license_id,
                 languages=sorted(languages))
            for (m, c, stub, license_id), languages in grouped.items()]


def recipe_checks(client):
    checks = {}
    for key, parameters, statement in documented_recipes():
        started = time.monotonic()
        rows = read(client, statement, parameters)
        if key == "coverage":
            cli = atlas_json("gaps", "--country", parameters["country"],
                             "--task", parameters["task"],
                             "--max-langs", str(parameters["max_langs"]))
        elif key == "models":
            cli = atlas_json("models", parameters["lang"], "--task", parameters["task"],
                             "--max-langs", str(parameters["max_langs"]))
        elif key == "lineage":
            cli = atlas_json("lineage", parameters["id"])["base_chain"]
        elif key == "training":
            cli = [{k: v for k, v in row.items() if k != "flags"}
                   for row in atlas_json("lineage", parameters["id"])["training_data"]]
        elif key == "ready":
            cli = atlas_json("ready", "--country", parameters["country"],
                             "--task", parameters["task"],
                             "--max-langs", str(parameters["max_langs"]))
        elif key == "evals":
            cli = atlas_json("evals", parameters["lang"], "--task", parameters["task"],
                             "--max-langs", str(parameters["max_langs"]))
        elif key == "leverage":
            cli = atlas_json("leverage", "--country", parameters["country"],
                             "--task", parameters["task"],
                             "--max-langs", str(parameters["max_langs"]))
        elif key == "nearest":
            cli = atlas_json("nearest", parameters["lang"], "--task", parameters["task"],
                             "--commercial", "-k", str(parameters["k"]),
                             "--max-langs", str(parameters["max_langs"]))
        else:
            cli = atlas_json("query", inline_parameters(statement, parameters))
        check = {"pass": same_rows(rows, cli), "mcp_rows": rows,
                 "cli_rows": cli, "parameters": parameters}
        if key == "lineage":
            deep_model = "Yobenboben/QwQ-32B-Brh"
            deep_rows = read(client, statement, {"id": deep_model})
            deep_cli = atlas_json("lineage", deep_model)["base_chain"]
            depth = max(row["depth"] for row in deep_rows)
            check["deep_chain"] = {"model": deep_model, "rows": len(deep_rows),
                                   "max_depth": depth, "matches": same_rows(deep_rows, deep_cli)}
            check["pass"] &= depth > 8 and same_rows(deep_rows, deep_cli)
        if key == "incomplete":
            independently_grouped = incomplete_from_cli(parameters)
            # DISTINCT collection order is not a semantic part of a language group.
            normalized = [dict(row, languages=sorted(row["languages"])) for row in rows]
            check["independent_cli_rows"] = independently_grouped
            check["pass"] &= same_rows(normalized, independently_grouped)
        if key == "speakers":
            # Independent check against the gaps command: languages without a CLEAR
            # targeted model that have a country figure, largest first.
            gaps = atlas_json("gaps", "--country", parameters["country"],
                              "--task", parameters["task"],
                              "--max-langs", str(parameters["max_langs"]))
            expected = sorted(
                (row for row in gaps if row["commercial_clear"] == 0
                 and row["speakers_in_country"] is not None),
                key=lambda row: (-row["speakers_in_country"], row["language"]))
            expected = [row["glottocode"] for row in expected[:parameters["k"]]]
            check["independent_gaps_glottocodes"] = expected
            check["pass"] &= [row["glottocode"] for row in rows] == expected
        if key == "evals":
            # Independent check: models whose rows count must be exactly gaps'
            # evaluated_clear for the same language.
            iso = parameters["lang"]
            country = "UG"  # the example language (lug) is Ugandan
            gaps = atlas_json("gaps", "--country", country, "--task", parameters["task"],
                              "--max-langs", str(parameters["max_langs"]))
            expected = next(row["evaluated_clear"] for row in gaps if row["iso"] == iso)
            counted = len({row["model"] for row in rows if row["counts"]})
            check["gaps_evaluated_clear"] = expected
            check["models_counted"] = counted
            check["pass"] &= expected == counted and expected > 0
        if key == "ready":
            # Caveats: the Peacockery upload carries its curated caveat, the recipe
            # returns the caveat columns, and summary's ready_verified counts the rows
            # with at least one commercial dataset that has no caveat.
            peacockery = "Peacockery/mozilla-common-voice-spontaneous-speech-asr-shared-task"
            caveat = read(client, "MATCH (d:Dataset {id: $id}) RETURN d.caveat AS caveat",
                          {"id": peacockery})
            summary = atlas_json("summary", "--task", parameters["task"],
                                 "--countries", parameters["country"],
                                 "--thresholds", str(parameters["max_langs"]))
            country = next(row for row in summary if row["country"] == parameters["country"]
                           and row["max_langs"] == parameters["max_langs"])
            verified = sum(1 for row in rows if row["verified_commercial_datasets"] > 0)
            check["peacockery_caveat"] = caveat
            check["summary_ready_verified"] = country["ready_verified"]
            check["rows_verified"] = verified
            check["pass"] &= (caveat == [{"caveat": "rehosted_restricted"}]
                              and all("dataset_caveats" in row for row in rows)
                              and any(row["dataset_caveats"] for row in rows)
                              and country["ready"] == len(rows)
                              and country["ready_verified"] == verified)
        if key == "leverage":
            first = rows[0] if rows else {}
            check["first_row"] = first
            check["pass"] &= (first.get("link") == "huwenjie333/whisper-v3-ft-af51-0903"
                              and first.get("languages_gained") == 8)
        if key == "blocked":
            example = next(row for row in rows if row["model"] == "Bateesa/mms-300m-ugandan")
            verdict = atlas_json("lineage", example["model"])["base_chain_verdict"]
            check["example_lineage_verdict"] = verdict
            check["pass"] &= verdict == "BLOCKED"
        check["seconds"] = round(time.monotonic() - started, 3)
        checks[key] = check
    return checks


def data_snapshot():
    return {
        str(path.relative_to(ROOT)): {
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "bytes": path.stat().st_size,
            "mtime_ns": path.stat().st_mtime_ns,
        }
        for path in sorted((ROOT / "data").rglob("*"))
        if path.is_file()
    }


class MCP:
    def __init__(self, binary):
        self.command = [binary, "serve", "--mcp", "stdio", "--database",
                        "./data/atlas.rl", "--read-only"]
        self.process = subprocess.Popen(
            self.command, cwd=ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, bufsize=1,
        )
        self.lines = queue.Queue()
        self.stderr = []
        self.next_id = 0
        self.threads = [
            threading.Thread(target=self._stdout, daemon=True),
            threading.Thread(target=self._stderr, daemon=True),
        ]
        for thread in self.threads:
            thread.start()

    def _stdout(self):
        for line in self.process.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def _stderr(self):
        self.stderr.extend(self.process.stderr)

    def send(self, method, params=None, request_id=None):
        message = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            message["params"] = params
        if request_id is not None:
            message["id"] = request_id
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def request(self, method, params=None, timeout=45):
        self.next_id += 1
        request_id = self.next_id
        self.send(method, params, request_id)
        deadline = time.monotonic() + timeout
        while True:
            try:
                line = self.lines.get(timeout=max(0.01, deadline - time.monotonic()))
            except queue.Empty as error:
                raise RuntimeError(f"MCP timeout: {method}") from error
            if line is None:
                raise RuntimeError("MCP stdout closed: " + "".join(self.stderr))
            message = json.loads(line)
            if message.get("id") == request_id:
                return message
            if time.monotonic() >= deadline:
                raise RuntimeError(f"MCP timeout: {method}")

    def close(self):
        if not self.process.stdin.closed:
            self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=5)
        for thread in self.threads:
            thread.join(timeout=2)
        self.process.stdout.close()
        self.process.stderr.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--relate", default=shutil.which("relate") or
                        str(Path.home() / ".local/bin/relate"))
    parser.add_argument("--discover", action="store_true",
                        help="only initialize and list tools")
    parser.add_argument("--print-query", metavar="RECIPE",
                        help="print a documented recipe with literal example parameters, then exit")
    args = parser.parse_args()
    if args.print_query:
        for key, parameters, statement in documented_recipes():
            if key == args.print_query:
                print(inline_parameters(statement, parameters))
                return
        parser.error("unknown recipe: " + args.print_query)
    before = data_snapshot()
    result = {"relate_version": subprocess.check_output(
        [args.relate, "--version"], text=True).strip()}
    client = MCP(args.relate)
    try:
        result["command"] = client.command
        result["initialize"] = client.request("initialize", {
            "protocolVersion": "2025-03-26", "capabilities": {},
            "clientInfo": {"name": "lingua-atlas-smoke", "version": "1.0"},
        })
        client.send("notifications/initialized")
        result["tools_list"] = client.request("tools/list", {})
        if not args.discover:
            result["checks"] = core_checks(client)
            result["recipes"] = recipe_checks(client)
            result["get_schema"] = client.request("tools/call", {
                "name": "get_schema", "arguments": {"sample_size": 100},
            })
    except Exception as error:
        result["error"] = f"{type(error).__name__}: {error}"
    finally:
        client.close()
        result["server_stderr"] = "".join(client.stderr)
        result["server_exit"] = client.process.returncode
        result["data_unchanged"] = before == data_snapshot()
        result["data_snapshot"] = before
        print(json.dumps(result, indent=2, ensure_ascii=False))
    failed = (not result["data_unchanged"] or result["server_exit"] != 0
              or "error" in result
              or "error" in result["initialize"]
              or "error" in result["tools_list"]
              or result.get("get_schema", {}).get("result", {}).get("isError")
              or any(not check["pass"] for check in result.get("checks", {}).values())
              or any(not check["pass"] for check in result.get("recipes", {}).values()))
    if failed:
        import sys
        print("FAIL: inspect checks/recipes in the JSON output; data_unchanged must be true.",
              file=sys.stderr)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
