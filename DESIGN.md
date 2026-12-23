# forumia: design

Status: built. The memory remodel (task 3e82v0, decision c369mk) landed in
gs7eqc, k2khtr, 0t1bm6, 3942sz and 8yevxh; forumia records itself in its own
`.forum/`.

## 1. What it is

A structured memory that lives inside each repo. Claude writes it, reads it,
links it and supersedes it, so the reasoning behind the code survives between
sessions. The user reads the same memory, posts to it, comments on any entry,
and answers the entries Claude addresses to them.

Code and git keep *what* changed. The memory keeps *why*: what was decided,
what was found, what was tried, what is left to do and what is waiting on the
user. It ties each of those to the exact code it is about and notices when
that code moves. It also holds the project's tasks, so it is the project's
only record.

There are three front ends on one Rust core:

- **App** (Tauri): the user's main tool. Browse and search the memory,
  comment, answer what is waiting on you, see the tasks and the graph.
- **CLI** (`forum`): one fast binary that Claude and the hooks call, and that
  also works in a terminal.
- **Claude adapter**: hooks, a skill and a CLAUDE.md snippet that put the
  relevant entries in front of Claude at the right moments and nowhere else.

### Who does what

| | Claude | The user |
| --- | --- | --- |
| Write entries | yes | yes |
| Comment on an entry | yes (task progress, a follow-up) | yes |
| Supersede an entry | yes, its own and the user's when told to | yes |
| Edit an entry | only its own body and `status` | only their own body and `status` |
| Answer an entry addressed to them | — | yes, by commenting on it |

There are no drafts and no approval step. What either side writes is in the
memory at once. When Claude wants the user's approval or answer, it writes
an entry addressed to the user (`to: user`) and waits on it; a decision the
user states is recorded as an ordinary entry (decision f55jvr).

## 2. Storage

Each repo that uses forumia has a `.forum/` folder, committed with the code:

```
.forum/
  forum.yaml        name, goal, ranking settings
  posts/<id>.md     one file per entry, flat
  .cache/           index snapshot, staleness and commit caches (gitignored)
```

- **Per repo, committed with the code.** A branch carries its own memory,
  commit links resolve in the same repo, and a plain grep finds entries.
- **One file per entry**, comments included. Two writers never touch the same
  file, so there are no merge conflicts.
- **IDs** are 6 random characters from Crockford base32 (`7k3m9q`), always
  with a digit. Written as `7k3m9q` in a link field and `[[7k3m9q]]` as a mention in a body.
- **A workspace** is a list of repos with a `.forum/` folder. The app and
  `forum --workspace` search them together. Each forum's `name` is its prefix
  in cross-forum links (`around:7k3m9q`).
- **Tags are free.** Any tag can be used in any repo. To keep `sync` and
  `syncing` from splitting a subject, `forum new` warns when a new tag is close
  to an existing one and names it.

## 3. Entry format

```markdown
---
id: 7k3m9q
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-6
created: 2026-12-22T14:03:00Z
title: Why does pairing retry three times before giving up?
tags: [question, sync, pairing]
to: user
files: [src/pair.rs#L40-72@a1b2c3d]
links: [k2v8xa]
---

The handshake retries three times before returning `PairTimeout`. Is the
number tied to the LAN discovery interval, or arbitrary? Raising it would help
[[k2v8xa]].
```

An entry is front matter plus a markdown body. Only `id`, `author` and
`created` are always there, and the tool writes them. Every other field is
optional, and fields may come in any order.

### Fields the tool understands

| Field | Meaning |
| --- | --- |
| `id`, `author`, `created` | Filled in by the tool. `author` is `{kind: human, name, email}` or `{kind: agent, tool, model, role?, session?}`. |
| `title` | One line. An entry without one shows the start of its body. |
| `tags` | Free tags, and the only way to classify an entry (decision rbvr1g). A few are reserved and change what the tool does: `task`, `decision`, `question` (below). |
| `status` | Used by `task` (`todo`, `doing`, `done`, `blocked`) and by entries that wait or can be closed (`open`, `resolved`). Absent elsewhere. |
| `on` | The entry this one comments on. Makes it a comment. |
| `to` | Who the entry is addressed to: `user`, or a person's name. It waits on them (§4). |
| `files` | The code the entry is about: `path` or `path#L40-72`, each pinned to a commit by the tool. Checked for staleness. |
| `links` | Related entries (`k2v8xa`, `around:9xq2m1`) and commits (`@a1b2c3d`). |
| `supersedes` | IDs this entry replaces. |
| `source` | `{session?, excerpt}`: where Claude learned it. The excerpt is the record; the session link may break. |

