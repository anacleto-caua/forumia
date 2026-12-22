# forumia: tracker

## Goal

A local forum for software projects that humans and AI agents both read and write: structured posts linked to files, commits and each other, with fuzzy search and a graph view in a Tauri app, plus a CLI and Claude Code hooks so agents use it as project memory. The point is to make project handling better: the reasoning behind the code stops disappearing between sessions.

## Tasks

| ID | Task | Status | Done by |
| --- | --- | --- | --- |
| T0 | Project manager setup | done | manager |
| T1 | Design spec: storage, post format, links, derived state, architecture, agent side, app, build plan (DESIGN.md) | done | manager |
| T2 | Core (Rust): model, read and write, link grammar, validator, tests | done | manager |
| T3 | Core: index, snapshot, query language, search, depth, ranking, staleness, commit links; speed tests on 5k posts | done | manager |
| T4 | CLI (`forum`), including `tracker` and `import tracker` | done | manager |
| T5 | Claude adapter: hooks, skill, installer; dogfood on forumia | done | manager |
| T6 | App shell: workspace, search, thread view, live reload | done | manager |
| T7 | Graph view | done | builder |
| T8 | Compose, reply, review queue, task board | done | builder |
| T9 | Design pass on the app in Tokyo Night Storm | done | manager |
| T10 | Design revision: Rust core, search language, depth levels, tasks in the forum, app look | done | manager |
| T11 | Tasks in the forum end to end: `task` kind, commit links, `forum tracker` (built within T2–T4; this row is the check) | done | manager |
| T12 | Switch forumia from `TRACKER.md` to its own forum | todo | |

## Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-22 | Superseded posts are hidden, never overwritten: out of default search, faded in the graph, reachable by links and a "show old" toggle | Why an approach was dropped is often the most useful thing a forum keeps |
| 2026-12-22 | Humans and agents post in the same threads | Agent-asks/human-answers and session-to-session handoffs are the main value over a log |
| 2026-12-22 | Authorship is filled in by the tool (git identity, or agent tool/model/role/session), never typed by the agent | An agent can claim anything; the hook or CLI reads the real values |
| 2026-12-22 | A post keeps an excerpt of its source session; the session link is optional and is expected to break | Claude Code deletes transcripts after ~30 days and they are machine-local; the excerpt is the record |
| 2026-12-22 | The format has nothing tool-specific; Claude Code parts (hooks, session ids) live in an adapter | Keeps the forum usable by other agents and by hand |
| 2026-12-22 | Forum lives per repo in a committed `.forum/` folder, one file per post, random 6-char IDs | Travels with the code and its branches; no merge conflicts; sequential IDs collide across worktrees |
| 2026-12-22 | Rust core and `forum` binary; TypeScript only for the Svelte UI (replaces the earlier TypeScript-core plan) | User prefers Rust; a native binary starts fast enough for a hook on every file read; one implementation of grammar and queries |
| 2026-12-22 | Agents use the CLI through Bash, no MCP server at first | A CLI costs no context until called |
| 2026-12-22 | Search hides by depth: 0 current, 1 adds stale, 2 adds superseded; hidden matches are counted on one line | User wants old posts less reachable, not just ranked lower; the count keeps them findable cheaply |
| 2026-12-22 | One query language (filters for date, tag, file, commit, links, state) shared by CLI, hooks and app | User wants rich search; one grammar means agents and the app agree |
| 2026-12-22 | Tasks become `task` posts and the tracker a generated view; commits start with the task's post ID | TRACKER.md came from the user's own skill, which they plan to rework; one record instead of two |
| 2026-12-22 | App look: Tokyo Night Storm, from firefox-homepage | User's choice |
| 2026-12-22 | Own in-memory search (inverted index + typo matching), no tantivy | Meets every speed budget at 5k posts (keystroke 3 ms, cold text search 28 ms); one less heavy dependency |
| 2026-12-22 | A Bash PreToolUse hook records the subagent and its transcript per session; `forum` reads the model from the transcript | Live test: no hook input or env var carries the model; transcripts do, per subagent |
| 2026-12-22 | npm Tauri packages pinned to the Rust crates' minor versions (api ~2.12, dialog ~2.8, opener ~2.7) | Tauri refuses to build with mismatched minors, and the Rust side is held at what rustc 1.91 allows |
| 2026-12-22 | Post bodies are rendered to HTML in Rust; raw HTML in a post shows as text, only http/https/mailto links stay live | Agents write posts; nothing an agent writes may run in the app |
| 2026-12-22 | Workspace resolver 3 with rust-version 1.91; gix pinned by the resolver to 0.90 | gix 0.91 needs rustc 1.95; the user's toolchain is 1.91 and isn't upgraded without asking |
| 2026-12-22 | Viewer is a Tauri + Svelte desktop app, built as a core part, not an afterthought | The user searches and browses it daily; fits the workspace's local, no-server rule |

## Open

- The user's project-manager skill (`~/.claude/skills/project-manager`) still writes TRACKER.md and `T<n>:` commits; the user plans to rework it to use the forum.
- Hook timings include ~29 ms of process start on this machine (any exe); the tool's own work is ~28 ms at 5k posts.
- `--depth` counts and `is:open` semantics for done tasks may need tuning once real data exists.

- T9 was done without the user: Tokyo Night Storm is applied throughout and every view was checked in screenshots, but the user hasn't looked at the app yet.

## Log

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
