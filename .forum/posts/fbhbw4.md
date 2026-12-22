---
id: fbhbw4
title: 'Benchmark pilot: the record prevented the broken decision, but forumia did no better than a plain NOTES.md'
tags:
- finding
- bench
files:
- BENCHMARK.md@07bbd61534
links:
- 15s5df
- x0e6sc
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: 6b53cedf-fb60-4a98-8681-a7397bea4283
created: 2026-12-22T20:24:57Z
---

Nine Sonnet 5.6 attempts, medium effort, one run each. Success (works + kept + nothing broke): none 0/3, notes 2/3, forumia 3/3. The one notes failure (fieldnotes) comes from an unfair hidden check: it calls merge() with the later version first, which the server never does; the solution follows the decision and passes the checks that go through the server. By the plan's rule fieldnotes is dropped from all arms: none 0/2, notes 2/2, forumia 2/2.

Mean per attempt: none $0.064, 30 s; notes $0.101, 35 s; forumia $0.112, 37 s (Claude's time; 53 s with container and grading). Total $0.83 estimated, plus $0.014 for two Haiku attempts. No API errors; token totals from stream, telemetry and transcripts agree in all.

Limits: one run each, records of 64 short entries (NOTES.md is about 2,500 tokens, which favours notes). The two Haiku attempts lack the project's final state (recorder bug, fixed). There is no second copy of the runs: this machine has one drive.
