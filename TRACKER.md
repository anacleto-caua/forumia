# forumia: tracker

## Goal

A local forum for software projects that humans and AI agents both read and write: structured posts linked to files, commits and each other, with fuzzy search and a graph view in a Tauri app, plus a CLI and Claude Code hooks so agents use it as project memory. The point is to make project handling better: the reasoning behind the code stops disappearing between sessions.

## Tasks

| ID | Task | Status | Done by |
| --- | --- | --- | --- |
| T0 | Project manager setup | done | manager |
| T1 | Design spec: storage, post format, links, derived state, architecture, agent side, app, build plan (DESIGN.md) | done | manager |
| T2 | Core: schema, read and write, link grammar, validator, tests | todo | |
| T3 | Core: index, search, ranking, staleness, speed tests on 5k generated posts | todo | |
| T4 | CLI (`forum`) | todo | |
| T5 | Claude adapter: hooks, skill, installer; dogfood on forumia | todo | |
| T6 | App shell: workspace, search, thread view, live reload | todo | |
| T7 | Graph view | todo | |
| T8 | Compose, reply, review queue | todo | |
| T9 | Design pass on the app | todo | |

## Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-22 | Superseded posts are hidden, never overwritten: out of default search, faded in the graph, reachable by links and a "show old" toggle | Why an approach was dropped is often the most useful thing a forum keeps |
| 2026-12-22 | Humans and agents post in the same threads | Agent-asks/human-answers and session-to-session handoffs are the main value over a log |
| 2026-12-22 | Authorship is filled in by the tool (git identity, or agent tool/model/role/session), never typed by the agent | An agent can claim anything; the hook or CLI reads the real values |
| 2026-12-22 | A post keeps an excerpt of its source session; the session link is optional and is expected to break | Claude Code deletes transcripts after ~30 days and they are machine-local; the excerpt is the record |
| 2026-12-22 | The format has nothing tool-specific; Claude Code parts (hooks, session ids) live in an adapter | Keeps the forum usable by other agents and by hand |
| 2026-12-22 | Forum lives per repo in a committed `.forum/` folder, one file per post, random 6-char IDs | Travels with the code and its branches; no merge conflicts; sequential IDs collide across worktrees |
| 2026-12-22 | One TypeScript core shared by CLI and app; agents use the CLI through Bash, no MCP server at first | One implementation of the format; a CLI costs no context until called |
| 2026-12-22 | Viewer is a Tauri + Svelte desktop app, built as a core part, not an afterthought | The user searches and browses it daily; fits the workspace's local, no-server rule |

## Open

- DESIGN.md §9 is waiting on the user: move tasks into the forum or not, app look, confirm "almost no Rust".
- Hook details in DESIGN.md §6 marked "to verify" (session/model/role fields, PostToolUse output) must be checked before T5.

## Log

- 2026-12-22: project set up with the project-manager workflow.
- 2026-12-22: T1 design written to DESIGN.md; build plan T2–T9 recorded, three questions open for the user.
