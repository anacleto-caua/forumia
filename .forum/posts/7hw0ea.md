---
id: 7hw0ea
kind: decision
title: Every meaningful link lives in front matter; body mentions are text only
tags:
- design
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T17:21:25Z
---

Agreed with the user on 2026-12-22. Links were split between front matter (on, supersedes, files) and the body (double-bracket links to entries and commits), so raw readers had to parse the body to get the graph. Now on, supersedes, files and links hold every link; on write the tool copies body mentions missing from them into links/files, and nothing is extracted from the body afterwards. DESIGN.md §3 Links.
