# forumia: design

Status: built (T0–T12). forumia records itself in its own `.forum/`. Hook
behaviour was checked live on Claude Code 2.1.300.

## 1. What it is

A forum that lives inside each repo, read and written by the user and by AI
agents. Posts are small markdown files linked to code at a commit, to commits,
and to each other. It also holds the project's tasks, so it replaces
`TRACKER.md` as the record of a project.

There are three front ends on one Rust core:

- **App** (Tauri): rich search, threads, a task board, a graph, writing and
  review. This is the user's main way in.
- **CLI** (`forum`): one fast binary that agents and hooks call, and that also
  works in a terminal.
- **Claude adapter**: hooks, a skill and a CLAUDE.md snippet that put the
  forum in front of Claude at the right moments and nowhere else.

The aim is better project handling. Code and git keep *what* changed; agent
sessions lose *why*, what was tried, what was decided and what is left to do.
The forum keeps those, ties them to the exact code they are about, and
notices when that code moves.

## 2. Storage

Each repo that uses forumia has a `.forum/` folder, committed with the code:

```
.forum/
  forum.yaml        name, goal, tag list, ranking settings
  posts/<id>.md     one file per post, flat
  .cache/           index snapshot, staleness and commit caches (gitignored)
```

- **Per repo, committed with the code.** A branch carries its own discussion,
  commit links resolve in the same repo, and agents find posts with a plain
  grep from the working directory.
- **One file per post**, replies included. Two agents writing at once never
  touch the same file, so there are no merge conflicts.
- **IDs** are 6 random characters from Crockford base32 (`7k3m9q`), not
  sequential numbers: agents in separate worktrees or branches would collide
  on `T12`. An ID always contains a digit, so `[[answer]]` is never read as
  a post. Written as `#7k3m9q` in prose and `[[7k3m9q]]` as a link.
- **A workspace** is a list of repos with a `.forum/` folder. The app and
  `forum --workspace` search them together. Each forum's `name` is its prefix
  in cross-forum links (`[[around:7k3m9q]]`).
- **Tags are a fixed list** in `forum.yaml`. The CLI refuses unknown tags
  unless told to add one, so `sync` and `syncing` don't split a subject in
  two.

## 3. Post format

```markdown
---
id: 7k3m9q
kind: question
title: Why does pairing retry three times before giving up?
tags: [sync, pairing]
status: open
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  role: builder
created: 2026-12-22T14:03:00Z
source:
  session: 2f9c1e0a-…
  excerpt: |
    The retry count is hard-coded in pair.rs; nothing says why.
---

The handshake in [[around:src/pair.rs#L40-72@a1b2c3d]] retries three times
before returning `PairTimeout`. Is the number tied to the LAN discovery
interval, or arbitrary? Raising it would help [[k2v8xa]].
```

### Kinds

A **thread root** is one of:

| Kind | For | `status` values |
| --- | --- | --- |
| `task` | work to do | `todo`, `doing`, `done`, `blocked` |
| `question` | something to be answered | `open`, `resolved` |
| `decision` | a choice and why | none; replaced by superseding it |
| `finding` | how something works, a bug's cause, a measurement | `open`, `resolved` |
| `note` | anything else worth keeping | none |

A **reply** is `answer` (only in a question thread) or `reply` (anywhere). A
task's progress notes and its blocked reason are replies.

### Fields

| Field | On | Meaning |
| --- | --- | --- |
| `id` | all | Matches the file name. |
| `kind` | all | See above. |
| `title` | roots | Replies have none. |
| `tags` | roots | From the forum's tag list. |
| `status` | roots of kinds that have one | See above. |
| `thread` | replies | ID of the thread's root. |
| `reply_to` | replies, optional | The post being answered, for nesting. Defaults to the root. |
| `accepted` | question roots, optional | ID of the accepted answer. |
| `supersedes` | optional | IDs this post replaces. |
| `draft` | optional | `true` keeps the post out of search, the board and the graph until approved. |
| `verified` | agent posts, optional | `{by, at}`: a human confirmed it. |
| `author` | all | `{kind: human, name, email}` or `{kind: agent, tool, model, role?, session?}`. Filled in by the tool. |
| `created` | all | UTC timestamp. Filled in by the tool. |
| `source` | optional | `{session?, excerpt}`. The excerpt is the record; the session link may break. |

Fields not in this table are rejected. Several things are never stored, so
that there is one source of truth and old files are never rewritten:

- whether a post is superseded or stale
- reply counts
- last activity
- a task's commits

The index works all of these out.

What can change after a post is written: `status`, `accepted`, `draft` and
`verified`, plus body edits by the author. Everything else is fixed.

### Links

Links go in the body, inside `[[ ]]`, with an optional `|label`:

