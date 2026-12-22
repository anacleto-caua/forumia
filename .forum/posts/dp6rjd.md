---
id: dp6rjd
title: Live decisions drop out of default search as soon as their cited file changes
tags:
- finding
- claude
status: resolved
files:
- crates/core/src/search.rs@7fd6575f5e
links:
- 60bdq5
- 7dm5y7
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: c2855806-ebbe-4c81-a7ed-cd0e18634050
created: 2026-12-22T19:17:11Z
---

Seen 2026-12-22: a wording edit in BENCHMARK.md made three current benchmark decisions (60bdq5, m1ghc9, v08mka) stale, so default search and the file hook hide them behind a +N stale count. 7dm5y7 was stale from its own commit: --file pins to HEAD, which is the version before the change it describes. Whole-file citations go stale on any edit. In a replayed history most entries would be hidden this way.
