---
id: g9vwm5
on: afen1k
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: c2855806-ebbe-4c81-a7ed-cd0e18634050
created: 2026-12-22T19:24:07Z
---

Fixed in 9hdgvk: PostToolUse also matches Bash and PowerShell and looks up the files the command names. Seen live on a cat of BENCHMARK.md. Not covered: files named only by a glob or a variable, or inside a heredoc.
