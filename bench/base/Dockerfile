# Tools every attempt shares. Claude Code is pinned; the forum binary is added
# by base/forum.Dockerfile so a forum change doesn't reinstall the rest.
FROM python:3.12-slim-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends git curl ca-certificates procps ripgrep && rm -rf /var/lib/apt/lists/*
RUN pip install --no-cache-dir pytest==8.4.2
RUN curl -fsSL https://downloads.claude.ai/claude-code-releases/bootstrap.sh | bash -s -- 2.1.356
ENV PATH=/root/.local/bin:$PATH DISABLE_AUTOUPDATER=1 PYTHONDONTWRITEBYTECODE=1
RUN claude --version
