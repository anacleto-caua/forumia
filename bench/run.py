"""Runs one batch of attempts, one container each, then records them.

    .venv/Scripts/python run.py <batch> <model> <project>-<arm> [...]

Spends the user's subscription. The token is read from the environment or the
Windows user environment, handed to Harbor's process only, and searched for in
everything that was saved.
"""

import json
import os
import random
import subprocess
import sys
import time
from pathlib import Path

import record
from agent import ENV
from build import OUT

BENCH = Path(__file__).resolve().parent
HARBOR = BENCH / ".venv" / "Scripts" / "harbor.exe"
JOBS = BENCH / "runs" / "jobs"


def token():
    value = os.environ.get("CLAUDE_CODE_OAUTH_TOKEN")
    if not value:
        import winreg

        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
            value = winreg.QueryValueEx(key, "CLAUDE_CODE_OAUTH_TOKEN")[0]
    return value.strip()


def start(batch, model, order, task, path=None):
    name = f"{batch}-{order}-{task}"
    assert not (JOBS / name).exists(), f"{name} was already run"
    # Nothing from the Claude session that starts this may reach Harbor.
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith(("CLAUDE", "ANTHROPIC", "OTEL"))}
    env.update(CLAUDE_CODE_OAUTH_TOKEN=token(), CLAUDE_FORCE_OAUTH="1", PYTHONPATH=str(BENCH), PYTHONUTF8="1", HARBOR_TELEMETRY="0", DO_NOT_TRACK="1")
    cmd = [str(HARBOR), "run", "-p", str(path or OUT / task), "-a", "agent:RecordedClaudeCode", "-m", f"anthropic/{model}", "--effort", "medium"]
    for kwarg in ("version=2.1.356", "max_turns=60", "disable_web_search=true"):
        cmd += ["--ak", kwarg]
    for k, v in ENV.items():
        cmd += ["--ae", f"{k}={v}"]
    cmd += ["-o", str(JOBS), "--job-name", name, "-n", "1", "-y"]
    log = open(BENCH / "runs" / f"{name}.log", "w", encoding="utf-8")
    return name, subprocess.Popen(cmd, env=env, stdout=log, stderr=subprocess.STDOUT, cwd=BENCH)


if __name__ == "__main__":
    batch, model, *tasks = sys.argv[1:]
    JOBS.mkdir(parents=True, exist_ok=True)
    random.shuffle(tasks)
    started = time.time()
    running = []
    for order, task in enumerate(tasks, 1):
        running.append(start(batch, model, order, task))
        time.sleep(2)
    for name, process in running:
        process.wait()
    print(f"{len(running)} attempts in {time.time() - started:.0f} s")
    bad = 0
    for name, _ in running:
        row = record.record(JOBS / name, token())
        print(json.dumps({k: row.get(k) for k in ("attempt", "success", "works", "kept", "unbroken", "ended", "cost_usd", "agent_sec", "problems")}))
        bad += bool(row["problems"])
    sys.exit(bad > 0)
