---
id: v08mka
title: The benchmark runs on the user's Claude subscription, not a paid API key; spend in small steps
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

The user: 'I'm broke, so be careful.' Headless runs use a subscription token (claude setup-token / CLAUDE_CODE_OAUTH_TOKEN). Haiku to debug, Sonnet for real runs, the pilot stops after each step.
