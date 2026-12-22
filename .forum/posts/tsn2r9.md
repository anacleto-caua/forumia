---
id: tsn2r9
title: Log imported from TRACKER.md
tags:
- note
author:
  kind: human
  name: Cauã Anacleto
  email: anacleto.for.work@gmail.com
created: 2026-12-22T11:27:08Z
---

The log from TRACKER.md before the switch to the forum:

- 2026-12-22: project set up with the project-manager workflow.
- 2026-12-22: T1 design written to DESIGN.md; build plan T2–T9 recorded, three questions open for the user.
- 2026-12-22: T10 design revised after user review: Rust core, query language, depth levels, tasks move into the forum, Tokyo Night Storm.
- 2026-12-22: T2 core crate `forum-core`: model, frontmatter read/write (strict, CRLF-safe), link grammar with code skipping and pinning, config, store with atomic writes, validation; 22 tests pass.
- 2026-12-22: T3 index (postcard snapshot, per-post anchor cache, incremental commit log), query language, search with depth and ranking, quick-open, vocab cache. 5k-post bench: cold load 20 ms, hook path 23 ms, cold text search 28 ms, keystroke search 3 ms, staleness after HEAD move 206 ms. 37 tests.
- 2026-12-22: T4 `forum` CLI: init, search (+ --all over the workspace), show, about, new, reply, status, accept, supersede, verify, approve, discard, tag, tracker, check, digest, import tracker, workspace, hook, install claude, help-query. Hooks checked against the docs. Imported forumia's own TRACKER.md as a test (13 tasks, 15 decisions, 3 open). Release binary: hook 58 ms end to end, of which 29 ms is process start. 40 tests.
- 2026-12-22: T11 checked: the CLI test runs a task from creation through doing, a `<id>:` commit listed under it, stale detection, done, and the tracker log.
- 2026-12-22: T5 verified live with headless Claude sessions in a scratch repo: the SessionStart digest and the per-file PostToolUse note reach the model; a main-agent post records claude-sonnet-5-5, a subagent's records claude-haiku-5-5 with role general-purpose. `forum.exe` installed to ~/.local/bin (on PATH). Installing into forumia itself happens with the switch in T12.
- 2026-12-22: T6 app shell (Tauri 2 + Svelte 5): workspace from the shared workspace file, search bar with Tab completion, filter chips and depth switch, results, threads with rendered bodies and link chips, side panel with code at the pinned commit, HEAD and the diff, commit view, quick-open, tracker view, live reload via a file watcher. Driven over CDP on a demo forum (scratch clone of forumia with its tracker imported): search, completion, thread, file chip and a CLI-written post appearing live all checked. svelte-check 0/0.
- 2026-12-22: T7 graph view (sigma 3 + graphology, ForceAtlas2 in a worker; kind colours, faded superseded, orange-tinted stale, supersedes arrows; kind/tag/superseded/focus filters). CSP opened to blob workers for the layout. Checked in the app: edges, hover, click-to-open.
- 2026-12-22: T8 compose view, `[[` link picker in the editor (posts, files, commits), review queue (drafts, unverified agent posts; a/v/d keys), task board with drag and drop. Checked in the app: picker insert, post creation, drag to doing writes the status, approve by key.
- 2026-12-22: T9 design pass: walked every view in the running app (search, thread, side panel, graph, board, review, compose, tracker). Fixed: big patches and files froze the side panel (now 3,000 lines, then 'show all'); forums can be removed from the workspace from the rail. The user's own review is still open.
