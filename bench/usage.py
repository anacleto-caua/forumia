"""How an attempt used the project's memory: every call of `forum`, every
read and change of its files (NOTES.md in the notes arm), and every entry that
reached Claude. Used by record.py; only reads raw files.

Sources, each saved by a different program so they can be checked against
each other: `usage/calls/` (forumlog.c, inside each `forum`),
`usage/access.jsonl` and `usage/blobs/` (watch.py, from the kernel), Claude
Code's event stream, transcripts, telemetry and API requests, and the project
before and after.
"""

import hashlib
import json
import re
import struct
import tarfile
from collections import Counter, defaultdict
from datetime import datetime, timezone

# Attempts made before this log existed. What they lack can't be recovered.
BEFORE_THE_LOG = {"step1", "step2a", "step2b", "step2c"}
WHY_MISSING = "made before calls and file access were logged; only what Claude Code itself saved is here"

TEMPORARY = re.compile(r"\.tmp(\.|$)|/sed\w{6}$")  # written, then renamed to the real file
MEMORY = ("/app/.forum/", "/app/.claude/skills/forum/")
NOTES = "/app/NOTES.md"
SLACK = 0.05  # Claude Code's own times are in ms, and written just after the fact
CLOSE = 0.005  # the same, where a tool's window can touch the next one's


