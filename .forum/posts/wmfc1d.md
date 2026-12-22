---
id: wmfc1d
on: 2r3y3a
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T18:02:10Z
---

Fixes: newer-sibling keys borrow instead of allocating; id map uses FxHash (rustc-hash, already in the tree via gix); derive stops cloning ids; the file: filter stops allocating per link; mimalloc in forum, the app and the bench; the hook forgets the index instead of freeing it at exit. Bench hook path, 8 runs: 14.7-21.7 ms. Real forum hook post-tool-use on 5k entries, 16 runs: 51-56 ms against 28-30 ms for forum --version, so 23-27 ms of its own work (was ~28 before the remodel, per revm6g).