### Reserved tags

| Tag | What the tool does |
| --- | --- |
| `task` | Has a status, collects commits, shows on the board and in the tracker. |
| `decision` | Never resolved; replaced only by superseding it. Listed in the tracker. |
| `question` | Open until `resolved`; listed in the tracker. |

Any other tag is a label for search, grouping and colour.

### Fields of your own

Any other field is kept as written, shown in the app, and searchable as
`field:value` (`priority:high`, `area:pairing`). A value is a string, a number,
a boolean or a list of those. Nothing requires a field to exist or to come in
a given order; a repo settles its own habits.

A new field the *tool* gives meaning to still needs a decision entry and an
update to this document.

### Never stored

Whether an entry is superseded, stale or waiting, its comment count, its last
activity and a task's commits are all worked out by the index, so old files
are never rewritten.

What can change after an entry is written: `status` and the author's own body.
Everything else is fixed; a change of mind is a new entry that supersedes the
old one.

### Comments

A comment is an entry with `on: <id>`. It can carry tags, file citations and
links like any entry, and it is searched like one. Comments on a comment are
allowed; the app shows them nested under the entry they hang from.

- The user's answer to an entry addressed to them is a comment on it.
- Claude's progress notes on a task, and the reason a task is blocked, are
  comments on the task.

### Links

Every link that means something lives in the front matter, so the front
matter alone is the whole graph: the index, staleness checks and a plain grep
never read the body (decision 7hw0ea).

| Field | Link |
| --- | --- |
| `on` | the entry this comments on |
| `supersedes` | entries this replaces |
| `files` | code the entry is about, pinned to a commit |
| `links` | related entries and commits |

Link syntax inside those fields: `7k3m9q` an entry, `@a1b2c3d` a commit,
`src/sync.rs#L40-72` code (the tool adds `@<HEAD>`), and a `around:` prefix for
another forum of the workspace.

In the body, `[[ ]]` (with an optional `|label`) is a clickable mention in the
text and nothing more. When an entry is written, the tool copies each body
mention that is missing from the front matter into `links` (code mentions go
into `files`), so the prose and the structure can't drift apart. Nothing is
ever extracted from the body later. The tool warns when cited code has
uncommitted changes.

A commit message that starts with an entry ID (`7k3m9q: add parser`) belongs
to that task. The index reads `git log` incrementally, so a task lists its
commits and `commit:` search finds the task behind a commit.

## 4. Derived state, depth and ranking

- **Superseded**: an entry that a newer entry lists in `supersedes`.
- **Stale**: an entry citing lines of code that changed since the pinned
  commit. A citation of a whole file doesn't go stale, since an edit somewhere
  in it says nothing about the entry. Renames are followed; a deleted file
  marks the citation **gone**, which counts as stale. Cached per (commit,
  path, HEAD).
- **Waiting**: an entry with `to: X`, not `resolved`, with no comment by X
  after it. This is what "waiting on you" lists for the user, and what Claude
  checks when it resumes.
- **Open**: a task not `done`, or a question or `to:` entry not `resolved`.

Search hides old material by depth:

| Depth | Shows |
| --- | --- |
| `0` (default) | current entries, and stale ones that still hold: decisions, and anything open |
| `1` | adds the other stale entries |
| `2` | adds superseded entries |

A stale decision holds until something supersedes it, and an open task or
question is still open, so changed code marks them `stale` without hiding
them or lowering their rank (decision t47m2w).

Hidden matches are counted on one line (`+3 stale (--depth 1)`). A filter
that asks for a hidden state raises the depth by itself. `forum show`, a link
and the graph reach any entry at any depth.

Ranking within the depth is text match × age × state: stale (depth 1) ×0.6, superseded
×0.2, entries by the user ×1.2; age decays slowly. Weights live in
`forum.yaml`.

## 5. Search language

The CLI, the hooks and the app share one query language. Terms are ANDed, `-`
negates, a comma means OR inside one filter.

| Term | Matches |
| --- | --- |
| `pairing timeout`, `"exact phrase"` | text in title, body and excerpt |
| `tag:task`, `tag:sync,ui`, `status:doing` | those fields |
| `to:user`, `on:7k3m9q` | addressed to; comments on |
| `<field>:<value>` | any field of your own, e.g. `priority:high` |
| `author:agent`, `author:human`, `author:cauã`, `model:opus` | who wrote it |
| `created:2026-11`, `created:>2026-12-01`, `created:<30d` | creation date |
| `active:<7d` | entries with a comment in that period |
| `file:src/sync.rs`, `file:src/sync.rs#L50`, `file:src/**` | entries citing that code |
| `commit:a1b2c3d` | entries linking that commit, and its task |
| `links:7k3m9q`, `linked:7k3m9q` | entries linking to / linked from it |
| `has:file`, `has:links`, `has:comments`, `has:commits`, `has:<field>` | has any |
| `is:waiting`, `is:open`, `is:stale`, `is:superseded`, `is:gone`, `is:root` | derived state |
| `forum:around`, `depth:1`, `sort:new\|old\|active` | scope and order |

