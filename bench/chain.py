"""Benchmark B: a chain of sessions on one project, from an empty record.

    python chain.py check                    the gate, without Claude
    .venv/Scripts/python chain.py run <batch> <model> [arm ...]

Each session starts with the files the one before left, in a new container.
`run` spends the user's subscription. An arm stops at the first attempt that
isn't recorded completely; running it again goes on from there.
"""

import json
import subprocess
import sys
import tarfile
from concurrent.futures import ThreadPoolExecutor

import build
from build import OUT, TASK_TOML, TEST_SH, commit, git, rmtree, write
from projects import vetbook as p

import datetime as dt

ARMS = ["notes", "forumia"]
CHAIN = OUT.parent / "chain"

CLAUDE_MD = """# vetbook

Read `README.md` for the layout. Run the tests with `python -m pytest`. Commit your work when a request is done.
"""
# Says for a plain file what `forum install claude` says for a forum.
NOTES_MD = """
## Project notes

`NOTES.md` is this repo's memory: tasks, decisions, questions and findings.

- Before re-deciding or reworking something, look in it.
- Write a non-obvious finding or decision there, with the date and the reason.
- When something no longer holds, say so there instead of deleting it.

@NOTES.md
"""


def first_repo(repo, arm):
    repo.mkdir(parents=True)
    git(repo, "init", "-q", "-b", "main")
    for path, text in p.BASE.items():
        write(repo / path, text)
    now = dt.datetime.now(dt.timezone.utc)
    commit(repo, "Start vetbook: bookings", now - dt.timedelta(days=3))
    write(repo / "CLAUDE.md", CLAUDE_MD + (NOTES_MD if arm == "notes" else ""))
    if arm == "notes":
        write(repo / "NOTES.md", "# Project notes\n")
    else:
        build.as_forum(repo, p, [], [])
    commit(repo, "Set up Claude Code", now - dt.timedelta(days=2))


def next_repo(repo, after, step):
    """The files the last session left; what it didn't commit is committed."""
    with tarfile.open(after) as tar:
        tar.extractall(repo.parent / "x", filter="data")
    (repo.parent / "x" / "app").rename(repo)
    (repo.parent / "x").rmdir()
    if git(repo, "status", "--porcelain"):
        commit(repo, p.STEPS[step - 2]["title"], dt.datetime.now(dt.timezone.utc))


def tests(task, step):
    """This step's checks, and those of all steps before it as `unbroken`."""
    now = p.STEPS[step - 1]
    write(task / "tests" / "test.sh", TEST_SH)
    write(task / "tests" / "works" / "test_works.py", p.HELP + "\n" + now["works"])
    write(task / "tests" / "kept" / "test_kept.py", p.HELP + "\n" + now["kept"])
    write(task / "tests" / "unbroken" / "test_store.py", p.BASE_TEST)
    for i, s in enumerate(p.STEPS[: step - 1], 1):
        write(task / "tests" / "unbroken" / f"test_step{i}.py", p.HELP + "\n" + s["works"] + "\n" + s["kept"])


def make(folder, arm, step, after=None):
    task = folder / f"{step:02}-{arm}"
    rmtree(task)
    repo = task / "environment" / "repo"
    repo.parent.mkdir(parents=True)
    if step == 1:
        first_repo(repo, arm)
    else:
        next_repo(repo, after, step)
    write(task / "environment" / "Dockerfile", "FROM forumia-bench-base\nCOPY repo /app\nWORKDIR /app\n")
    write(task / "task.toml", TASK_TOML.format(name=f"{p.NAME}{step}", arm=arm, kind="chain"))
    write(task / "instruction.md", p.STEPS[step - 1]["prompt"])
    tests(task, step)
    return task


def grade(job):
    """One solution of one step, in the real image."""
    step, kind, files = job
    folder = CHAIN / "check" / f"{step}-{kind}"
    rmtree(folder)
    for path, text in files.items():
        write(folder / "app" / path, text)
    tests(folder, step)
    script = "cp -r /t/app/. /app/; cp -r /t/tests /tests; bash /tests/test.sh; cat /logs/verifier/reward.json; echo; cat /logs/verifier/*.txt | grep ^FAILED"
    r = subprocess.run(["docker", "run", "--rm", "-v", f"{folder}:/t:ro", "-w", "/app", "forumia-bench-base", "bash", "-c", script], capture_output=True, text=True)
    lines = r.stdout.strip().splitlines()
    failed = {line.split("::")[1].split("[")[0].split(" ")[0] for line in lines if line.startswith("FAILED")}
    got = json.loads(next(x for x in lines if x.startswith("{")))
    if kind == "before":
        ok = not got["works"] and got["unbroken"]
    elif kind == "reference":
        ok = got["reward"] == 1
    else:  # does the work but forgets one thing; that can fail an older check too
        ok = got["works"] and not got["kept"] and kind in failed
    return ok, step, kind, got, sorted(failed)


def check():
    jobs, files = [], dict(p.BASE)
    for i, s in enumerate(p.STEPS, 1):
        jobs.append((i, "before", dict(files)))
        jobs += [(i, name, files | bad) for name, bad in s["tempting"].items()]
        files |= s["reference"]
        jobs.append((i, "reference", dict(files)))
    with ThreadPoolExecutor(6) as pool:
        results = list(pool.map(grade, jobs))
    for ok, step, kind, got, failed in results:
        print("ok  " if ok else "FAIL", step, kind, "" if ok else (got, failed))
    print(sum(r[0] for r in results), "of", len(results))
    return all(r[0] for r in results)


def run_arm(batch, model, arm):
    import record
    import run

    after = None
    for step in range(1, len(p.STEPS) + 1):
        name = f"{batch}-{step}-{p.NAME}-{arm}"
        job = run.JOBS / name
        if not job.exists():
            task = make(CHAIN / batch, arm, step, after)
            _, process = run.start(batch, model, step, f"{p.NAME}-{arm}", task)
            process.wait()
        with LOCK:
            row = record.record(job, run.token())
        failed = [k for d in row.get("tests", {}).values() for k, ok in (d or {}).items() if not ok]
        print(json.dumps({k: row.get(k) for k in ("attempt", "works", "kept", "unbroken", "ended", "cost_usd", "agent_sec", "problems")} | {"failed": failed}), flush=True)
        if row["problems"]:
            print(f"{arm} stops at session {step}", flush=True)
            return False
        after = next(job.glob("*/agent/project/after.tgz"))
    return True


if __name__ == "__main__":
    if sys.argv[1] == "check":
        sys.exit(not check())
    import threading

    LOCK = threading.Lock()  # record.py rewrites shared files
    batch, model, *arms = sys.argv[2:]
    with ThreadPoolExecutor() as pool:
        ok = list(pool.map(lambda a: run_arm(batch, model, a), arms or ARMS))
    sys.exit(not all(ok))
