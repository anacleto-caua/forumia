---
id: ns5wp5
title: Attach a complete forumia usage log to every attempt
tags:
- task
- bench
status: done
links:
- 511n2s
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: 6b53cedf-fb60-4a98-8681-a7397bea4283
created: 2026-12-22T20:30:00Z
---

Every forum CLI call (by Claude and by hooks), every read and write of .forum/, with timestamps, in one file per attempt. Missing or unmatched events count as a recording problem and stop the batch. Checked without spending benchmark usage.
