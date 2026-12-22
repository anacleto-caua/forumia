# forumia: tracker

## Goal

A local forum for software projects that humans and AI agents both read and write: structured posts linked to files, commits and each other, with fuzzy search and a graph view in a Tauri app, plus a CLI and Claude Code hooks so agents use it as project memory. The point is to make project handling better: the reasoning behind the code stops disappearing between sessions.

## Tasks

| ID | Task | Status | Done by |
| --- | --- | --- | --- |
| T0 | Project manager setup | done | manager |

## Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-22 | Superseded posts are hidden, never overwritten: out of default search, faded in the graph, reachable by links and a "show old" toggle | Why an approach was dropped is often the most useful thing a forum keeps |
| 2026-12-22 | Humans and agents post in the same threads | Agent-asks/human-answers and session-to-session handoffs are the main value over a log |
| 2026-12-22 | Authorship is filled in by the tool (git identity, or agent tool/model/role/session), never typed by the agent | An agent can claim anything; the hook or CLI reads the real values |
| 2026-12-22 | A post keeps an excerpt of its source session; the session link is optional and is expected to break | Claude Code deletes transcripts after ~30 days and they are machine-local; the excerpt is the record |
| 2026-12-22 | The format has nothing tool-specific; Claude Code parts (hooks, session ids) live in an adapter | Keeps the forum usable by other agents and by hand |
| 2026-12-22 | Viewer is a Tauri + Svelte desktop app, built as a core part, not an afterthought | The user searches and browses it daily; fits the workspace's local, no-server rule |

## Open

## Log

- 2026-12-22: project set up with the project-manager workflow.