def iso(t):
    return None if t is None else datetime.fromtimestamp(t, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def when(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00")).timestamp() if text else None


def jsonl(path, bad=None):
    out = []
    for i, line in enumerate(path.read_text(encoding="utf-8", errors="replace").splitlines() if path.exists() else []):
        try:
            out.append(json.loads(line))
        except ValueError:
            if bad is not None:
                bad.append(i + 1)
    return out


def is_memory(path):
    return path == NOTES or path.startswith(MEMORY) or path + "/" in MEMORY


# --- raw logs --------------------------------------------------------------------
def read_call(path):
    """One file of forumlog.c."""
    data = path.read_bytes()
    call = dict(file=path.name, argv=[], cwd=None, stdin=b"", stdout=b"", stderr=b"", start=int(path.name.split("-")[0]) / 1e9, end=None, exit=None, pid=int(path.name.split("-")[1]), ppid=None, to={}, whole=False, last=None)
    if data[:4] != b"FLOG" or len(data) < 16:
        return call
    lost, used = struct.unpack_from("=IQ", data, 4)
    at, whole = 16, not lost and used == len(data)
    while at + 32 <= len(data):
        size, kind, fd, _, t, result, err, wanted = struct.unpack_from("=IBBHQqiI", data, at)
        if size < 32 or at + size > len(data):
            whole = False
            break
        body, kind = data[at + 32 : at + 32 + max(0, min(result, size - 32))], chr(kind)
        call["last"] = t / 1e9
        if kind == "A":
            call["argv"].append(body.decode(errors="replace"))
        elif kind == "C":
            call["cwd"] = body.decode(errors="replace")
        elif kind == "F":
            call["to"][("stdin", "stdout", "stderr")[fd]] = body.decode(errors="replace")
        elif kind == "S":
            call["ppid"] = wanted
        elif kind == "R":
            call["stdin"] += body
        elif kind == "W":
            call["stdout" if fd == 1 else "stderr"] += body
            if err:
                call["write_error"] = err
        elif kind == "X":
            call["exit"], call["end"] = result & 0xFF, t / 1e9
        at += size
    call["whole"] = whole and at == len(data) and bool(call["argv"])
    return call


def tar_files(path):
    out = {}
    if path.exists():
        with tarfile.open(path) as t:
            for m in t:
                name = "/" + m.name
                if m.isfile() and (name.startswith(("/app/.forum/", "/app/.claude/")) or name in (NOTES, "/app/CLAUDE.md")):
                    out[name] = t.extractfile(m).read()
    return out


# --- entries -------------------------------------------------------------------------
def squash(text):
    return " ".join(text.split())


def parse_entries(files):
    """Every entry in these versions of files: its title and body lines."""
    found = {}

    def add(key, title, body):
        e = found.setdefault(key, dict(titles=set(), bodies=[]))
        if title:
            e["titles"].add(squash(title))
        lines = [squash(x) for x in body.splitlines()]
        lines = [x for x in lines if len(x) >= 15]
        if lines and lines not in e["bodies"]:
            e["bodies"].append(lines)

    for path, text in files:
        m = re.search(r"/\.forum/posts/([0-9a-z]+)\.md$", path)
        if m:
            parts = re.split(r"^---\s*$", text, maxsplit=2, flags=re.M)
            if len(parts) == 3:  # a comment is an entry without a title
                title = re.search(r"^title:\s*(.+)$", parts[1], re.M)
                t = title[1].strip() if title else ""
                if t.startswith('"'):
                    try:
                        t = json.loads(t)
                    except ValueError:
                        pass
                elif t.startswith("'"):
                    t = t.strip("'").replace("''", "'")
                add(m[1], t, parts[2])
        elif path == NOTES:
            for section in re.split(r"^## ", text, flags=re.M)[1:]:
                title, _, rest = section.partition("\n")
                add(title.strip(), title, re.sub(r"\A\s*\*[^\n]*\*\s*$", "", rest, count=1, flags=re.M))
    return found


def shown(text, entries):
    """Which entries a text shows, and how much of each."""
    flat, out = squash(text), []
    words = set(re.findall(r"[0-9a-z]{6}", flat))
    for key, e in entries.items():
        best = max((sum(x in flat for x in body) / len(body) for body in e["bodies"]), default=0)
        titled = any(t in flat for t in e["titles"])
        how = "body" if best == 1 else "part of body" if best > 0 else "title" if titled else "id" if key in words else None
        if how:
            out.append(dict(id=key, shown=how, title=sorted(e["titles"])[-1] if e["titles"] else None))
    return out


# --- what Claude Code saved ---------------------------------------------------------------
def tool_uses(stream, transcripts):
    """Every tool use with its time window, subagents' included."""
    uses = {}
    for e in stream + transcripts:
        content = (e.get("message") or {}).get("content")
        for b in content if isinstance(content, list) else []:
            if b.get("type") == "tool_use":
                u = uses.setdefault(b["id"], dict(id=b["id"], name=b["name"], input=b.get("input") or {}, start=when(e.get("timestamp")), end=None, error=None))
                u["start"] = min(filter(None, (u["start"], when(e.get("timestamp")))), default=None)
            elif b.get("type") == "tool_result" and b["tool_use_id"] in uses:
                u = uses[b["tool_use_id"]]
                u["end"] = u["end"] or when(e.get("timestamp"))
                u["error"] = bool(b.get("is_error"))
    return uses


def hook_runs(stream):
    started, out = {}, []
    for e in stream:
        if e.get("subtype") == "hook_started":
            started[e.get("hook_id")] = when(e.get("written_at"))
        elif e.get("subtype") == "hook_response":
            out.append(dict(event=e.get("hook_event"), name=e.get("hook_name"), id=e.get("hook_id"), start=started.get(e.get("hook_id")), end=when(e.get("written_at")), stdout=e.get("stdout") or "", stderr=e.get("stderr") or "", exit=e.get("exit_code"), outcome=e.get("outcome"), known=e.get("hook_id") in started))
    return out


def pieces(transcripts):
    """Every text put before Claude that isn't its own: hooks, tool results,
    skills, CLAUDE.md and what it includes."""
    seen = set()
    for e in transcripts:
        t, a = when(e.get("timestamp")), e.get("attachment") or {}
        kind = a.get("type")
        if kind == "instructions" or kind == "nested_memory":
            for f in a.get("files") or [a.get("content") or {}]:
                if isinstance(f, dict):
                    yield t, "loaded " + str(f.get("path")), None, f.get("content") or ""
        elif kind == "hook_additional_context":
            c = a.get("content")
            use = a.get("toolUseID")
            yield t, f"hook {a.get('hookName')}", use if str(use).startswith("toolu") else None, "\n".join(c) if isinstance(c, list) else str(c)
        elif kind == "skill_listing":
            yield t, "skill list", None, str(a.get("content"))
        elif kind and str(kind).startswith("hook_") and kind != "hook_success":
            yield t, f"hook {a.get('hookName')} ({kind})", None, json.dumps(a, ensure_ascii=False)
        elif e.get("type") == "user":
            content = (e.get("message") or {}).get("content")
            for b in content if isinstance(content, list) else []:
                if b.get("type") == "tool_result":
                    c = b.get("content")
                    text = c if isinstance(c, str) else "\n".join(x.get("text", "") for x in c or [] if isinstance(x, dict))
                    if b["tool_use_id"] not in seen:
                        seen.add(b["tool_use_id"])
                        yield t, "tool result", b["tool_use_id"], text
                elif b.get("type") == "text" and "Base directory for this skill" in b["text"]:
                    yield t, "skill " + b["text"].split("\n")[0].rsplit("/", 1)[-1], None, b["text"]


def requests(agent, events):
    """What was sent to the API, oldest first: (time, text of the request)."""
    out = []
    for e in events:
        if str(e["event"]).endswith("api_request_body") and e.get("body_ref"):
            f = agent / "api" / str(e["body_ref"]).rsplit("/", 1)[-1]
            if f.exists():
                out.append((e["time"], f.read_text(encoding="utf-8", errors="replace")))
    return sorted(out)


def sent_at(text, reqs, after):
    """When the API request that carried this text left, or None."""
    probe = json.dumps(text.strip()[:400], ensure_ascii=False)[1:-1]
    probe = probe[: 300 if probe[299:300] != "\\" else 299] if len(probe) > 300 else probe
    probes = {probe, json.dumps(text.strip()[:250])[1:-1]}
    for t, body in reqs:
        if t >= after - 1 and any(p and p in body for p in probes):
            return t
    return None


# --- putting it together --------------------------------------------------------------------
class Log:
    def __init__(self, agent, legacy):
        self.problems, self.bad = [], []
        self.legacy, usage = legacy, agent / "usage"
        self.calls = sorted((read_call(f) for f in (usage / "calls").glob("*-*")), key=lambda c: c["start"]) if not legacy else []
        self.events = [] if legacy else jsonl(usage / "access.jsonl", self.bad)
        self.blobs = {} if legacy else {f.name: f.read_bytes() for f in (usage / "blobs").glob("*")}
        self.process = {e["key"]: e for e in self.events if e.get("ev") == "process"}

    def chain(self, key):
        out = []
        while key in self.process and len(out) < 40:
            out.append(self.process[key])
            key = out[-1]["parent"]
        return out

    def text(self, sha):
        b = self.blobs.get(sha)
        return None if b is None else b.decode("utf-8", errors="replace")

    def check_watcher(self):
        """The kernel's log runs from start to stop with nothing left out."""
        ev, bad = self.events, self.problems.append
        if not ev:
            bad("usage: no access log")
            return False
        if self.bad:
            bad(f"usage: access log has unreadable lines: {self.bad[:5]}")
        if ev[0].get("ev") not in ("start", "process") or not any(e["ev"] == "start" for e in ev):
            bad("usage: access log has no start")
        numbers = [e.get("n") for e in ev]
        if numbers != list(range(1, len(ev) + 1)):
            bad("usage: rows are missing from the access log")
        if ev[-1]["ev"] != "stop":
            bad("usage: access log has no end: watch.py died or was killed")
        for kind, say in (("overflow", "the kernel dropped events"), ("error", "watch.py failed")):
            if any(e["ev"] == kind for e in ev):
                bad(f"usage: {say}: {next(e for e in ev if e['ev'] == kind).get('error', '')}")
        for e in ev:
            if e.get("not_watched"):
                bad(f"usage: folder not watched: {e['path'] if 'path' in e else e['new']}: {e['not_watched']}")
        shas = {e.get(k) for e in ev for k in ("before", "after")} | {s for e in ev if e["ev"] in ("start", "stop") for s in e["files"].values()}
        shas = {s for s in shas if s}
        lost = [s for s in shas if s not in self.blobs]
        wrong = [s for s in shas if s in self.blobs and hashlib.sha256(self.blobs[s]).hexdigest() != s]
        if lost or wrong:
            bad(f"usage: {len(lost)} saved file versions missing, {len(wrong)} damaged")
        return True

    def replay(self, before, after):
        """The logged changes, applied to the project before, must give the
        project after: then no change is missing."""
        have = {p: hashlib.sha256(b).hexdigest() for p, b in before.items()}
        start = next((e["files"] for e in self.events if e["ev"] == "start"), {})
        end = next((e["files"] for e in self.events if e["ev"] == "stop"), {})
        self.differ("project before", have, "the access log's start", start)
        have, dirs = dict(start), []
        for e in self.events:
            if e["ev"] == "close" and e["wrote"] and e["path"] in have:
                have[e["path"]] = e["after"]
            elif e["ev"] == "open" and not e["dir"] and e["path"] not in have:
                have[e["path"]] = e["before"]
            elif e["ev"] in ("create", "delete"):
                if e["ev"] == "delete":
                    have.pop(e["path"], None)
                elif not e["dir"]:
                    have[e["path"]] = e.get("after")
                have.update(e.get("already_in_it") or {})
            elif e["ev"] == "rename":
                old, new = e["old"], e["new"]
                for p in [p for p in have if old and (p == old or p.startswith(old + "/"))]:
                    sha = have.pop(p)
                    if new:
                        have[new + p[len(old) :]] = sha
                if not e["dir"] and new and e["after"]:
                    have[new] = e["after"]
                have.update(e.get("already_in_it") or {})
        self.differ("the logged changes", have, "the files at the end", end)
        self.differ("the access log's end", end, "project after", {p: hashlib.sha256(b).hexdigest() for p, b in after.items()})

    def differ(self, a_name, a, b_name, b):
        out = sorted(p for p in {*a, *b} if a.get(p) != b.get(p) and (is_memory(p) or p.startswith("/app/.claude/") or p == "/app/CLAUDE.md"))
        if out:
            self.problems.append(f"usage: {a_name} and {b_name} differ in {len(out)} files: {', '.join(out[:4])}")

    def accesses(self):
        """Opens paired with their closes."""
        waiting, out = defaultdict(list), []
        for e in self.events:
            if e["ev"] == "open":
                a = dict(e, end=None, wrote=None, after=None)
                waiting[e["ino"]].append(a)
                out.append(a)
            elif e["ev"] == "close":
                q = waiting[e["ino"]]
                a = next((a for a in q if a["pid"] == e["pid"]), q[0] if q else None)
                if a is None:
                    self.problems.append(f"usage: a close without its open: {e['path']}")
                    continue
                q.remove(a)
                a.update(end=e["t"], wrote=e["wrote"], after=e.get("after"))
        # Linux reports two equal closes that follow each other at once as one.
        # So a read left open ends with a later read-only close by the same
        # process. A lost write would still show in the files' content.
        closes = [e for e in self.events if e["ev"] == "close" and not e["wrote"]]
        for a in out:
            if a["end"] is None:
                same = next((e for e in closes if e["pid"] == a["pid"] and e["ino"] == a["ino"] and e["n"] > a["n"]), None)
                if same:
                    a.update(end=same["t"], wrote=False, joined=True)
        left = [a["path"] for a in out if a["end"] is None]
        if left:
            self.problems.append(f"usage: {len(left)} opened files without a close: {', '.join(left[:3])}")
        return out

    def match_calls(self):
        """The kernel saw each start and end of `forum`; the launcher, the
        library in it and the kernel must agree, one to one."""
        starts = {k: [e for e in self.events if e["ev"] == "exec" and e["what"] == k] for k in ("wrapper", "forum")}
        ends = [e for e in self.events if e["ev"] == "exit"]
        if not len(starts["wrapper"]) == len(starts["forum"]) == len(ends) == len(self.calls):
            self.problems.append(f"usage: forum calls differ: {len(starts['wrapper'])} started by name, {len(starts['forum'])} binaries run, {len(ends)} ended, {len(self.calls)} call logs")
        free = list(self.calls)
        for s in starts["forum"]:
            t = s["t"] / 1e9
            call = next((c for c in free if c["pid"] == s["pid"] and -0.01 < c["start"] - t < 5), None)
            if call is None:
                self.problems.append(f"usage: a call of forum has no log: pid {s['pid']} at {iso(t)}")
                continue
            free.remove(call)
            call["who"] = s["who"]
            end = next((e for e in ends if e["pid"] == s["pid"] and e["t"] >= s["t"]), None)
            if end is None:
                self.problems.append(f"usage: {' '.join(call['argv'][:3])} at {iso(t)} has no end")
            else:
                ends.remove(end)
                call["signal"] = end["signal"] or None
                if call["end"] is None:  # killed: the library had no chance to say so
                    call["end"], call["killed"] = end["t"] / 1e9, True
                    if not end["signal"]:
                        self.problems.append(f"usage: the log of {' '.join(call['argv'][:3])} at {iso(t)} has no exit code, but it wasn't killed")
                elif end["code"] is not None and end["code"] != call["exit"]:
                    self.problems.append(f"usage: exit codes differ at {iso(t)}: {call['exit']} and {end['code']}")
        for c in free:
            self.problems.append(f"usage: call log {c['file']} without a start seen by the kernel")
        for c in self.calls:
            if not c["whole"]:
                self.problems.append(f"usage: call log {c['file']} is damaged or cut off")


def plain(text):
    return re.sub(r"[\s'\"\\]", "", text)


def tie(chain, t, uses):
    """The tool use a process belongs to: by the command in the shell Claude
    Code started, else by time."""
    if not chain or chain[-1]["name"] != "claude" or len(chain) < 2:
        return None
    shell = plain(" ".join(chain[-2]["argv"]))
    named = [u for u in uses.values() if u["name"] == "Bash" and u["start"] and u["start"] - SLACK <= t and plain(u["input"].get("command", "")) in shell]
    if named:
        inside = [u for u in named if u["end"] is None or t <= u["end"] + SLACK]
        return max(inside or named, key=lambda u: u["start"])["id"]
    inside = [u for u in uses.values() if u["name"] in ("Bash", "Monitor") and u["start"] and u["start"] - SLACK <= t <= (u["end"] or t) + SLACK]
    return inside[0]["id"] if len(inside) == 1 else None


def usage(trial, batch, arm, stream, events):
    """Returns (rows in time order, summary, problems)."""
    agent = trial / "agent"
    legacy = batch in BEFORE_THE_LOG and not (agent / "usage").exists()
    log = Log(agent, legacy)
    bad = log.problems.append
    transcripts = [e for f in (agent / "sessions" / "projects").rglob("*.jsonl") for e in jsonl(f)]
    transcripts.sort(key=lambda e: e.get("timestamp") or "")
    uses, hooks, reqs = tool_uses(stream, transcripts), hook_runs(stream), requests(agent, events)
    before, after = tar_files(agent / "project" / "before.tgz"), tar_files(agent / "project" / "after.tgz")
    if not legacy and log.check_watcher():
        log.replay(before, after)
        log.match_calls()

    rows = []

    def row(kind, start, end, **rest):
        rows.append(dict(start=iso(start), end=iso(end), ms=None if start is None or end is None else round((end - start) * 1000, 3), kind=kind, **{k: v for k, v in rest.items() if v is not None}))
        return rows[-1]

    # Calls of forum, and the hooks that made some of them.
    by_pid = {}
    for c in log.calls:
        chain = log.chain(c.get("who"))
        mine = bool(chain) and chain[-1]["name"] == "claude"
        text = {k: c[k].decode("utf-8", errors="replace") for k in ("stdin", "stdout", "stderr")}
        by, use, hook = "recorder" if not mine else "claude", None, None
        if mine and c["argv"][1:2] == ["hook"] and len(chain) >= 2 and re.search(r"forum hook ", " ".join(chain[-2]["argv"])):
            shell = plain(" ".join(chain[-2]["argv"]))
            if not any(u["name"] == "Bash" and plain(u["input"].get("command", "")) in shell for u in uses.values()):
                by = "hook"
        if by == "hook":
            try:
                given = json.loads(text["stdin"])
            except ValueError:
                given = {}
                if not c.get("killed"):
                    bad(f"usage: the hook at {iso(c['start'])} got no JSON")
            use = given.get("tool_use_id")
            hook = next((h for h in hooks if not h.get("call") and h["event"] == given.get("hook_event_name") and h["stdout"] == text["stdout"] and (h["start"] or h["end"]) - SLACK <= c["start"] and c["end"] and c["end"] <= h["end"] + SLACK), None)
            if hook:
                hook["call"] = c["file"]
            else:
                bad(f"usage: hook call at {iso(c['start'])} isn't in Claude Code's events")
        elif by == "claude":
            use = tie(chain, c["start"], uses)
            if use is None:
                bad(f"usage: can't tell which tool use made the call at {iso(c['start'])}: {' '.join(c['argv'])[:80]}")
        r = row("call", c["start"], c["end"], by=by, hook=hook and hook["name"], tool_use_id=use, argv=["forum"] + c["argv"][1:], cwd=c["cwd"], **text, exit=c["exit"], signal=c.get("signal"), files=c["to"], pid=c["pid"], started_by=[" ".join(p["argv"])[:300] for p in chain[1:]] or None, raw=c["file"])
        if c.get("write_error"):
            r["write_error"] = c["write_error"]
        by_pid.setdefault(c["pid"], []).append((c["start"], c["end"] or 1e12, r))
    for h in hooks:
        if legacy:
            row("hook", h["start"], h["end"], by="hook", hook=h["name"], stdout=h["stdout"], stderr=h["stderr"], exit=h["exit"], source="event stream")
        elif not h.get("call") and arm == "forumia":
            bad(f"usage: hook {h['name']} at {iso(h['start'] or h['end'])} has no matching call of forum")
        if not h["known"]:
            bad(f"usage: hook {h['name']} ended without a start event")
    # One event for all hooks that ran together. After Write and Edit its count
    # includes a hook of Claude Code's own, so only session start uses it.
    told = Counter()
    for e in events:
        if str(e["event"]).endswith("hook_execution_complete"):
            told[e.get("hook_event")] += int(e.get("num_hooks") or 1) if e.get("hook_event") == "SessionStart" else 1
    if told != Counter(h["event"] for h in hooks):
        bad(f"usage: hook runs differ: {sum(told.values())} in the telemetry, {len(hooks)} in the stream")

    # Files.
    def actor(who, t):
        chain = log.chain(who)
        first = chain[0] if chain else None
        if not first:
            bad(f"usage: unknown who used a file at {iso(t)}")
        for p in chain:
            for a, b, r in by_pid.get(p["pid"], []):
                if a - 0.02 <= t <= b + 0.02:
                    return dict(via="forum", call=r["raw"], by=r["by"], tool_use_id=r.get("tool_use_id"))
        who = dict(via="direct", by="claude", program=" ".join(first["argv"])[:300] if first else None)
        if not first:
            who["by"] = "unknown"
        elif chain[-1]["name"] != "claude":
            who["by"] = "recorder"
        elif len(chain) == 1:
            who["program"] = "Claude Code itself"
        else:
            who["tool_use_id"] = tie(chain, t, uses)
            if who["tool_use_id"] is None and not re.search(r"\bgit\b", chain[-2]["argv"][0] if chain[-2]["argv"] else ""):
                hooked = "forum hook" in " ".join(chain[-2]["argv"])
                if not hooked:
                    who["program"] += " (not tied to a tool use)"
        return who

    def entry(path):
        m = re.search(r"/\.forum/posts/([0-9a-z]+)\.md$", path or "")
        return m and m[1] or None

    def own_tool(who, t, path, writes):
        """Claude Code uses files itself, for a tool or on its own account."""
        if who.get("program") != "Claude Code itself":
            return
        short, names = path.replace("/app/", ""), ("Edit", "Write", "NotebookEdit") if writes else ("Read", "Edit", "Write", "NotebookEdit", "Grep", "Glob", "Skill")
        fit = [u for u in uses.values() if u["name"] in names and u["start"] and u["start"] - CLOSE <= t <= (u["end"] or t) + CLOSE and (short in json.dumps(u["input"]) or u["name"] in ("Grep", "Glob") or u["name"] == "Skill" and "/skills/" in path)]
        if fit:  # the times are rounded, so windows can touch: the one it's deepest in
            u = max(fit, key=lambda u: min(t - u["start"], (u["end"] or t + 1) - t))
            who.update(tool_use_id=u["id"], program=f"Claude Code's {u['name']}")

    touched = []
    for a in log.accesses():
        t, end = a["t"] / 1e9, a["end"] and a["end"] / 1e9
        if not is_memory(a["path"]) and a["path"] != "/app/CLAUDE.md":
            continue
        who = actor(a["who"], t)
        own_tool(who, t, a["path"].split(".tmp")[0], a["wrote"])
        kind = "write" if a["wrote"] else "list" if a["dir"] else "read"
        more = {}
        if kind == "write":
            more = dict(changed=a["before"] != a["after"], before=log.text(a["before"]), after=log.text(a["after"]))
        elif not a["dir"]:
            more = dict(version=a["before"])
        touched.append((a["path"], t, kind, who))
        row(kind, t, end, **who, path=a["path"], entry=entry(a["path"]), **more)
    for e in log.events:
        if e["ev"] not in ("create", "delete", "rename"):
            continue
        t, paths = e["t"] / 1e9, [p for p in (e.get("path"), e.get("old"), e.get("new")) if p]
        if not any(is_memory(p) for p in paths):
            continue
        who = actor(e["who"], t)
        own_tool(who, t, (e.get("path") or e.get("new") or e.get("old")).split(".tmp")[0], True)
        for p, sha in (e.get("already_in_it") or {}).items():
            touched.append((p, t, "write", who))
            row("write", t, t, **who, path=p, entry=entry(p), changed=True, before=None, after=log.text(sha), note="put in a new folder before it could be watched: these are the contents found then, by whoever made the folder")
        more = dict(path=e.get("path") or e.get("new") or e.get("old"), entry=entry(e.get("path") or e.get("new") or e.get("old")), folder=e["dir"] or None)
        if e["ev"] == "rename":
            more.update({"from": e["old"], "to": e["new"]})
        if e["ev"] != "create" and not e["dir"]:
            more["before"] = log.text(e.get("before"))
        if e["ev"] == "rename" and not e["dir"]:
            more["after"] = log.text(e.get("after"))
        if e["ev"] == "rename" and not e["dir"]:
            more["changed"] = e["before"] != e["after"]
        touched.append((paths[-1], t, e["ev"], who))
        row(e["ev"], t, t, **who, **more)
    if not legacy:  # Claude Code says it used a file: then the kernel saw it
        for u in uses.values():
            path = str(u["input"].get("file_path", ""))
            path = path if path.startswith("/") else "/app/" + path
            if u["name"] in ("Read", "Edit", "Write") and is_memory(path) and u["error"] is False:
                want = ("read",) if u["name"] == "Read" else ("write", "rename")
                if not any(p == path and k in want and u["start"] - SLACK <= t <= u["end"] + SLACK for p, t, k, _ in touched):
                    bad(f"usage: Claude's {u['name']} of {path} at {iso(u['start'])} isn't in the access log")
        if arm == "notes" and not any(p == NOTES and k == "read" and w["by"] == "claude" for p, _, k, w in touched):
            bad("usage: Claude Code never opened NOTES.md")

    # What reached Claude.
    versions = [(p, b.decode("utf-8", errors="replace")) for f in (before, after) for p, b in f.items()]
    for e in log.events:
        for k in ("before", "after"):
            p = e.get("path") or e.get("new")
            if e.get(k) in log.blobs and p:
                versions.append((p, log.text(e[k])))
    entries = parse_entries(dict.fromkeys(versions))
    first, hook_texts = {}, []
    linked = {r["tool_use_id"] for r in rows if r.get("tool_use_id") and r["kind"] != "hook"}
    for t, source, use, text in pieces(transcripts):
        seen = shown(text, entries)
        of_hook, of_skill = source.startswith("hook"), source in ("skill forum", "skill list")
        if of_hook:
            hook_texts.append(squash(text))
        if source == "skill list" and "forum" not in text:
            continue
        if not (seen or of_hook or of_skill or use in linked):
            continue
        out = sent_at(text, reqs, t)
        r = row("shown", t, t, source=source, tool_use_id=use, tool=uses[use]["name"] if use in uses else None, chars=len(text), entries=seen, text=text)
        r["sent_to_api"] = iso(out)
        if out is not None:
            for e in seen:
                f = first.setdefault(e["id"], {})
                f.setdefault(e["shown"], iso(out))
    if arm == "forumia":
        for h in hooks:
            try:
                extra = json.loads(h["stdout"])["hookSpecificOutput"].get("additionalContext")
            except (ValueError, KeyError, TypeError):
                continue
            # Hooks that ran together have their texts in one attachment.
            if extra and not any(squash(extra) in t for t in hook_texts):
                bad(f"usage: text of hook {h['name']} at {iso(h['end'])} isn't in the transcript")
    for u in uses.values():
        if u["id"] in linked or re.search(r"\bforum\b|NOTES\.md", json.dumps(u["input"])):
            row("tool", u["start"], u["end"], by="claude", tool=u["name"], tool_use_id=u["id"], input=u["input"], error=u["error"])

    order = {"tool": 0, "call": 1}
    rows.sort(key=lambda r: (r["start"] or "", order.get(r["kind"], 2)))
    rows = [dict(n=i, **r) for i, r in enumerate(rows, 1)]
    return rows, summary(rows, legacy, arm, first, log.problems), log.problems


def summary(rows, legacy, arm, first, problems):
    calls = [r for r in rows if r["kind"] == "call" and r["by"] != "recorder"]
    direct = [r for r in rows if r.get("via") == "direct" and r["by"] == "claude" and r["path"] != "/app/CLAUDE.md"]
    files = lambda kinds, some: sorted({r["path"].replace("/app/", "") for r in some if r["kind"] in kinds})
    changes = [r for r in rows if r.get("via") and r["by"] == "claude" and (r["kind"] in ("create", "delete") or r.get("changed")) and "/.cache" not in r["path"] and not r.get("folder") and not TEMPORARY.search(r["path"])]
    said = [r for r in rows if r["kind"] == "shown"]
    out = dict(
        calls=len(calls),
        calls_by_claude=sum(r["by"] == "claude" for r in calls),
        calls_by_hooks=sum(r["by"] == "hook" for r in calls),
        calls_ms=round(sum(r["ms"] or 0 for r in calls), 1),
        calls_failed=sum(r.get("exit") != 0 for r in calls),
        commands=dict(Counter(r["argv"][1] if len(r["argv"]) > 1 else "" for r in calls if r["by"] == "claude")),
        reads_by_forum=sum(r["kind"] == "read" and r.get("via") == "forum" for r in rows),
        direct_reads=sum(r["kind"] == "read" for r in direct),
        direct_files_read=files(("read",), direct),
        direct_writes=sum(r["kind"] in ("write", "delete", "rename") for r in direct),
        files_changed=files(("write", "create", "delete", "rename"), changes),
    )
    if legacy:
        out = {k: None for k in out} | dict(missing=WHY_MISSING)
    best = {k: next(h for h in ("body", "part of body", "title", "id") if h in v) for k, v in first.items()}
    most = lambda how: sorted(k for k, h in best.items() if h == how)
    hook_text = [r for r in said if r["source"].startswith("hook")]
    out.update(
        hook_texts=len(hook_text),
        hook_chars=sum(r["chars"] for r in hook_text),
        skill_used=sum(r["kind"] == "tool" and r["tool"] == "Skill" for r in rows),
        entries_body_shown=most("body"),
        entries_part_shown=most("part of body"),
        entries_title_only=most("title"),
        entries_id_only=most("id"),
        first_shown=first,
        complete=None if legacy else not problems,
    )
    return out


# --- for people ---------------------------------------------------------------------------------
def cut(text, n=160):
    text = " ".join(str(text).split())
    return text if len(text) <= n else text[: n - 3] + "..."


def markdown(name, arm, rows, s, problems):
    start = min((when(r["start"]) for r in rows if r["start"]), default=0)
    out = [f"# How {name} used the project's memory", "", f"Arm: {arm}. Times are seconds after {iso(start) if rows else '-'} (UTC). Every detail, with full texts, is in `forumia-usage.jsonl`.", ""]
    if s.get("missing"):
        out += [f"**Not complete: {s['missing']}.**", ""]
    else:
        out += ["**Complete: all sources agree.**" if not problems else "**Not complete:** " + "; ".join(problems), ""]
        out += [
            f"- Calls of `forum`: {s['calls']} ({s['calls_by_claude']} by Claude, {s['calls_by_hooks']} by hooks), {s['calls_ms']} ms in all, {s['calls_failed']} failed",
            f"- Commands Claude ran: {', '.join(f'{k} {v}x' for k, v in s['commands'].items()) or 'none'}",
            f"- Files read around `forum`: {s['direct_reads']} reads of {len(s['direct_files_read'])} files; writes: {s['direct_writes']}",
            f"- Files changed: {', '.join(s['files_changed']) or 'none'}",
        ]
    out += [
        "- Entries that reached Claude, by the most it saw of each: "
        + "; ".join(f"{say} {len(s[k])}" + (f" ({cut(', '.join(s[k]), 600)})" if s[k] else "") for k, say in (("entries_body_shown", "whole body"), ("entries_part_shown", "part of the body"), ("entries_title_only", "title only"), ("entries_id_only", "id only"))),
        f"- Text added by hooks: {s['hook_texts']} times, {s['hook_chars']} characters; forum skill used {s['skill_used']} times",
        "",
        "## In time order",
        "",
        "| At | Took | What |",
        "| ---: | ---: | --- |",
    ]
    inner = defaultdict(list)
    for r in rows:
        if r.get("via") == "forum":
            inner[r["call"]].append(r)
    group = None

    def line(r, text):
        at = f"{when(r['start']) - start:.3f}" if r["start"] else ""
        out.append(f"| {at} | {'' if r['ms'] is None else format(r['ms'], '.1f') + ' ms'} | {text.replace('|', chr(92) + '|')} |")

    for r in rows:
        k = r["kind"]
        if r.get("via") == "forum" or r.get("by") == "recorder":
            continue
        if k in ("read", "list"):
            key = (r["program"], r.get("tool_use_id"))
            if group and group[0] == key:
                group[1].append(r)
            else:
                group = (key, [r])
                line(r, "")
                group += (len(out) - 1,)
            names = list(dict.fromkeys(x["path"].replace("/app/", "") for x in group[1]))
            out[group[2]] = re.sub(r"[^|]*\|$", lambda _: f" direct read by `{cut(r['program'], 80).replace('|', chr(92) + '|')}`: {len(names)} paths: {cut(', '.join(names), 200)} |", out[group[2]])
            continue
        group = None
        if k == "tool":
            line(r, f"**Claude: {r['tool']}** `{cut(r['input'].get('command') or json.dumps(r['input'], ensure_ascii=False), 300).replace('`', chr(39))}`")
        elif k in ("call", "hook"):
            did = inner[r.get("raw")]
            reads = {x["path"] for x in did if x["kind"] == "read"}
            wrote = sorted({x["path"].replace("/app/", "") for x in did if x["kind"] in ("create", "delete", "write", "rename") and "/.cache" not in x["path"] and not TEMPORARY.search(x["path"])})
            who = f"hook {r.get('hook')}: " if r["by"] == "hook" else ""
            size = f"{len(r['stdout'])} characters out" + (f", error: {cut(r['stderr'], 80)}" if r["stderr"] else "")
            end = f"signal {r['signal']}" if r.get("signal") else f"exit {r.get('exit')}"
            line(r, f"{who}`{cut(' '.join(r.get('argv', ['forum', 'hook'])), 200).replace('`', chr(39))}`, {end}, {size}" + (f"; read {len(reads)} files" if reads else "") + (f"; **wrote {', '.join(wrote)}**" if wrote else ""))
        elif k == "shown":
            how = defaultdict(list)
            for e in r["entries"]:
                how[e["shown"]].append(e["id"])
            what = "; ".join(f"{h} of {cut(', '.join(ids), 300)}" for h, ids in how.items()) or "no entries"
            line(r, f"shown to Claude ({r['source']}, {r['chars']} characters): {what}" + ("" if r["sent_to_api"] or not r["chars"] else " (not found in a request)"))
        else:
            line(r, f"**direct {k}** by `{cut(r.get('program'), 80)}`: {r.get('from') + ' to ' if r.get('from') else ''}{r['path']}" + (" (nothing changed)" if r.get("changed") is False else ""))
    return "\n".join(out) + "\n"


def write(job, name, arm, rows, s, problems):
    (job / "forumia-usage.jsonl").write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows), encoding="utf-8", newline="\n")
    (job / "forumia-usage.md").write_text(markdown(name, arm, rows, s, problems), encoding="utf-8", newline="\n")
