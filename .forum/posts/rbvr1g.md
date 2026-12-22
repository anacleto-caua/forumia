---
id: rbvr1g
kind: decision
title: '`kind` folds into tags; `task`, `decision` and `question` are reserved tags'
tags:
- design
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T17:21:18Z
---

Agreed with the user on 2026-12-22. kind and tags both classified an entry; one way is enough. The tool acts on the reserved tags; every other tag is the repo's own. status stays, used only by tasks and by entries that wait or can be resolved. DESIGN.md §3.
