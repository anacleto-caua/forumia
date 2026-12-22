---
id: 7fqshy
title: 'No tool writes TRACKER.md: `forum tracker` only prints'
tags:
- decision
- cli
links:
- vbs5y5
- pnh6dp
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: c454c678-abac-4c6e-8173-c4514038fc17
created: 2026-12-22T16:34:58Z
---

Dropped `forum tracker --write` ([[vbs5y5]]). A generated TRACKER.md beside .forum/ is a second copy that goes stale between runs and invites hand edits; the forum is the record and `forum tracker` prints the overview on demand. `forum import tracker` stays, to move old trackers in. Extends [[pnh6dp]] from forumia to every forum.