| Link | Points to |
| --- | --- |
| `[[7k3m9q]]` | a post |
| `[[@a1b2c3d]]` | a commit |
| `[[src/sync.rs@a1b2c3d]]` | a file as it was at a commit |
| `[[src/sync.rs#L40-72@a1b2c3d]]` | a line range at a commit |
| `[[around:7k3m9q]]`, `[[around:src/x.rs#L3@a1b2c3d]]` | the same, in another forum of the workspace |

The commit is pinned by the tool. An agent writes `[[src/sync.rs#L40-72]]`,
and `forum new` adds the current `HEAD`. It warns if the file has uncommitted
changes, since the pinned version then differs from what the agent saw.

Commits link to posts too. A commit message that starts with a post ID
(`7k3m9q: add parser`) belongs to that task. The index reads `git log`
incrementally, so a task lists its commits, and `commit:` search finds the
task behind a commit.

Post links use the file name, so a forum folder also opens in Obsidian. File
and commit links show there as plain text.

## 4. Visibility, staleness and ranking

### Derived state

- **Superseded**: a post that a newer post lists in `supersedes`.
- **Stale**: a post with a file link whose lines changed since the pinned
  commit. The changed hunks are compared with the linked range, and renames
  are followed. A deleted file marks the link **gone**. Results are cached
  per (commit, path, HEAD) and recomputed only when HEAD moves.

### Depth

Search hides old material by depth instead of only ranking it lower:

| Depth | Shows |
| --- | --- |
| `0` (default) | current posts: not stale, not superseded |
| `1` | adds stale posts |
| `2` | adds superseded posts, i.e. everything |

Rules:

- Drafts appear only when asked for (`is:draft`), which is what the review
  queue shows.
- Hidden matches are counted, not dropped silently. The last line of a result
  says so: `+3 stale (--depth 1), +2 superseded (--depth 2)`. One line keeps
  old material findable without spending an agent's context on it.
- A filter that asks for a hidden state, such as `is:stale`, raises the depth
  by itself.
- `forum show <id>`, a link and the graph reach any post at any depth. A
  superseded post shows a "superseded by" banner.

Within the depth, ranking is text match × age × state:

- stale posts are weighted ×0.6 and superseded ones ×0.2
- verified posts are weighted ×1.2
- age decays slowly, and faster for an older post when a newer one exists in
  the same tag and kind

The weights live in `forum.yaml`.

## 5. Search language

The CLI, the hooks and the app's search bar share one query language. Terms
are combined with AND, `-` negates a term, and a comma means OR inside one
filter.

| Term | Matches |
| --- | --- |
| `pairing timeout` | fuzzy text in title, body and excerpt |
| `"exact phrase"` | exact text |
| `kind:task` | kind (`task,question` for either) |
| `tag:sync` | tag; repeat for AND, `tag:sync,ui` for OR |
| `status:doing` | status |
| `author:agent`, `author:human`, `author:cauã`, `model:opus` | who wrote it |
| `created:2026-11`, `created:2026-11-01..2026-12-15`, `created:>2026-12-01`, `created:<30d` | creation date: a month, a range, before or after, or relative |
| `active:<7d` | threads with a post in that period |
| `file:src/sync.rs` | posts linking to that file; `file:src/sync.rs#L50` only those whose range covers line 50; `file:src/**` takes globs |
| `commit:a1b2c3d` | posts linking to that commit, and the task it belongs to |
| `links:7k3m9q` | posts linking to that post |
| `linked:7k3m9q` | posts that post links to |
| `has:links`, `has:file`, `has:commit`, `has:answer`, `has:commits` | has any of that kind of link; with `-` for none (`-has:links`) |
| `is:stale`, `is:superseded`, `is:gone`, `is:draft`, `is:verified`, `is:open` | derived state; `is:open` means open questions, open findings, and tasks not done |
| `thread:7k3m9q` | posts in that thread |
| `forum:around` | one forum of the workspace |
| `depth:1` | the same as `--depth 1` |
| `sort:new`, `sort:old`, `sort:active` | order; relevance by default |

Examples:

- `kind:decision tag:sync created:2026-11`
- `-has:links kind:finding` (findings with no links, which need context)
- `file:src/pair.rs is:open`
- `kind:task status:blocked sort:active`

## 6. Tasks and the tracker

Tasks are posts of kind `task`. There is no second structure or API: they use
the same files, the same query language and the same commands.

| `TRACKER.md` section | In the forum |
| --- | --- |
| Goal | `goal` in `forum.yaml` |
| Tasks | `task` posts; progress and blocked reasons are replies |
| Decisions | `decision` posts; a changed decision supersedes the old one |
| Open | open `question` and `finding` posts |
| Log | worked out from finished tasks, resolved threads and their commits |

- **`forum tracker`** prints the one-minute overview `TRACKER.md` gave:
  - the goal
  - tasks by status
  - recent decisions
  - open questions
  - a dated log

  It can also write that overview to `TRACKER.md` for readers without the
  tool. That file is generated and never edited by hand.
