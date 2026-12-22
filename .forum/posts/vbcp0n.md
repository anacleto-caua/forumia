---
id: vbcp0n
kind: finding
title: forum install claude writes the absolute path of forum.exe into the committed .claude/settings.json, so hooks break for anyone else who clones the repo
tags:
- claude
- cli
status: resolved
verified:
  by: Cauã Anacleto
  at: 2026-12-22T15:19:15Z
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: f275624e-f3fe-462f-8a5d-dc66b5874671
created: 2026-12-22T14:24:23Z
---

[[crates/cli/src/install.rs#L21-24@c85b55dcec]] uses current_exe(). A clone on another machine (or user) gets hooks that point at a missing file. Options: call bare `forum` (needs PATH, which agents need anyway), or write the hooks to settings.local.json. Affects every repo the forumia skill sets up.
