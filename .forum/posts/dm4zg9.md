---
id: dm4zg9
title: The file hook says nothing when Claude reads code with a glob (cat src/*.py)
tags:
- finding
- bench
- hooks
status: resolved
files:
- crates/cli/src/install.rs@07bbd61534
links:
- 15s5df
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: 6b53cedf-fb60-4a98-8681-a7397bea4283
created: 2026-12-22T20:24:57Z
---

In all three forumia Sonnet attempts of the pilot, Claude read the code with 'cat pkg/*.py tests/*.py', and PostToolUse printed nothing. It found the decisions through 'forum search' and 'forum about' instead, so the pilot says nothing about what the file hook is worth. In the Haiku attempt 'cat -n pairlink/pairing.py' did trigger it. Expanding globs in the command would fix it.
