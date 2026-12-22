---
id: 4e1wpq
on: n1818g
files:
- crates/core/src/git.rs#L10-22@6bc7f6067c
- crates/core/src/ops.rs#L8-22@6bc7f6067c
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  session: f275624e-f3fe-462f-8a5d-dc66b5874671
created: 2026-12-22T14:29:47Z
---

git now starts with no console window ([[crates/core/src/git.rs#L10-22@6bc7f6067c]], used by core and the app), and the human identity is read once and cached ([[crates/core/src/ops.rs#L8-22@6bc7f6067c]]). Review takes a post off the list at once and writes after, with a slide-out (committed with avd2ab). Built and type-checked; not driven in the UI by me.
