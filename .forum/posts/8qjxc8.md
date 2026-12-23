---
id: 8qjxc8
title: Session start lists the titles of all that still holds, over two hooks; a search nothing matches shows the closest entries
tags:
- decision
- hooks
- cli
files:
- crates/cli/src/hook.rs@31dacec1f5
links:
- jrqr5v
- 9wf0g3
supersedes:
- 9c4k5h
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: 6b53cedf-fb60-4a98-8681-a7397bea4283
created: 2026-12-23T14:01:31Z
---

Approved by the user after benchmark D, where the facts Claude missed were in entries no search listed: it can't guess their words.

Kept from 9c4k5h: the full text while all of it fits in 6,000 characters, and the short commands for recording work.

New: beyond that, titles however many there are, newest first, up to about 16,000 characters (some 330 titles). Claude Code cuts each hook's output at 10,000 characters and shows only the first 2,000 of a longer one, so a second SessionStart hook, 'forum hook session-titles', gives the second page. What still doesn't fit is counted, with a pointer to forum search. This is an exception to 'nothing loads unless it is relevant': the list is how Claude finds out what is relevant. A resumed session has the list already, so it isn't repeated.

Search: when no entry has every word, the CLI lists up to 5 that match best, rare words counting more, and says so. The app's search stays strict, since it runs on each keystroke.
