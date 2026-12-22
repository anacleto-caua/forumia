---
id: 10jqmh
title: The binaries use mimalloc as the global allocator
tags:
- decision
- core
links:
- 2r3y3a
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T18:02:10Z
---

Loading a 5k-entry index makes ~75k small allocations; on the Windows heap that put the hook path at 25-32 ms. mimalloc (already common, small, builds with cc) brings the bench hook path to 15-22 ms. Set in the forum binary, the app and the bench, so the bench times match what ships.
