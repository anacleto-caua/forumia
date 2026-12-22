---
id: qc9jxc
kind: task
title: GitHub releases for the forum CLI (Windows, Linux, macOS) so the forumia skill can download it
tags:
- cli
status: done
verified:
  by: Cauã Anacleto
  at: 2026-12-22T15:19:04Z
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: f275624e-f3fe-462f-8a5d-dc66b5874671
created: 2026-12-22T14:14:46Z
---

A workflow builds `forum` for each OS on a version tag and attaches the binaries to a GitHub release with stable asset names. Done: workflow in .github/workflows, asset names documented in README; first real release needs the GitHub repo, which the user creates.
