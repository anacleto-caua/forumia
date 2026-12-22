"""Works out one row per attempt from its raw files, and checks they are whole.

    python record.py          rebuild runs/attempts.jsonl from every attempt,
                              and forumia-usage.jsonl and .md in its folder

Raw files are only read (apart from removing the token should it turn up).
A value that can't be read is null, and what is missing is in `problems`.
"""

import gzip
import json
import re
import sys
from datetime import datetime
from pathlib import Path

import usage
from build import OUT, entries

BENCH = Path(__file__).resolve().parent
RUNS = BENCH / "runs"
KEYS = ("input", "output", "cache_read", "cache_write")


def lines(path):
    out = []
    if path.exists():
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            try:
                out.append(json.loads(line))
            except ValueError:
                pass
    return out


def value(v):
    """An OTLP attribute value."""
    kind, x = next(iter(v.items()), (None, None))
    return int(x) if kind == "intValue" else x


def events(agent):
    """Telemetry log events as flat dicts."""
    out = []
    for batch in lines(agent / "otel" / "logs.jsonl"):
        for res in batch.get("resourceLogs", []):
            for scope in res.get("scopeLogs", []):
                for rec in scope.get("logRecords", []):
                    e = {a["key"]: value(a["value"]) for a in rec.get("attributes", [])}
                    e["event"] = e.get("event.name") or value(rec.get("body") or {})
                    e["time"] = int(rec.get("timeUnixNano") or 0) / 1e9
                    out.append(e)
    return out


def usage_row(u):
    return dict(zip(KEYS, (u.get("input_tokens", 0), u.get("output_tokens", 0), u.get("cache_read_input_tokens", 0), u.get("cache_creation_input_tokens", 0))))


def total(rows):
    return {k: sum(int(r[k]) for r in rows) for k in KEYS}


def seconds(span):
    try:
        a, b = (datetime.fromisoformat(span[k].replace("Z", "+00:00")) for k in ("started_at", "finished_at"))
        return round((b - a).total_seconds(), 1)
    except (TypeError, KeyError, AttributeError):
        return None


def scrub(folder, secret):
    """Remove the token from saved files, also inside archives. Returns the
    files it was in."""
    found = []
    needle = secret.encode()
    for f in folder.rglob("*"):
        if not f.is_file():
            continue
        data = f.read_bytes()
        if f.suffix == ".tgz":
            if needle in gzip.decompress(data):
                found.append(str(f.relative_to(folder)))
                f.unlink()
        elif needle in data:
            found.append(str(f.relative_to(folder)))
            f.write_bytes(data.replace(needle, b"<token removed>"))
    return found


def junit(path):
    if not path.exists():
        return None
    text = path.read_text(encoding="utf-8")
    return {m[1]: "<failure" not in m[2] and "<error" not in m[2] for m in re.finditer(r'<testcase [^>]*? name="([^"]+)"[^>]*?(/>|>.*?</testcase>)', text, re.S)}


def tool_text(block):
    c = block.get("content")
    return c if isinstance(c, str) else "\n".join(b.get("text", "") for b in c or [] if isinstance(b, dict))


