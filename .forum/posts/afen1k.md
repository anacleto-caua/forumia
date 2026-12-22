---
id: afen1k
title: File hook stays silent when Claude reads files through the shell
tags:
- finding
- claude
status: resolved
files:
- crates/cli/src/install.rs@7fd6575f5e
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: c2855806-ebbe-4c81-a7ed-cd0e18634050
created: 2026-12-22T19:17:11Z
---

PostToolUse matches Read|Edit|Write only. In session c2855806 hook.rs, install.rs, DESIGN.md and BENCHMARK.md were read with cat and sed, and no linked entries were shown. Claude Code on Linux has no Grep or Glob tool by default, so shell reads will be common in the benchmark containers.
