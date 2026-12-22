---
id: n8ntjk
title: 'Chain rerun: 60% fewer forum commands, same cost; the start list and --help replaced what searches used to load'
tags:
- finding
- bench
- hooks
files:
- crates/cli/src/hook.rs@783dc43663
links:
- 3k67kk
- a8fpk0
- 9c4k5h
- 2bn611
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
  session: 6b53cedf-fb60-4a98-8681-a7397bea4283
created: 2026-12-22T21:33:33Z
---

One chain, Sonnet 5.6, 10 sessions, all recorded completely (batch chain2). One run each, so a few cents either way is noise.

Cost $1.024 against $1.011 before (notes $0.829). forum commands 40 against 102, turns 53 against 67, working time 237 s against 234 s. Earlier rules respected 10/10. Work checks 9/10: in session 8 it asked the user before naming the pet in reminders, as the notes arm did in chain1; that unmade change also fails the 'nothing broken' check in sessions 9 and 10.

Why no saving: cost is mostly text newly put in context (cache writes, $0.59) and output ($0.32), not the number of commands. Characters over ten sessions, before -> after: session-start text 2,000 -> 26,800; search and show output 18,300 -> 2,500; skill 17,500 -> 4,100 (loaded by the Skill tool in 5 sessions -> 1); --help output 4,200 -> 18,500 (11 help calls against 2). The start list saved about what it cost, and Claude, no longer loading the skill, read --help instead.

So 9c4k5h's reason, that the list costs less than one search, is not borne out: about even. Next candidate, not built: give the exact commands for recording work in the start text, so --help isn't needed. That is about 18,500 characters in ten sessions, which alone would not close the gap to notes.