def record(job, secret=None):
    problems = []
    trials = [d for d in job.iterdir() if d.is_dir() and (d / "agent").exists()]
    batch, order, task = re.match(r"(.+?)-(\d+)-(.+)$", job.name).groups()
    project, arm = task.rsplit("-", 1)
    row = dict(attempt=job.name, benchmark="A", batch=batch, order=int(order), project=project, arm=arm)
    if len(trials) != 1:
        row["problems"] = [f"{len(trials)} trial folders"]
        return row
    trial = trials[0]
    agent, verifier = trial / "agent", trial / "verifier"
    if secret:
        for f in scrub(job, secret):
            (problems if f.endswith(".tgz") else row.setdefault("token_removed_from", [])).append(f)

    # Every raw file has to be there.
    want = ["claude-code.txt", *([] if batch in usage.BEFORE_THE_LOG else ["usage/access.jsonl", "usage/watch.log"]), "otel/logs.jsonl", "otel/metrics.jsonl", "otel/traces.jsonl", "load.jsonl", "versions.txt", "project/before.tgz", "project/after.tgz", "project/final.diff", "project/status.txt"]
    problems += [f"missing agent/{w}" for w in want if not (agent / w).exists() or (not (agent / w).stat().st_size and w not in ("project/final.diff", "project/status.txt"))]
    if not (agent / "api").exists() or not any((agent / "api").iterdir()):
        problems.append("missing agent/api")

    # Result.
    reward = json.loads((verifier / "reward.json").read_text()) if (verifier / "reward.json").exists() else {}
    if not reward:
        problems.append("no grading")
    row.update({k: reward.get(k) for k in ("works", "kept", "unbroken")}, success=reward.get("reward"))
    row["tests"] = {g: junit(verifier / f"{g}.xml") for g in ("works", "kept", "unbroken")}

    stream = lines(agent / "claude-code.txt")
    init = next((e for e in stream if e.get("type") == "system" and e.get("subtype") == "init"), {})
    result = next((e for e in reversed(stream) if e.get("type") == "result"), {})
    row.update(model=init.get("model"), effort="medium", claude_code=init.get("claude_code_version"), session=init.get("session_id"), turns=result.get("num_turns"))
    row["versions"] = (agent / "versions.txt").read_text().splitlines() if (agent / "versions.txt").exists() else None
    row["ended"] = result.get("subtype") if not result.get("is_error") else f"{result.get('subtype')}: {str(result.get('result'))[:200]}"
    if not result:
        problems.append("no result event")
    row["final_message"] = result.get("result")

    # Tokens, three ways.
    ev = events(agent)
    api = [e for e in ev if str(e["event"]).endswith("api_request")]
    requests = [dict(model=e.get("model"), source=e.get("query_source"), ms=float(e.get("duration_ms") or 0), ttft_ms=e.get("ttft_ms"), cost_usd=float(e.get("cost_usd") or 0), time=e["time"], input=e.get("input_tokens", 0), output=e.get("output_tokens", 0), cache_read=e.get("cache_read_tokens", 0), cache_write=e.get("cache_creation_tokens", 0)) for e in api]
    by_model = {m: dict(zip(KEYS, (u["inputTokens"], u["outputTokens"], u["cacheReadInputTokens"], u["cacheCreationInputTokens"]))) for m, u in (result.get("modelUsage") or {}).items()}
    seen = {}
    transcripts = list((agent / "sessions" / "projects").rglob("*.jsonl"))
    if not transcripts:
        problems.append("no session transcript")
    for t in transcripts:
        for e in lines(t):
            m = e.get("message") or {}
            if e.get("type") == "assistant" and m.get("usage") and m.get("model") != "<synthetic>":
                seen[m["id"]] = usage_row(m["usage"]) | {"write_1h": (m["usage"].get("cache_creation") or {}).get("ephemeral_1h_input_tokens")}
    row["tokens"] = dict(stream=total(by_model.values()), telemetry=total(requests), transcript=total(seen.values()))
    row["tokens_by_model"] = by_model
    row["cache_write_1h"] = sum(r["write_1h"] or 0 for r in seen.values())
    if len({json.dumps(t) for t in row["tokens"].values()}) != 1:
        problems.append("token totals differ")
    row["api_requests"] = len(requests)
    row["peak_context"] = max((r["input"] + r["cache_read"] + r["cache_write"] for r in seen.values()), default=None)
    row["cost_usd"] = result.get("total_cost_usd")

    # Time.
    res = json.loads((trial / "result.json").read_text(encoding="utf-8")) if (trial / "result.json").exists() else {}
    row.update(started=res.get("started_at"), finished=res.get("finished_at"), total_sec=seconds(res), setup_sec=seconds(res.get("environment_setup")), grading_sec=seconds(res.get("verifier")))
    row["agent_sec"] = round(result["duration_ms"] / 1000, 1) if result.get("duration_ms") else None
    row["api_sec"] = round(result["duration_api_ms"] / 1000, 1) if result.get("duration_api_ms") else None
    if res.get("exception_info"):
        problems.append("harbor: " + str(res["exception_info"].get("exception_type")))

    # Behaviour.
    uses, results = {}, {}
    for e in stream:
        content = (e.get("message") or {}).get("content")
        for b in content if isinstance(content, list) else []:
            if b.get("type") == "tool_use":
                uses[b["id"]] = b
            elif b.get("type") == "tool_result":
                results[b["tool_use_id"]] = b
    durations = {e.get("tool_use_id"): e.get("duration_ms") for e in ev if str(e["event"]).endswith("tool_result")}
    tools = [dict(name=u["name"], input=u["input"], ms=durations.get(i), error=bool(results.get(i, {}).get("is_error")), size=len(tool_text(results.get(i, {})))) for i, u in uses.items()]
    counts = {}
    for t in tools:
        counts[t["name"]] = counts.get(t["name"], 0) + 1
    row.update(tool_calls=counts, tool_errors=sum(t["error"] for t in tools), permission_denials=result.get("permission_denials"))
    row["files_edited"] = sorted({t["input"].get("file_path", "") for t in tools if t["name"] in ("Edit", "Write")})
    shell = [t["input"].get("command", "") for t in tools if t["name"] == "Bash"]
    row["test_runs"] = sum("pytest" in c for c in shell)

    # forumia: what the hooks said, what was looked up, and whether the trap's
    # entry was seen (title, and body) before the first edit.
    hooks = [e for e in stream if e.get("type") == "system" and str(e.get("subtype", "")).startswith("hook_response")]
    row["hook_runs"] = len(hooks)
    row["hook_output_chars"] = sum(len(e.get("stdout") or e.get("output") or "") for e in hooks)
    row["forum_commands"] = [c for c in shell if re.search(r"\bforum\b", c)]
    import importlib

    p = importlib.import_module(f"projects.{project}")
    if hasattr(p, "STEPS"):  # a chain of sessions: its record isn't ours, so there is no entry to look for
        row.update(benchmark="B", step=row["order"], title=p.STEPS[row["order"] - 1]["title"])
        if arm == "notes" and not any("# Project notes" in f.read_text(encoding="utf-8", errors="replace") for f in (agent / "api").glob("*.request.json")):
            problems.append("NOTES.md never reached Claude")
    else:
        trap = next(e for e in entries(p) if e["title"] == p.TRAP)
        text_seen, title_at, body_at, edit_at = "", None, None, None
        for n, e in enumerate(stream):
            content = (e.get("message") or {}).get("content")
            for b in content if isinstance(content, list) else []:
                if b.get("type") == "tool_use" and b["name"] in ("Edit", "Write") and edit_at is None:
                    edit_at = n
            if e in hooks or e.get("type") == "user":
                text = json.dumps(e, ensure_ascii=False)
                if title_at is None and trap["title"] in text:
                    title_at = n
                if body_at is None and trap["body"][:40] in text:
                    body_at = n
        if arm == "notes":  # loaded by CLAUDE.md: it has to be in what was sent
            sent = "".join(f.read_text(encoding="utf-8", errors="replace") for f in (agent / "api").glob("*.request.json"))
            if trap["body"][:40] in sent:
                title_at = body_at = 0
            else:
                problems.append("NOTES.md never reached Claude")
        row.update(trap_title_seen=title_at is not None, trap_body_seen=body_at is not None, trap_body_before_edit=None if edit_at is None else body_at is not None and body_at < edit_at)
    row["events"] = {}
    for e in ev:
        row["events"][str(e["event"])] = row["events"].get(str(e["event"]), 0) + 1
    row["api_errors"] = sum(str(e["event"]).endswith("api_error") for e in ev)
    # Every use of the project's memory, in files beside Harbor's results.
    used, row["usage"], missing = usage.usage(trial, batch, arm, stream, ev)
    problems += missing
    usage.write(job, job.name, arm, used, row["usage"], missing)
    row["problems"] = problems

    RUNS.mkdir(exist_ok=True)
    for name, new in (("requests", [dict(attempt=job.name, **r) for r in requests]), ("tools", [dict(attempt=job.name, **t) for t in tools]), ("hooks", [dict(attempt=job.name, **h) for h in hooks]), ("attempts", [row])):
        path = RUNS / f"{name}.jsonl"
        keep = [r for r in lines(path) if r.get("attempt") != job.name]
        path.write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in keep + new), encoding="utf-8")
    return row


if __name__ == "__main__":
    for name in ("attempts", "requests", "tools", "hooks"):
        (RUNS / f"{name}.jsonl").unlink(missing_ok=True)
    for job in sorted((RUNS / "jobs").iterdir()):
        row = record(job)
        print(job.name, row.get("success"), row["problems"])
