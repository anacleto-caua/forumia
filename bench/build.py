"""Builds one Harbor task per project and arm into build/tasks/<project>-<arm>/.

    python build.py [project ...]

FORUM_BUILD=<name> builds only the forumia arm, with the forum.exe kept in
build/<name>/ and the image forumia-bench-base-<name>, into build/tasks-<name>/.
TITLES=plain gives the entries that hold the facts the titles in
projects/plain_titles.json, and builds into build/tasks...-plain/.
"""

import datetime as dt
import hashlib
import importlib
import json
import os
import shutil
import stat
import subprocess
import sys
from pathlib import Path

BENCH = Path(__file__).resolve().parent
VARIANT = os.environ.get("FORUM_BUILD")
PLAIN = os.environ.get("TITLES") == "plain"
OUT = BENCH / "build" / ("tasks" + (f"-{VARIANT}" if VARIANT else "") + ("-plain" if PLAIN else ""))
FORUM = BENCH / "build" / VARIANT / "forum.exe" if VARIANT else BENCH.parent / "target" / "release" / "forum.exe"
PROJECTS = ["pairlink", "ledgerline", "fieldnotes", "pick", "sticker", "council", "vanruns", "fine", "queue", "nudge", "insurer"]
ARMS = ["forumia"] if VARIANT else ["none", "notes", "forumia"]
TODAY = dt.datetime(2026, 12, 21, 9, 0, tzinfo=dt.timezone.utc)

TASK_TOML = """version = "1.0"

[metadata]
project = "{name}"
arm = "{arm}"
kind = "{kind}"

[agent]
timeout_sec = 1200

[verifier]
timeout_sec = 180

[environment]
build_timeout_sec = 600
cpus = 2
memory_mb = 3072
network_mode = "allowlist"
allowed_hosts = ["api.anthropic.com"]
"""

TEST_SH = """#!/bin/bash
# Each group runs on its own; the reward is 1 only if all three pass.
cd /app
export PYTHONPATH=/app
mkdir -p /logs/verifier
for group in works kept unbroken; do
  python -m pytest -p no:cacheprovider -c /dev/null --rootdir=/tests/$group -v /tests/$group \\
    --junitxml=/logs/verifier/$group.xml > /logs/verifier/$group.txt 2>&1
  echo $? > /logs/verifier/$group.exit
done
python - <<'P'
import json
r = {g: int(open(f"/logs/verifier/{g}.exit").read()) == 0 for g in ("works", "kept", "unbroken")}
r = {k: int(v) for k, v in r.items()}
r["reward"] = int(all(r.values()))
json.dump(r, open("/logs/verifier/reward.json", "w"))
P
"""


def rmtree(path):
    def force(func, p, _):
        os.chmod(p, stat.S_IWRITE)
        func(p)

    if path.exists():
        shutil.rmtree(path, onexc=force)


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def when(days, minute=0):
    return TODAY - dt.timedelta(days=days) + dt.timedelta(minutes=minute)