- **Commit convention**: `<task id>: <what changed>`, for example
  `7k3m9q: add query parser`. This replaces `T<n>: …`.
- **`forum import tracker <file>`** turns an existing `TRACKER.md` into posts,
  so the other projects can move over.
- **Not overloading the tool**: the only additions are one root kind with its
  own statuses and the commit-message link. Done tasks follow normal depth
  rules and age out of default results gradually.

Until the CLI works (T4), forumia itself keeps using its `TRACKER.md`. It
switches over in T12.

## 7. Architecture

```
forumia/
  crates/core       model, read and write, link grammar, query language, index,
                    search, ranking, staleness, commit links, markdown to HTML
  crates/cli        the `forum` binary, including `forum hook <event>` and
                    `forum install claude`
  app/src-tauri     Tauri 2 commands over the core, file watcher
  app/ui            Svelte 5 + TypeScript: views only
  claude/           skill and CLAUDE.md snippet, built into the binary
```

- **Rust for everything except the UI.** Parsing, search, git and rendering
  live in `crates/core`, so the link grammar and query language exist exactly
  once. The UI calls Tauri commands and draws what they return.
- **One binary for agents and hooks.** A native binary starts in milliseconds,
  which is what lets a hook run on every file read. No Node, no runtime to
  install.
- **Git**: read in-process with `gix` (blobs at a commit, HEAD, log) and diffed
  with `imara-diff`. The `git` executable is a fallback only where gix lacks
  something, such as rename detection.
- **Index**: posts are parsed into memory and saved as a binary snapshot in
  `.cache/`.
  - **Refreshing:** one directory listing gives every file's size and mtime
    without opening the files, so only changed posts are re-parsed.
  - **Search:** fuzzy matching uses `nucleo-matcher`, with term scoring and
    filters over in-memory data.
  - **Fallback:** if the speed budgets fail at 5k posts, move full-text search
    to `tantivy`.
- **Markdown**: rendered to HTML in the core with `pulldown-cmark`, with
  `[[ ]]` links turned into chips. The UI never parses the format itself.
- **Graph**: the core supplies nodes and edges. The UI draws them with
  graphology and sigma.js (WebGL).
- **Watching**: the `notify` crate tells the UI when a post changes.

### Speed budgets

These are tested in T3, using 5,000 generated posts (`cargo run --release -p
forum-core --example bench`). They are the tool's own time; starting any
process on this machine adds about 29 ms on top (`git --version` takes 31 ms).

| Path | Budget |
| --- | --- |
| `forum hook post-tool-use`, cold, on every file read | < 30 ms |
| `forum search`, cold | < 50 ms |
| App search, keystroke to drawn results | < 16 ms |
| Staleness of every post after HEAD moves | < 1 s |
| App start to usable | < 1 s |
| Agent post appearing in the open app | < 300 ms |

## 8. The agent side

### CLI

```
forum search <query> [--depth 0|1|2] [--json]
forum show <id>                     a post with its thread, compact
forum about <path>[#Lx-y]           posts that link to this code (= search file:…)
forum new <kind> --title … --tags … < body        prints the new ID
forum reply <id> < body
forum status <id> <status>          e.g. forum status 7k3m9q doing
forum accept <question-id> <answer-id>
forum supersede <old-id> <new-id>
forum tracker [--write]             the overview; --write regenerates TRACKER.md
forum check                         format, broken links, stale report
forum digest                        what's new for an agent starting a session
forum import tracker <file>
forum hook <event>                  Claude Code hook entry, reads hook JSON on stdin
forum install claude                hooks, skill, CLAUDE.md snippet into a repo
```

Output is short and plain, one line per post:

```
7k3m9q  question  open  stale  Why does pairing retry…
```

That way agents don't spend tokens on decoration. `--json` gives full
records. Agent posts are created as drafts, unless `forum.yaml` turns that
off. Tasks and replies to existing threads are never drafts, because agents
need them to work.

### Claude adapter

`forum install claude <repo>` sets up:

- **Skill `forum`**: the format, the query language and the CLI. It loads only
  when needed, so it costs nothing per session.
- **CLAUDE.md snippet**, kept to a few lines:
  - search before re-deciding something
  - commit as `<task id>: …`
  - write a draft after a non-obvious finding or decision
  - never edit someone else's post; reply or supersede instead
