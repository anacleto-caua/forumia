---
id: m1ghc9
title: Benchmark uses Harbor and the SWE tooling as they come, kept off to the side in bench/
tags:
- decision
- bench
files:
- BENCHMARK.md@a676fe8b2b
links:
- 394vcw
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: 97978d1b-057d-4d08-993e-f1556abfcd2d
created: 2026-12-22T18:21:28Z
---

The user: use their tooling, but sideways, in a test folder. bench/ holds Python/shell glue; it is not part of the cargo workspace or the product, so the Rust-only rule does not apply there.
