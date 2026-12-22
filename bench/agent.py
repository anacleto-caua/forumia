"""Harbor's Claude Code agent plus the recorder: telemetry, raw API bodies,
machine load, and the project before and after. Same in every arm."""

import asyncio
import shlex
from pathlib import Path

from harbor.agents.installed.claude_code import ClaudeCode

HERE = Path(__file__).resolve().parent
LIMIT_SEC = 900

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
pkill -x claude; sleep 3; pkill -f "/opt/[r]ecorder.py"
cd /app; P=/logs/agent/project; START=$(cat $P/start-commit.txt)
git status --porcelain --untracked-files=all > $P/status.txt
git log --format='%H %aI %s' $START..HEAD > $P/new-commits.txt
cp .git/index /tmp/index; export GIT_INDEX_FILE=/tmp/index
git add -A; git diff --cached --binary $START > $P/final.diff
tar czf $P/after.tgz -C / app
true
"""


class RecordedClaudeCode(ClaudeCode):
    def build_cli_flags(self):
        return super().build_cli_flags() + " --include-hook-events"

    async def run(self, instruction, environment, context):
        await environment.upload_file(HERE / "recorder.py", "/opt/recorder.py")
        await self.exec_as_agent(environment, command=f"bash -c {shlex.quote(BEFORE)}", env={})
        try:
            await asyncio.wait_for(super().run(instruction, environment, context), LIMIT_SEC)
        finally:
            await self.exec_as_agent(environment, command=f"bash -c {shlex.quote(AFTER)}", env={})