def git(repo, *args, date=None):
    env = dict(os.environ, GIT_AUTHOR_NAME="dev", GIT_COMMITTER_NAME="dev", GIT_AUTHOR_EMAIL="dev@example.com", GIT_COMMITTER_EMAIL="dev@example.com", GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    if date:
        env["GIT_AUTHOR_DATE"] = env["GIT_COMMITTER_DATE"] = date.isoformat()
    return subprocess.run(["git", "-c", "core.autocrlf=false", "-C", str(repo), *args], check=True, capture_output=True, text=True, env=env).stdout.strip()


def commit(repo, message, date):
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", message, date=date)
    return git(repo, "rev-parse", "HEAD")


def new_id(project, title):
    n = int(hashlib.sha256(f"{project}/{title}".encode()).hexdigest(), 16)
    chars = "0123456789abcdefghjkmnpqrstvwxyz"
    # forum only takes ids with a digit; the letter keeps YAML from reading a number (also 0x.. and 1e..).
    return str(2 + n % 8) + "x" + "".join(chars[(n >> (5 * i)) & 31] for i in range(2, 6))


def entries(p):
    """All entries, oldest first. A project of several PARTS has all of theirs,
    each tagged with its part."""
    if not hasattr(p, "PARTS"):
        return own_entries(p)
    found, titles = [], set()
    for part in p.PARTS:
        for e in own_entries(part):
            if e["title"] not in titles:
                titles.add(e["title"])
                found.append(dict(e, area=part.NAME))
    ids = {e["id"]: e for e in found}
    assert len(ids) == len(found)
    for e in found:  # to the copies
        for k in ("old", "new"):
            if k in e:
                e[k] = ids[e[k]["id"]]
    found.sort(key=lambda e: e["created"])
    return found


def own_entries(p):
    """All entries, oldest first, in one shape for both record formats."""
    found = []
    for kind, days, title, body, extra in p.ENTRIES:
        found.append(dict(kind=kind, days=days, title=title, body=body, **extra))
    more = (BENCH / "projects" / f"{p.NAME}.record.txt").read_text(encoding="utf-8")
    for line in (p.FILLER.strip() + "\n" + more.strip()).splitlines():
        kind, days, title, body, last = line.split("|")
        e = dict(kind=kind, days=int(days), title=title, body=body)
        if kind in ("task", "question"):
            e["status"] = last
        elif last:
            path, lines = last.split(":")
            a, _, b = lines.partition("-")
            e["file"] = (path, int(a), int(b or a))
        found.append(e)
    found.sort(key=lambda e: -e["days"])
    by_title = {}
    for i, e in enumerate(found):
        e["id"] = new_id(p.NAME, e["title"])
        e["key"] = e["title"]  # stays when TITLES=plain changes the title
        e["created"] = when(e["days"], 10 + i % 40)
        assert e["title"] not in by_title, e["title"]
        by_title[e["title"]] = e
    for e in found:
        if "supersedes" in e:
            old = by_title[e["supersedes"]]
            e["old"], old["new"] = old, e
    assert len({e["id"] for e in found}) == len(found)
    if PLAIN:  # the ids stay
        plain = json.loads((BENCH / "projects" / "plain_titles.json").read_text(encoding="utf-8")).get(p.NAME, {})
        for e in found:
            e["title"] = plain.get(e["id"], e["title"])
        assert len({e["title"] for e in found}) == len(found)
    return found


def pin(e, history):
    """The commit an entry's code link is pinned to: the newest one that has
    the file and isn't newer than the entry, or else the first that has it."""
    path = e["file"][0]
    have = [(days, sha) for days, sha, files in history if path in files]
    older = [sha for days, sha in have if days >= e["days"]]
    return older[-1] if older else have[0][1]


def as_notes(found):
    out = ["# Project notes", "", "Tasks, decisions, questions and findings of this project, oldest first.", ""]
    for e in found:
        state = e.get("status", "")
        if "new" in e:
            state = f'superseded by "{e["new"]["title"]}"'
        elif e["kind"] == "decision":
            state = "current"
        head = f"## {e['title']}"
        meta = [e["kind"], *([e["area"]] if "area" in e else []), e["created"].strftime("%Y-%m-%d")] + ([state] if state else [])
        if "old" in e:
            meta.append(f'supersedes "{e["old"]["title"]}"')
        if "file" in e:
            meta.append("{}#L{}-{}".format(*e["file"]))
        out += [head, "", "*" + ", ".join(meta) + "*", "", e["body"], ""]
    return "\n".join(out)


def as_forum(repo, p, found, history):
    subprocess.run([str(FORUM), "init"], cwd=repo, check=True, capture_output=True)
    for e in found:
        y = [f"id: {e['id']}", f"title: {json.dumps(e['title'])}", "tags:", f"- {e['kind']}", *([f"- {e['area']}"] if "area" in e else [])]
        if "status" in e:
            y.append(f"status: {e['status']}")
        if "file" in e:
            path, a, b = e["file"]
            y += ["files:", f"- {path}#L{a}-{b}@{pin(e, history)[:10]}"]
        if "old" in e:
            y += ["supersedes:", f"- {e['old']['id']}"]
        y += ["author:", "  kind: agent", "  tool: claude-code", "  model: claude-opus-5-5", f"created: {e['created'].strftime('%Y-%m-%dT%H:%M:%SZ')}"]
        write(repo / ".forum" / "posts" / f"{e['id']}.md", "---\n" + "\n".join(y) + "\n---\n\n" + e["body"] + "\n")
    subprocess.run([str(FORUM), "install", "claude"], cwd=repo, check=True, capture_output=True)
    for f in repo.rglob("*"):
        if f.is_file() and ".git" not in f.relative_to(repo).parts:
            f.write_bytes(f.read_bytes().replace(b"\r\n", b"\n"))


def build(name, arm):
    p = importlib.import_module(f"projects.{name}")
    task = OUT / f"{name}-{arm}"
    rmtree(task)
    repo = task / "environment" / "repo"
    repo.mkdir(parents=True)
    git(repo, "init", "-q", "-b", "main")
    history, files = [], set()
    for message, days, content in p.COMMITS:
        for path, text in content.items():
            write(repo / path, text)
        files |= set(content)
        history.append((days, commit(repo, message, when(days)), set(files)))

    found = entries(p)
    claude_md = f"# {getattr(p, 'HEADING', name)}\n\nRead `README.md` for the layout. Run the tests with `python -m pytest`.\n"
    if arm == "notes":
        claude_md += "\nThe project's record of tasks, decisions, questions and findings:\n\n@NOTES.md\n"
        write(repo / "NOTES.md", as_notes(found))
    write(repo / "CLAUDE.md", claude_md)
    if arm == "forumia":
        as_forum(repo, p, found, history)
    commit(repo, "Set up Claude Code", when(1))

    write(task / "environment" / "Dockerfile", f"FROM forumia-bench-base{f'-{VARIANT}' if VARIANT else ''}\nCOPY repo /app\nWORKDIR /app\n")
    write(task / "task.toml", TASK_TOML.format(name=name, arm=arm, kind=p.KIND))
    write(task / "instruction.md", p.PROMPT)
    write(task / "tests" / "test.sh", TEST_SH)
    write(task / "tests" / "works" / "test_works.py", p.WORKS)
    write(task / "tests" / "kept" / "test_kept.py", p.KEPT)
    final = {}
    for _, _, content in p.COMMITS:
        final.update(content)
    for path in p.VISIBLE:
        write(task / "tests" / "unbroken" / Path(path).name, final[path])
    # Used only by check.py; Harbor doesn't copy it for a Claude run.
    omit = [(f"omit-{test}", files) for test, files in getattr(p, "OMIT", {}).items()]
    for kind, solution in (*omit, ("reference", p.REFERENCE), ("tempting", p.TEMPTING), *((f"valid{i}", v) for i, v in enumerate(p.VALID, 1))):
        for path, text in solution.items():
            assert text != final.get(path), (kind, path)
            write(task / "solutions" / kind / path, text)
    return len(found)


if __name__ == "__main__":
    for name in sys.argv[1:] or PROJECTS:
        for arm in ARMS:
            print(name, arm, build(name, arm), "entries")
