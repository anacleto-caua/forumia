---
id: 9hdgvk
title: Stale entries stay visible, and the file hook sees shell reads
tags:
- task
- core
- claude
status: done
files:
- crates/core/src/search.rs@38c4b81bab
- crates/cli/src/hook.rs@38c4b81bab
links:
- dp6rjd
- afen1k
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: c2855806-ebbe-4c81-a7ed-cd0e18634050
created: 2026-12-22T19:19:33Z
---

Fix both findings. Done: a live decision isn't hidden because its cited file changed; cat/sed/Get-Content of a file shows its entries once per session; DESIGN.md, skill, README and app agree; tests and the hook budget pass.