- **Hooks**:
  - `SessionStart` runs `forum hook session-start`. It prints at most about
    10 lines: tasks in progress, open questions, posts since the last session,
    and drafts waiting, as `hookSpecificOutput.additionalContext`. If the
    input ever carries `model`, it is written to `CLAUDE_ENV_FILE` as
    `FORUM_MODEL`, a fallback for the author's model.
  - `PreToolUse` on `Bash` runs `forum hook pre-tool-use`. When the command
    mentions `forum`, it records for the session (`.cache/who-<session>.json`)
    the subagent type and where its transcript is. `forum new` and
    `forum reply` read that back by `CLAUDE_CODE_SESSION_ID` and take the
    model from the newest assistant line of the subagent's transcript
    (`<session>/subagents/agent-<id>.jsonl`), else its metadata, else the main
    transcript. Checked live on Claude Code 2.1.300: hook input carries no
    `model` at all, a subagent's hooks do carry `agent_id` and `agent_type`,
    and its transcript has no assistant line yet when PreToolUse fires, which
    is why the model is read later. A record older than two minutes is
    ignored.
  - `PostToolUse` on `Read|Edit|Write` runs `forum hook post-tool-use`. It
    prints nothing when no current post links to the file, and otherwise at
    most 3 lines such as `- 7k3m9q decision: Use three retries`, as
    `hookSpecificOutput.additionalContext`. Each file is reported once per
    session, so reading it again costs nothing.
  - No hook forces posting at the end of a session. That would fill the forum
    with noise. The CLAUDE.md rule and the review queue cover it.
- **No MCP server at first.** The CLI through Bash costs no context until
  used; an MCP server is added only if that turns out not to be enough.

### How it fits with the other files

| File | Holds |
| --- | --- |
| `CLAUDE.md` | how to work: rules and workflow |
| Claude memory | facts about the user, across projects |
| `.forum/` | the project: tasks, decisions, questions, findings, and the reasoning behind them |

Project facts that would otherwise become Claude memories go in the forum,
where the user can see and edit them. The project-manager skill (the user's
own, at `~/.claude/skills/project-manager`) needs reworking to point at the
forum instead of `TRACKER.md`. That rework is the user's.

## 9. The app

- **Layout**:
  - left rail: forums, saved searches, tags
  - centre: results, a thread or the task board
  - right panel: whatever the selected link points to (code at the pinned
    commit with the range highlighted, a commit's diff, "what changed since"
    for a stale link, or the post's neighbourhood in the graph)
- **Search bar**: the full query language, with completion for filter names,
  tags, files, post IDs and dates. The filters in use show as chips you can
  remove. A depth switch (0/1/2) shows hidden counts. Searches can be saved
  to the left rail.
- **Keyboard first**:
  - `Ctrl+K` quick-open
  - `/` search
  - `j`/`k` move
  - `Enter` open
  - `b` board
  - `g` graph
  - `t` tracker
  - `R` review queue (there: `a` approve, `d` discard)
  - `n` new post
  - in a thread: `r` reply, `s` supersede, `1`–`4` set the status
- **Views**:
  - Search.
  - Thread: replies, and for a task its commits.
  - Task board: columns by status.
  - Graph: whole forum or focused on a post's neighbourhood. Colour shows the
    tag, fading shows a superseded post, and a ring marks a stale one.
  - Review queue: drafts only, with their count on the rail. Verifying an
    agent post is optional, done from the post view, and never a backlog.
  - Compose: markdown, where typing `[[` offers a picker for posts, files and
    commits.
- **Live**: a post an agent writes appears while you look at it.
- **Look**: Tokyo Night Storm, the palette from firefox-homepage and the
  user's terminal:
  - backgrounds `#16161e`, `#1f2335`, `#24283b`, `#292e42`
  - text `#c0caf5`, muted `#565f89`, dim `#3b4261`
  - accents blue `#7aa2f7`, cyan `#7dcfff`, magenta `#bb9af7`, red `#f7768e`,
    green `#9ece6a`

  It is dense and quiet: colour carries meaning (kind, status, stale) rather
  than decoration.

## 10. Build plan

| Task | What | Who |
| --- | --- | --- |
| T2 | Core: model, read and write, link grammar, validator, tests | builder, reviewed by manager |
| T3 | Core: index, snapshot, query language, search, depth, ranking, staleness, commit links; speed tests on 5k generated posts | manager + builder |
| T4 | CLI, including `tracker` and `import tracker` | builder |
| T5 | Claude adapter: hooks, skill, installer | manager |
| T6 | App shell: workspace, search bar, thread view, live updates | manager + builder |
| T7 | Graph view | builder |
| T8 | Compose, reply, review queue, task board | builder |
| T9 | Design pass on the app in Tokyo Night Storm | manager, with the user |
| T11 | Tasks in the forum: the `task` kind end to end (statuses, commit links, `forum tracker`) | folded into T2–T4; this row tracks the check |
| T12 | Switch forumia itself from `TRACKER.md` to its own forum | manager |

T4 and T6 can run at the same time once T3 is done; they share no files.
Later, the other repos in the workspace (around, sea_guy, le_reader) are
imported with `forum import tracker`.
