"""Harbor's Claude Code agent plus the recorder: telemetry, raw API bodies,
machine load, the project before and after, every call of `forum` and every
use of the project's memory files. Same in every arm."""

import asyncio
import re
import shlex
from pathlib import Path

from harbor.agents.installed.claude_code import ClaudeCode

HERE = Path(__file__).resolve().parent
LIMIT_SEC = 900
IMAGE = "forumia-bench-base"

ENV = {
    "CLAUDE_CODE_ENABLE_TELEMETRY": "1",
    "CLAUDE_CODE_ENHANCED_TELEMETRY_BETA": "1",
    "OTEL_METRICS_EXPORTER": "otlp",
    "OTEL_LOGS_EXPORTER": "otlp",
    "OTEL_TRACES_EXPORTER": "otlp",
    "OTEL_EXPORTER_OTLP_PROTOCOL": "http/json",
    "OTEL_EXPORTER_OTLP_ENDPOINT": "http://127.0.0.1:4318",
    "OTEL_METRIC_EXPORT_INTERVAL": "5000",
    "OTEL_LOGS_EXPORT_INTERVAL": "2000",
    "OTEL_LOG_USER_PROMPTS": "1",
    "OTEL_LOG_ASSISTANT_RESPONSES": "1",
    "OTEL_LOG_TOOL_DETAILS": "1",
    "OTEL_LOG_TOOL_CONTENT": "1",
    "OTEL_LOG_RAW_API_BODIES": "file:/logs/agent/api",
    "DISABLE_AUTOUPDATER": "1",
}

BEFORE = """
mkdir -p /logs/agent/otel /logs/agent/api /logs/agent/project
cd /app
git rev-parse HEAD > /logs/agent/project/start-commit.txt
tar czf /logs/agent/project/before.tgz -C / app
(claude --version; forum --version; python --version; git --version; uname -a) > /logs/agent/versions.txt 2>&1
nohup python /opt/recorder.py /logs/agent > /logs/agent/recorder.log 2>&1 &
for i in $(seq 50); do python -c "import socket; socket.create_connection(('127.0.0.1', 4318), 1)" 2>/dev/null && exit 0; sleep 0.1; done
echo "recorder did not start" >&2; exit 1
"""

AFTER = """
pkill -x claude; sleep 3
for p in "/opt/[w]atch.py" "/opt/[r]ecorder.py"; do
  pkill -f "$p"; for i in $(seq 100); do pgrep -f "$p" >/dev/null || break; sleep 0.1; done
done
mv /dev/shm/bench-calls /dev/shm/bench-calls-done
cd /app; P=/logs/agent/project; START=$(cat $P/start-commit.txt)
git status --porcelain --untracked-files=all > $P/status.txt
git log --format='%H %aI %s' $START..HEAD > $P/new-commits.txt
cp .git/index /tmp/index; export GIT_INDEX_FILE=/tmp/index
git add -A; git diff --cached --binary $START > $P/final.diff
tar czf $P/after.tgz -C / app
true
"""


WATCHER = "nsenter -t 1 -m sh -c 'exec python /opt/watch.py /app /logs/agent/usage > /logs/agent/usage/watch.log 2>&1'"
WATCHING = "for i in $(seq 100); do grep -q watching /logs/agent/usage/watch.log 2>/dev/null && exit 0; sleep 0.1; done; cat /logs/agent/usage/watch.log >&2; exit 1"


async def docker(*args):
    p = await asyncio.create_subprocess_exec("docker", *args, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.STDOUT)
    out = (await p.communicate())[0].decode(errors="replace").strip()
    if p.returncode:
        raise RuntimeError(f"docker {args[0]}: {out}")
    return out


async def start_watcher(container):
    """watch.py needs rights that the benchmarked container must not have, so
    a helper container has them and enters that one's processes and files."""
    return await docker("run", "-d", "--rm", "--pid", f"container:{container}", "--network", "none", "--cap-add", "SYS_ADMIN", "--cap-add", "SYS_PTRACE", "--entrypoint", "sh", IMAGE, "-c", f"exec {WATCHER}")


class RecordedClaudeCode(ClaudeCode):
    def build_cli_flags(self):
        return super().build_cli_flags() + " --include-hook-events"

    async def run(self, instruction, environment, context):
        for script in ("recorder.py", "watch.py"):
            await environment.upload_file(HERE / script, f"/opt/{script}")
        await self.exec_as_agent(environment, command=f"bash -c {shlex.quote(BEFORE)}", env={})
        found = await environment._run_docker_compose_command(["ps", "-q", "main"])
        watcher = await start_watcher(re.findall(r"\b[0-9a-f]{64}\b", found.stdout)[-1])
        try:
            await self.exec_as_agent(environment, command=f"bash -c {shlex.quote(WATCHING)}", env={})
            await asyncio.wait_for(super().run(instruction, environment, context), LIMIT_SEC)
        finally:
            await self.exec_as_agent(environment, command=f"bash -c {shlex.quote(AFTER)}", env={})
            try:  # it ends by itself once AFTER has stopped watch.py
                await docker("stop", watcher)
            except RuntimeError:
                pass