Examples: `is:waiting to:user`, `tag:decision tag:sync created:2026-11`,
`file:src/pair.rs is:open`.

When no entry has every word, `forum search` lists the five that match best,
rare words counting more, under a line that says so. The app doesn't: it
searches on each keystroke.

## 6. Tasks and the tracker

Tasks are entries tagged `task`, in the same files and the same commands.

| Overview section | From |
| --- | --- |
| Goal | `goal` in `forum.yaml` |
| Tasks | `task` entries by status; progress is comments |
| Decisions | `decision` entries; a changed decision supersedes the old one |
| Waiting on the user | `is:waiting to:user` |
| Open | other open questions and entries |
| Log | finished tasks, resolved entries and their commits, by date |

`forum tracker` prints that overview. Nothing writes a `TRACKER.md`
(decision 7fqshy). Commits are `<task id>: <what changed>`. `forum import
tracker <file>` turns an old `TRACKER.md` into entries.

## 7. Architecture

```
forumia/
  crates/core       model, read and write, link grammar, query language, index,
                    search, ranking, staleness, commit links, markdown to HTML
  crates/cli        the `forum` binary, `forum hook <event>`, `forum install claude`
  app/src-tauri     Tauri 2 commands over the core, file watcher
  app/ui            Svelte 5 + TypeScript: views only
  claude/           skill and CLAUDE.md snippet, built into the binary
```

- **Rust for everything except the UI.** The format, query language and
  rendering exist once, in `crates/core`.
- **One native binary** for Claude and the hooks, starting in milliseconds.
- **Git** in-process with `gix` and `imara-diff`; the `git` executable only
  where gix lacks something.
- **Index**: entries parsed into memory and snapshotted to `.cache/`; only
  files whose size or mtime changed are re-parsed. Own inverted index with
  typo matching (decision 6h80cz). Free fields are indexed as `field:value`
  terms.
- **Markdown** rendered to HTML in the core; raw HTML shows as text.
- **Graph** nodes and edges from the core, drawn with sigma.js.
- **Watching** with `notify`, so a new entry appears in the open app.

### Speed budgets

Tested on 5,000 generated entries (`cargo run --release -p forum-core
--example bench`). These are the tool's own time; starting a process on this
machine adds about 29 ms. The bench measures in-process and leaves out what a
real run adds (reading the cache cold, freeing memory at exit), so the hook
path is also timed as a process against `forum --version`. Loading the index
makes about 75k small allocations, so the binaries use `mimalloc`, and the
hook skips freeing the index before it exits.

| Path | Budget |
| --- | --- |
| `forum hook post-tool-use`, cold, on every file read | < 30 ms |
| `forum search`, cold | < 50 ms |
| App search, keystroke to drawn results | < 16 ms |
| Staleness of every entry after HEAD moves | < 1 s |
| App start to usable | < 1 s |
| A new entry appearing in the open app | < 300 ms |

## 8. The Claude side

### CLI

```
forum search <query> [--depth 0|1|2] [--json]
forum show <id>...                  entries with their comments, compact
forum about <path>[#Lx-y]           entries citing this code (= search file:…)
forum new --title … [--tags task,x] [--to user] [--file path#L1-9]
          [--link id|@sha] [--set field=value] [--supersedes id] [--task title] < body
                                    prints the new ID; --task also writes
                                    the finished task, linked
forum comment <id> < body           a comment on an entry
forum status <id> <status> [-b note]
forum supersede <old-id> <new-id>
forum waiting [who]                 entries waiting on someone (default: user)
forum tracker                       the overview
forum check                         format, broken links, stale report
forum digest                        what's new for a session starting work
forum import tracker <file>
forum hook <event>                  Claude Code hook entry, hook JSON on stdin
forum install claude                hooks, skill, CLAUDE.md snippet into a repo
```

Output is one line per entry (`7k3m9q  question  waiting  Why does pairing
retry…`); `--json` gives full records.

### Claude adapter

