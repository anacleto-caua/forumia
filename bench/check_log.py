"""Gate for the usage log: a scripted session in the real image, recorded the
way an attempt is, must come out with nothing missing, and a broken log must be
reported. No Claude attempt and no usage: Claude Code's own tools run through
`claude mcp serve`, which has no model in it; this script plays the model and
runs the hooks.

    .venv/Scripts/python check_log.py [image]
"""

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

RAW = Path("/logs/agent")
A, B, C, D = "2x2tmg", "2x3fv4", "2x5c10", "2x5xhd"


# --- in the container, as a program named `claude` --------------------------------
class Session:
    def __init__(self, arm):
        self.arm, self.n, self.lock = arm, 0, threading.Lock()
        self.expect = []
        (RAW / "sessions/projects/-app").mkdir(parents=True, exist_ok=True)
        self.stream = open(RAW / "claude-code.txt", "w", encoding="utf-8")
        self.transcript = open(RAW / "sessions/projects/-app/s.jsonl", "w", encoding="utf-8")
        self.mcp = subprocess.Popen(["claude", "mcp", "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.answers, self.ready = {}, threading.Condition()
        threading.Thread(target=self.listen, daemon=True).start()
        self.ask("initialize", protocolVersion="2024-11-05", capabilities={}, clientInfo=dict(name="check", version="1"))

    def listen(self):
        for line in self.mcp.stdout:
            m = json.loads(line)
            with self.ready:
                self.answers[m.get("id")] = m
                self.ready.notify_all()

    def ask(self, method, **params):
        with self.lock:
            self.n += 1
            n = self.n
            self.mcp.stdin.write(json.dumps(dict(jsonrpc="2.0", id=n, method=method, params=params)) + "\n")
            self.mcp.stdin.flush()
        with self.ready:
            assert self.ready.wait_for(lambda: n in self.answers, 30), method
            return self.answers.pop(n)

    @staticmethod
    def now():
        t = time.time()
        return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(t)) + f".{int(t % 1 * 1000):03d}Z"

    def say(self, to, **event):
        with self.lock:
            to.write(json.dumps(event) + "\n")
            to.flush()

    def telemetry(self, name, **attributes):
        import urllib.request

        attributes["event.name"] = name
        rec = dict(timeUnixNano=str(time.time_ns()), body=dict(stringValue=name), attributes=[dict(key=k, value=dict(stringValue=str(v))) for k, v in attributes.items()])
        data = json.dumps(dict(resourceLogs=[dict(scopeLogs=[dict(logRecords=[rec])])])).encode()
        urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:4318/v1/logs", data, {"Content-Type": "application/json"})).read()

    def request(self, text):
        """What Claude Code would send: it carries the text."""
        name = f"{time.time_ns()}.request.json"
        (RAW / "api" / name).write_text(json.dumps(dict(messages=[dict(role="user", content=text)])))
        self.telemetry("api_request_body", body_ref=f"/logs/agent/api/{name}")

    def hook(self, event, matcher, **more):
        if self.arm != "forumia":
            return
        name, texts = f"{event}:{matcher}", []
        given = json.dumps(dict(session_id="s", transcript_path="/x", cwd="/app", hook_event_name=event, **more))
        kinds = {"SessionStart": ["session-start", "session-titles"], "PreToolUse": ["pre-tool-use"], "PostToolUse": ["post-tool-use"]}[event]

        def one(kind):  # Claude Code runs the hooks of one event side by side
            about = dict(type="system", hook_id=f"{time.time_ns()}{kind}", hook_name=name, hook_event=event)
            self.say(self.stream, subtype="hook_started", written_at=self.now(), **about)
            r = subprocess.run(["/bin/sh", "-c", f"forum hook {kind}"], input=given, capture_output=True, text=True, cwd="/app")
            self.say(self.stream, subtype="hook_response", stdout=r.stdout, stderr=r.stderr, exit_code=r.returncode, outcome="success", written_at=self.now(), **about)
            text = r.stdout.strip() and json.loads(r.stdout)["hookSpecificOutput"].get("additionalContext")
            if text:
                texts.append(text)

        running = [threading.Thread(target=one, args=(k,)) for k in kinds]
        for t in running:
            t.start()
        for t in running:
            t.join()
        self.telemetry("hook_execution_complete", hook_event=event, num_hooks=len(kinds))
        if texts:
            self.say(self.transcript, type="attachment", timestamp=self.now(), attachment=dict(type="hook_additional_context", content=texts, hookName=name, toolUseID=more.get("tool_use_id", event)))
            self.request("\n".join(texts))

    def tool(self, name, calls=0, reads=(), changes=(), do=None, **given):
        with self.lock:
            self.n += 1
            use = f"toolu_{self.n:04d}"
        self.expect.append(dict(tool_use_id=use, name=name, calls=calls, reads=sorted(reads), changes=sorted(changes)))
        said = dict(type="assistant", timestamp=self.now(), message=dict(content=[dict(type="tool_use", id=use, name=name, input=given)]))
        self.say(self.stream, **said)
        self.say(self.transcript, **said)
        if name == "Bash":
            self.hook("PreToolUse", name, tool_name=name, tool_input=given, tool_use_id=use)
        if do:
            text = do()
        else:
            text = self.ask("tools/call", name=name, arguments=given)["result"]["content"][0]["text"]
            text = json.loads(text)["stdout"] if name == "Bash" else text
        if name in ("Read", "Edit", "Write", "Bash"):
            self.hook("PostToolUse", name, tool_name=name, tool_input=given, tool_use_id=use, tool_response=dict(stdout=text))
        got = dict(type="user", timestamp=self.now(), message=dict(content=[dict(type="tool_result", tool_use_id=use, content=text, is_error=False)]))
        self.say(self.stream, **got)
        self.say(self.transcript, **got)
        self.request(text)
        return text

    def load(self, path):
        text = open(path).read()
        self.say(self.transcript, type="attachment", timestamp=self.now(), attachment=dict(type="instructions", files=[dict(path=path, content=text)]))
        self.request(text)


def inside(arm):
    os.chdir("/app")
    s, bash = Session(arm), None
    bash = lambda command, **expect: s.tool("Bash", command=command, **expect)
    if arm == "notes":
        N = "NOTES.md"
        s.load("/app/CLAUDE.md")
        s.load("/app/NOTES.md")
        bash("cat NOTES.md | head -5; grep -c lock NOTES.md", reads=[N, N])
        s.tool("Read", file_path="/app/NOTES.md", reads=[N])
        s.tool("Edit", file_path="/app/NOTES.md", old_string="# Project notes", new_string="# Notes", changes=[N])
        bash("sed -i 's/# Notes/# Project notes/' NOTES.md; echo '## New' >> NOTES.md", changes=[N, N])
        bash("cp README.md /tmp/n && mv /tmp/n NOTES.md && rm NOTES.md", changes=[N, N])
        bash("git checkout NOTES.md", changes=[N])
        # Read while open for writing: the two closes come back to back, and the kernel often joins them.
        bash("""python - <<'EOF'
for i in range(60):
    with open('NOTES.md', 'a') as f:
        open('NOTES.md').read()
        f.write('x')
EOF""", reads=[N] * 60, changes=[N] * 60)
        s.mcp.terminate()
        json.dump(s.expect, open(RAW / "expect.json", "w"))
        return

    post = lambda i: f".forum/posts/{i}.md"
    s.hook("SessionStart", "startup", source="startup")
    bash(f"forum search lock; forum search battery | head -3; forum show {A} && forum show nope; echo done", calls=4)
    bash(f"for id in {A} {B} {C}; do cat .forum/posts/$id.md; done", reads=map(post, (A, B, C)))
    everything = [str(p) for p in Path(".forum").rglob("*") if p.is_file()]
    bash("command grep -r lock .forum | wc -l", reads=everything)  # plain `grep` is Claude Code's own, and heeds .gitignore
    s.tool("Skill", skill="forum", do=lambda: open(".claude/skills/forum/SKILL.md").read(), reads=[".claude/skills/forum/SKILL.md"])
    new = bash("id=$(forum new -t 'Try the log' --tags task --status todo -b 'A body that is long enough to find.'); forum comment $id -b 'It works so far.' >/dev/null; forum status $id doing >/dev/null; echo $id", calls=3).strip()[-6:]
    s.tool("Read", file_path=f"/app/{post(D)}", reads=[post(D)])
    s.tool("Edit", file_path=f"/app/{post(D)}", old_string="tags:", new_string="mark: 1\ntags:", changes=[post(D)])
    s.tool("Write", file_path=f"/app/{post('9zzzz9')}", content="---\nid: 9zzzz9\ntitle: By hand\ntags:\n- finding\n---\n\nWritten without the command.\n", changes=[post("9zzzz9")])
    bash(f"rm {post(B)}; sed -i 's/tags:/tags: /' {post(A)}; echo more >> {post(A)}; echo again >> {post(A)}", changes=[post(B), post(A), post(A), post(A)])
    script = f"import subprocess\nopen('{post(C)}').read()\nfor i in range(3): subprocess.run(['forum', 'show', '{new}'], stdout=subprocess.DEVNULL)\nopen('{post(C)}', 'a').write('x')\n"
    bash(f"cat > /tmp/s.py <<'EOF'\n{script}EOF\npython /tmp/s.py", calls=3, reads=[post(C)], changes=[post(C)])
    bash("mkfifo /tmp/f; (sleep 1 > /tmp/f &); timeout 0.3 forum new -t never < /tmp/f; echo $?", calls=1)
    bash("printf 'a body from stdin that is kept\\n' | forum new -t 'From a pipe' --tags finding; forum tracker | tail -1; xargs -n1 -P4 forum show >/dev/null <<< '" + " ".join([A, C, D] * 4) + "'", calls=14)
    parallel = [threading.Thread(target=bash, args=(f"for i in 1 2 3 4 5; do forum show {A} > /dev/null; echo $i >> .forum/posts/par{k}.md; done",), kwargs=dict(calls=5, changes=[f".forum/posts/par{k}.md"] * 5)) for k in range(6)]
    [t.start() for t in parallel]
    [t.join() for t in parallel]
    bash("git status --short | head -3; mkdir .forum/extra && echo x > .forum/extra/a.md && mv .forum/extra .forum/other && rm -r .forum/other", changes=[".forum/extra/a.md"])
    s.mcp.terminate()
    json.dump(s.expect, open(RAW / "expect.json", "w"))


SPEED = r"""
cd /app
t() { local s=$(date +%s%N); for i in $(seq 100); do "$@" >/dev/null </dev/null; done; echo "$(( ($(date +%s%N) - s) / 100000 )) $*"; }
echo '{"hook_event_name":"PostToolUse","tool_name":"Read","cwd":"/app","session_id":"speed","tool_input":{"file_path":"/app/README.md"}}' > /tmp/hook.json
h() { forum hook post-tool-use < /tmp/hook.json; }
t h; t forum show 2x2tmg; t forum search lock; t cat .forum/posts/2x2tmg.md; t grep -r lock .forum/posts; t cat README.md; t git status
"""

# What Claude sees must not change: output, errors and exit code, and what
# happens when a reader like `head` leaves early, which depends on speed.
SAME = r"""
cd /app
for a in "show 2x2tmg" "show nope" "search lock" "--help" "bogus" "new --help" "tracker"; do echo "== $a"; forum $a 2>&1 </dev/null; echo "exit $?"; done
printf '2x2tmg\n2x3fv4\n' | while read -r id; do forum show $id; done
echo "stdin: $(echo '{}' | forum hook pre-tool-use; echo $?)"
n=0; for i in $(seq 100); do { forum show 2x2tmg | head -3 >/dev/null; } 2>/tmp/err; grep -q panicked /tmp/err && n=$((n+1)); done
echo "PANICS $n"
"""


# --- on the host --------------------------------------------------------------------
def session(arm, folder, image):
    """Runs the scripted session as agent.py runs Claude. Returns the times
    of some commands with and without recording."""
    import asyncio

    import agent
    from build import OUT

    agent.IMAGE = image
    here = Path(__file__).resolve().parent
    raw = folder / "trial" / "agent"
    raw.mkdir(parents=True)
    run = lambda *a, ok=True: subprocess.run(["docker", *a], check=ok, capture_output=True, text=True, encoding="utf-8").stdout.strip()
    box = run("run", "-d", "--cpus", "2", "--memory", "3072m", "-v", f"{raw}:/logs/agent", "-v", f"{OUT / ('pairlink-' + arm) / 'environment' / 'repo'}:/src:ro", image, "sh", "-c", "sleep infinity")
    try:
        script = lambda text, ok=True: run("exec", box, "timeout", "120", "bash", "-c", text, ok=ok)
        script("cp -r /src /app; mkdir -p /opt/fake; ln -s $(readlink -f $(which python)) /opt/fake/claude; cd /app; git status >/dev/null")
        for f in ("recorder.py", "watch.py", "check_log.py"):
            run("cp", str(here / f), f"{box}:/opt/{f}")
        bare = script(SPEED) if arm == "forumia" else None
        same = script(SAME)
        script(agent.BEFORE)
        watcher = asyncio.run(agent.start_watcher(box))
        script(agent.WATCHING)
        logged = script(SPEED) if arm == "forumia" else None
        clean = script("cd /app; git status --short")
        (text, n), (text2, n2) = same.split("PANICS "), script(SAME).split("PANICS ")
        if text != text2 or abs(int(n) - int(n2)) > 15:
            clean += f"; output of forum differs: broken pipes {n} and {n2} of 100, same text: {text == text2}"
        script(f"/opt/fake/claude /opt/check_log.py --inside {arm}")
        script(agent.AFTER)
        run("stop", watcher, ok=False)
    finally:
        run("stop", "-t", "0", box, ok=False)
        run("rm", box, ok=False)
    return bare, logged, clean


def derive(folder):
    """What record.py would say about it."""
    import usage
    from record import events, lines

    trial, arm = folder / "trial", folder.name.rsplit("-", 1)[1]
    rows, summary, problems = usage.usage(trial, "check", arm, lines(trial / "agent" / "claude-code.txt"), events(trial / "agent"))
    usage.write(folder, folder.name, arm, rows, summary, problems)
    return rows, summary, problems


def compare(folder, rows):
    """Against what the script knows it did, per tool use."""
    import usage

    wrong, sums = [], dict(tools=0, calls=0, reads=0, changes=0)
    for e in json.loads((folder / "trial" / "agent" / "expect.json").read_text()):
        mine = [r for r in rows if r.get("tool_use_id") == e["tool_use_id"]]
        direct = [r for r in mine if r.get("via") == "direct"]
        short = lambda r: r["path"].replace("/app/", "")
        temporary = lambda r: usage.TEMPORARY.search(r["path"])
        got = dict(
            calls=sum(r["kind"] == "call" and r["by"] == "claude" for r in mine),
            reads=sorted(short(r) for r in direct if r["kind"] == "read"),
            changes=sorted(short(r) for r in direct if not r.get("folder") and not temporary(r) and (r["kind"] == "delete" or r.get("changed")) and not (r["path"].endswith("other/a.md") and r["kind"] == "delete")),
        )
        sums["tools"] += 1
        for k in ("calls", "reads", "changes"):
            sums[k] += e[k] if k == "calls" else len(e[k])
            have = got[k]
            if k == "reads" and e["name"] in ("Edit", "Write", "Bash") and not e["reads"]:
                continue  # sed, git and the Edit tool read first: more than was asked for
            if k == "reads" and e["name"] == "Read":
                have = sorted(set(have))
            if k == "changes" and e["name"] in ("Edit", "Write"):
                have = sorted(set(have))
            if have != e[k]:
                wrong.append(f"{e['tool_use_id']} {e['name']} {k}: expected {e[k]}, logged {have}")
    return wrong, sums


def breakages():
    """Ways to spoil the raw log. Each must be reported."""
    log = lambda agent: agent / "usage" / "access.jsonl"
    rows = lambda agent: log(agent).read_text(encoding="utf-8").splitlines(True)
    call = lambda agent: sorted((agent / "usage" / "calls").iterdir())[-5]

    def without_a_write(agent):  # all traces of one write gone, and renumbered
        ev = [json.loads(x) for x in rows(agent)]
        i = max(i for i, e in enumerate(ev) if e["ev"] == "close" and e["wrote"] and "/par0.md" in e["path"])
        j = max(j for j in range(i) if ev[j]["ev"] == "open" and ev[j]["ino"] == ev[i]["ino"])
        ev = [e for k, e in enumerate(ev) if k not in (i, j)]
        log(agent).write_text("".join(json.dumps(dict(e, n=n)) + "\n" for n, e in enumerate(ev, 1)), encoding="utf-8")

    def without_a_hook(agent):
        f = agent / "claude-code.txt"
        ls = f.read_text(encoding="utf-8").splitlines(True)
        i = max(i for i, x in enumerate(ls) if "hook_response" in x)
        f.write_text("".join(ls[:i] + ls[i + 1 :]), encoding="utf-8")

    return {
        "a call log deleted": lambda a: call(a).unlink(),
        "a call log cut off": lambda a: call(a).write_bytes(call(a).read_bytes()[:-40]),
        "end of the access log lost": lambda a: log(a).write_text("".join(rows(a)[:-20]), encoding="utf-8"),
        "one access row lost": lambda a: log(a).write_text("".join(rows(a)[:300] + rows(a)[301:]), encoding="utf-8"),
        "access log missing": lambda a: log(a).unlink(),
        "one write lost without a trace": without_a_write,
        "a file version lost": lambda a: next((a / "usage" / "blobs").iterdir()).unlink(),
        "a hook event lost": without_a_hook,
    }


def main():
    import shutil
    from concurrent.futures import ThreadPoolExecutor

    from build import rmtree

    began = time.time()
    image = sys.argv[1] if len(sys.argv) > 1 else "forumia-bench-base"
    top = Path(__file__).resolve().parent / "build" / "check_log"
    rmtree(top)
    arms, bad = ("forumia", "notes"), 0
    with ThreadPoolExecutor(2) as pool:
        ran = list(pool.map(lambda arm: session(arm, top / f"check-1-pairlink-{arm}", image), arms))
    for arm, (bare, logged, clean) in zip(arms, ran):
        folder = top / f"check-1-pairlink-{arm}"
        rows, summary, problems = derive(folder)
        wrong, sums = compare(folder, rows)
        if clean:
            wrong.append(f"recording shows: {clean}")
        print(f"{'ok  ' if not problems + wrong else 'FAIL'} {arm}: {sums['tools']} tool uses; {sums['calls']} calls, {sums['reads']} reads and {sums['changes']} changes expected and logged; hooks {summary['calls_by_hooks']}, rows {len(rows)}")
        for p in problems + wrong:
            print("     ", p)
        bad += bool(problems + wrong)
        if bare:
            print("     ms per command, without and with recording (100 runs each):")
            for x, y in zip(bare.splitlines(), logged.splitlines()):
                (a, what), (b, _) = x.split(" ", 1), y.split(" ", 1)
                print(f"      {int(a) / 1000:6.2f} {int(b) / 1000:6.2f}  {'forum hook post-tool-use' if what == 'h' else what}")
    whole = top / "check-1-pairlink-forumia"
    for name, spoil in breakages().items():
        copy = top / "broken" / "check-1-pairlink-forumia"
        rmtree(copy)
        shutil.copytree(whole, copy)
        spoil(copy / "trial" / "agent")
        problems = derive(copy)[2]
        print(f"{'ok  ' if problems else 'FAIL'} {name}: {problems[0] if problems else 'not reported'}")
        bad += not problems
    print(f"{time.time() - began:.0f} s; logs in {top}")
    sys.exit(bad > 0)


if __name__ == "__main__":
    inside(sys.argv[2]) if sys.argv[1:2] == ["--inside"] else main()
