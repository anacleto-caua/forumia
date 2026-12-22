---
id: 3nznd7
title: Hooks call bare `forum` instead of this machine's absolute path
tags:
- task
- claude
- cli
status: done
links:
- vbcp0n
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: f275624e-f3fe-462f-8a5d-dc66b5874671
created: 2026-12-22T15:36:28Z
---

Fix [[vbcp0n]]: forum install claude writes `forum hook <event>` so the committed settings work for any clone where forum is on PATH. Re-run it here. Done: no absolute paths in .claude/settings.json, hooks still fire.