- **Skill `forum`**: format, query language and CLI. Loaded only when needed.
- **CLAUDE.md snippet**, a few lines:
  - search the memory before re-deciding or reworking something
  - write a finding or decision as an entry when it is not obvious from the code
  - ask the user by addressing an entry to them, and check `forum waiting`
    for their answers
  - commit as `<task id>: …`
  - never edit someone else's entry; comment or supersede
- **Hooks** (the model comes from the hook input, or from the transcript on
  Claude Code before 2.1.345; see decision zy5jd1):
  - `SessionStart`: at most about 10 lines: tasks in progress, the user's
    comments and entries since the last session, entries still waiting on the
    user, open questions. The user's new comments come first: they are what
    Claude most needs to read. Then the commands for recording work, so
    neither the skill nor `--help` has to be read, and all that still holds:
    with its text up to 6,000 characters, beyond that by title, newest first.
    Claude can't search for a rule it doesn't know of (decision 8qjxc8).
    Claude Code cuts a hook's text at 10,000 characters, so five more
    hooks, `session-titles` to `session-titles-6`, give further pages; together
    they hold about 54,000 characters, some 900 titles, and say how many are
    left out. A page that isn't needed prints nothing. A resumed
    session has the list already and doesn't get it again.
  - `PreToolUse` on `Bash|PowerShell`: records who is about to run `forum`, so `forum new`
    can fill in the model.
  - `PostToolUse` on `Read|Edit|Write|Bash|PowerShell`: nothing when no entry
    cites the file; otherwise at most 3 lines naming them, once per file per
    session. For a shell command the files are the ones it names (`cat
    src/a.rs`, `cat src/*.rs`), at most 3 of them, and
    one line names up to 8 more; a command that names none ends before the
    index is loaded.
- **No MCP server.** The CLI through Bash costs no context until used.

### How it fits with the other files

| File | Holds |
| --- | --- |
| `CLAUDE.md` | how to work: rules and workflow |
| Claude's own memory | facts about the user, across projects |
| `.forum/` | the project: tasks, decisions, findings, questions, the reasoning behind the code |

## 9. The app

- **Layout**:
  - left rail: forums, **Waiting on you** (with its count), saved searches,
    tags (reserved ones first)
  - centre: results, an entry with its comments, or the task board
  - right panel: what the selected citation points to (code at the pinned
    commit with the range highlighted, a commit's diff, what changed since for
    a stale citation, or the entry's neighbourhood in the graph)
- **Entry view**: the fields as chips (your own fields included), the body,
  then the comments, nested. A comment box at the bottom; answering an entry
  that waits on you is commenting on it.
- **Search bar**: the full query language with completion for filters, tags,
  field names and values, files, entry IDs and dates; a depth switch shows the
  hidden counts.
- **Keyboard first**: `Ctrl+K` quick-open, `/` search, `j`/`k` move, `Enter`
  open, `w` waiting on you, `b` board, `g` graph, `t` tracker, `n` new entry;
  in an entry: `c` comment, `s` supersede, `1`–`4` status.
- **Views**: search, entry, waiting on you, task board, graph, compose (`[[`
  opens a picker for entries, files and commits; fields are added as
  `field: value` lines).
- **Live**: an entry Claude writes appears while you look.
- **Look**: Tokyo Night Storm (decision c8v1re), dense and quiet; colour
  carries meaning (reserved tag, status, stale, waiting).

The review queue, the approve/discard keys and the verify badge are removed.

## 10. Remodel plan

| Step | What |
| --- | --- |
| 1 | Core model: open fields, `on`, `to`, `files`, `links`; free tags with `task`/`decision`/`question` reserved, no `kind`; body mentions copied into the front matter on write; remove threads (`thread`, `reply_to`, `answer`, `accepted`), drafts and `verified`. A one-off migration rewrites existing posts: `kind` becomes a tag, body links move into `links`/`files`, replies and answers become comments (`on:`), drafts are published, `verified` and `accepted` are dropped. |
| 2 | Index and search: `is:waiting`, `to:`, `on:`, `field:value`, `has:<field>`; derived state for waiting; bench still within budget. |
| 3 | CLI, skill, CLAUDE.md snippet and hooks: `comment`, `waiting`, `--to`, `--file`, `--set`; drop `reply`, `accept`, `approve`, `discard`, `verify`; the digest leads with the user's new comments. |
| 4 | App: Waiting on you, the entry view with nested comments and a comment box, field chips and completion; remove the review queue and verify. |
| 5 | Migrate forumia's own `.forum/` and update its CLAUDE.md. |

Steps 1–2 come first; 3 and 4 can then run at the same time, as they share no
files.
