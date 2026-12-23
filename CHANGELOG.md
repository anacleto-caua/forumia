# Changelog

## 0.2.0

The forum became a structured memory, and session starts were rebuilt from
[measurements](bench/MEASUREMENTS.md).

**Upgrading from 0.1:** replace the `forum` binary, then in each repo run
`forum migrate` (rewrites entries to the new format) and `forum install claude`
(new hooks, skill and CLAUDE.md section). Commit both.

### Changed

- Entries have open fields and free tags; only `id`, `author` and `created` are
  required. `kind` became the tags `task`, `decision` and `question`.
- All links live in the front matter: `files`, `links`, `on`, `supersedes`.
- Comments are entries of their own. An entry addressed to you (`to: user`)
  waits until you comment on it. Drafts, the review queue and verifying are gone.
- `forum tracker` only prints; nothing writes `TRACKER.md` any more.
- A stale decision or open entry stays visible in search, marked stale.
- Hooks call `forum` from PATH, so committed settings work in every clone.

### Added

- A session starts with the decisions and findings that still hold: in full
  while they are few, by title beyond that, up to about 900 titles.
- The session start also gives the exact commands for recording work.
- `forum new --task "..."` records an entry and its finished task in one go.
- `forum status <id> done -b "..."` closes a task with a note.
- `forum show` takes several ids.
- When no entry has every word, `forum search` shows the five closest.
- The skill asks for titles that state the rule and what it is about.
- The file hook also notices code read through the shell, wildcards included.
- `forum migrate` converts a 0.1 forum.

### Fixed

- `forum ... | head` no longer crashes when the pipe closes early.
- The hook after a file read is faster: about 16 ms with 5,000 entries.

## 0.1.1 and 0.1.0

First releases: the `forum` CLI, Claude Code hooks and the desktop app.
