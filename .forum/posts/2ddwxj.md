---
id: 2ddwxj
kind: task
title: Drop the generated TRACKER.md from forumia
status: done
verified:
  by: Cauã Anacleto
  at: 2026-12-22T14:12:40Z
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: f275624e-f3fe-462f-8a5d-dc66b5874671
created: 2026-12-22T11:41:26Z
---

Delete TRACKER.md, stop regenerating it in CLAUDE.md's workflow, point agent briefs at the forum. `forum tracker --write` stays as a CLI feature for other repos. Done: no TRACKER.md in the repo, no step that writes it.
