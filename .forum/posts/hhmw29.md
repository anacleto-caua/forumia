---
id: hhmw29
kind: decision
title: Entries have open fields and free tags; only id, author and created are required
tags:
- design
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T17:04:03Z
---

Stated by the user on 2026-12-22: no fixed schema; dedicated fields (file citations, tags, links) but no entry needs a set number or order of them, and each repo has its own tags. The tool gives meaning to a few fields (kind, status, on, to, files, supersedes); any other field is kept and searchable as field:value. Supersedes the fixed tag list in yc2hvm's storage section. DESIGN.md §3.
