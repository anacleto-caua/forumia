---
id: vbs5y5
kind: task
title: Drop `forum tracker --write`; no tool writes TRACKER.md any more
tags:
- cli
status: done
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T16:34:40Z
---

Remove the --write option and the TRACKER.md writer from the CLI, update DESIGN.md and the forum skill, record the decision. `forum tracker` still prints the overview; `forum import tracker` stays for migrating old trackers. Done: builds, tests pass, no doc mentions --write.
