---
id: zg6nx9
kind: task
title: Review in the left rail needs a count of items waiting
tags:
- app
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

Show a notification counter on the Review entry in [[app/src/components/Rail.svelte#L15@4f7157ac2c]], updated live. Done: count matches the review queue and updates without a restart.
