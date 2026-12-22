# forumia: design

Status: draft for review (T1). Sections marked **to verify** depend on Claude
Code behaviour that must be checked before it is built on.

## 1. What it is

A forum that lives inside each repo, read and written by the user and by AI
agents. Posts are small markdown files linked to code at a commit, to commits,
and to each other. Three front ends share one core:

- **App** (Tauri + Svelte): fuzzy search, threads, graph, writing and review.
  This is the user's main way in.
- **CLI** (`forum`): what agents and hooks call; also handy in a terminal.
- **Claude adapter**: hooks, a skill and a CLAUDE.md snippet that put the
  forum in front of Claude at the right moments and nowhere else.

The aim is better project handling. Code and git keep *what* changed; agent
sessions lose *why*, what was tried, and what was decided. The forum keeps
that, ties it to the exact code it is about, and notices when that code moves.

## 2. Storage

Each repo that uses forumia has a `.forum/` folder, committed with the code:

```
.forum/
  forum.yaml        name, topic list, ranking settings
  posts/<id>.md     one file per post, flat
  .cache/           index and staleness cache (gitignored)
```

- **Per repo, committed with the code.** A branch carries its own discussion,
  commit links resolve in the same repo, and agents find posts with a plain
  grep from the working directory.
- **One file per post**, replies included. Two agents replying at once never
  touch the same file, so there are no merge conflicts.
- **IDs** are 6 random characters from Crockford base32 (`7k3m9q`), not
  sequential numbers: agents in separate worktrees or branches would collide
  on `P12`. Written as `#7k3m9q` in prose and `[[7k3m9q]]` as a link.
- **A workspace** is a list of repos with a `.forum/` folder. The app shows
  them together. Each forum's `name` in `forum.yaml` is its prefix in
  cross-forum links (`[[around:7k3m9q]]`).
- **Topics are a fixed list** in `forum.yaml`. The CLI refuses unknown topics
  unless told to add one, so `sync` and `syncing` don't split a topic in two.

## 3. Post format

```markdown
---
id: 7k3m9q
kind: question
title: Why does pairing retry three times before giving up?
topics: [sync, pairing]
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

### Fields

| Field | On | Meaning |
| --- | --- | --- |
| `id` | all | Matches the file name. |
| `kind` | all | `question`, `answer`, `decision`, `finding`, `note`. |
| `title` | thread roots | Replies have none. |
| `topics` | thread roots | From the forum's topic list. |
| `thread` | replies | ID of the thread's root post. |
| `reply_to` | replies, optional | The post being answered, for nesting. Defaults to the root. |
| `status` | thread roots | `open` or `resolved`. |
| `accepted` | question roots, optional | ID of the accepted answer. |
| `supersedes` | optional | IDs this post replaces. |
| `draft` | optional | `true` keeps the post out of search and the graph until approved. |
| `verified` | agent posts, optional | `{by, at}`: a human confirmed it. |
| `author` | all | `{kind: human, name, email}` or `{kind: agent, tool, model, role?, session?}`. Filled in by the tool. |
| `created` | all | UTC timestamp. Filled in by the tool. |
| `source` | optional | `{session?, excerpt}`. The excerpt is the record; the session link may break. |

Fields not in this table are rejected. `superseded`, `stale` and reply counts
are never stored: the index works them out, so there is one source of truth
and old files are never rewritten.

What changes after a post is written: `status`, `accepted`, `draft` and
`verified`, plus body edits by the author. Everything else is fixed.

### Links

Links go in the body, inside `[[ ]]`, with an optional `|label`:

| Link | Points to |
| --- | --- |
| `[[7k3m9q]]` | a post |
| `[[@a1b2c3d]]` | a commit |
| `[[src/sync.ts@a1b2c3d]]` | a file as it was at a commit |
| `[[src/sync.ts#L40-72@a1b2c3d]]` | a line range at a commit |
| `[[around:7k3m9q]]`, `[[around:src/x.rs#L3@a1b2c3d]]` | the same, in another forum of the workspace |

The commit is pinned by the tool. An agent writes `[[src/sync.ts#L40-72]]`,
and `forum new` adds the current `HEAD`. It warns if the file has uncommitted
changes, since the pinned version then differs from what the agent saw.

Post links use the file name, so a forum folder also opens in Obsidian. File
and commit links show there as plain text.

## 4. Derived state

The index works these out from the posts and git:

- **Superseded**: a post that a newer post lists in `supersedes`. It is hidden
  from default search and agent results, faded in the graph, and shows a
  "superseded by" banner. Links and "show old" still reach it.
- **Stale**: a post with a file link whose lines changed since the pinned
  commit (`git diff -U0 <sha> HEAD -- <path>`, with hunks checked against the
  range). Renames are followed. A deleted file makes the link **gone**. Stale
  posts are flagged and ranked lower, never hidden: the idea may still hold.
  Results are cached per (commit, path, HEAD).
- **Ranking**: text match × status weight × age. The weights are current 1.0,
  stale 0.8, superseded 0.2 (shown only with "show old"), and verified ×1.2.
  Age decays slowly, and faster for an older post when a newer one exists in
  the same topic and kind. Drafts never rank. The weights live in
  `forum.yaml`.

## 5. Architecture

```
forumia/
  packages/core     schema, parse/write, link grammar, index, search, ranking, staleness
  packages/cli      `forum`, a Node entry bundled to one file
  packages/claude   hook scripts, skill, CLAUDE.md snippet, installer
  app/              Tauri 2 + Svelte 5
```

- **TypeScript everywhere.** The core is used by both the CLI and the app.
  Files and git sit behind two small interfaces, `Fs` and `Git`: Node
  implements them for the CLI, Tauri plugins for the app.
- **Almost no Rust**, as in le_reader. The app's Rust only registers plugins:
  `fs` with a watcher, `shell` limited to `git`, and `dialog`.
- **Git through the `git` executable** on both sides. No libgit2 and no
  native modules.
- **Index**: `.forum/.cache/index.json`, rebuilt incrementally from file mtime
  and size. Full-text fuzzy search uses MiniSearch (fuzzy and prefix matching,
  field boosts, saves to disk). Quick-open matches titles and IDs with
  uFuzzy.
- **Graph**: graphology and sigma.js (WebGL), with the ForceAtlas2 layout in a
  web worker.
- **Markdown**: markdown-it, plus a plugin that renders `[[ ]]` links as chips.

### Speed budgets

These are tested in T3, using 5,000 generated posts:

| Path | Budget |
| --- | --- |
| `forum about <path>`, cold, run from a hook on every file read | < 150 ms |
| App search, keystroke to results | < 16 ms |
| App start to usable | < 1 s |
| Agent post showing in the open app | < 500 ms (file watcher) |

## 6. The agent side

### CLI

```
forum search <query> [--topic t] [--kind k] [--all]   ranked; --all includes superseded
forum show <id>                                      a post with its thread, compact
forum about <path>[#Lx-y]                            posts that link to this code
forum new <kind> --title … --topics … < body         prints the new ID
forum reply <id> < body
forum supersede <old-id> <new-id>
forum resolve <id> [--accept <answer-id>]
forum check                                          schema, broken links, stale report
forum digest                                         what's new for an agent starting a session
```

Output is short and plain: one line per post (`7k3m9q  question  open  stale  Why does pairing…`)
so agents don't spend tokens on decoration. `--json` gives full records.
Agent posts are created as drafts, unless the user turns that off in
`forum.yaml`.

### Claude adapter

`forum install claude <repo>` sets up:

- **Skill `forum`**: the format and the CLI. It loads only when needed, so it
  costs nothing per session.
- **CLAUDE.md snippet**, kept to a few lines: search the forum before
  re-deciding something; write a draft after a non-obvious finding or
  decision; never edit someone else's post, reply or supersede instead.
- **Hooks**:
  - `SessionStart` runs `forum digest`, which prints at most about 10 lines:
    open questions for agents, replies since the last digest, and drafts
    waiting. It also writes the session ID and model to `CLAUDE_ENV_FILE`, so
    `forum new` can fill in `author` itself (**to verify**: which fields the
    hook receives, and whether a subagent's role reaches the hook).
  - `PostToolUse` on `Read|Edit|Write` runs `forum about <path> --hook`. It
    prints nothing when no post links to the file, and otherwise at most 3
    lines such as `2 posts on this file: 7k3m9q (stale) …`. It returns them as
    additional context (**to verify**: the exact output shape).
  - No hook forces posting at the end of a session. That would fill the forum
    with noise. The CLAUDE.md rule and the review queue cover it.
- **No MCP server at first.** The CLI through Bash costs no context until
  used; an MCP server is added only if that turns out not to be enough.

### How it fits with the other files

| File | Holds |
| --- | --- |
| `CLAUDE.md` | how to work: rules and workflow |
| Claude memory | facts about the user, across projects |
| `TRACKER.md` | status: tasks, what's open, what's done |
| `.forum/` | reasoning: why decisions were made, what was tried, how problems were solved |

Tracker Decisions rows can link a decision post for the full story. Project
facts that would otherwise become Claude memories go in the forum, where you
can see and edit them.

## 7. The app

- **Layout**:
  - left rail: forums, topics and filters
  - centre: results or a thread
  - right panel: whatever the selected link points to (code at the pinned
    commit with the range highlighted, a commit's diff, "what changed since"
    for a stale link, or the post's neighbourhood in the graph)
- **Keyboard first**:
  - `Ctrl+K` quick-open
  - `/` search
  - `j`/`k` move
  - `Enter` open
  - `g` graph
  - `r` reply
  - `n` new post
  - `v` verify
  - `s` supersede
- **Views**:
  - Search: live, with filters for kind, status, topic, human or agent, stale
    and old.
  - Thread.
  - Graph: whole forum or focused on a post's neighbourhood. Colour shows the
    topic, fading shows a superseded post, and a ring marks a stale one.
  - Review queue: drafts, and agent posts not yet verified.
  - Compose: markdown, where typing `[[` offers a picker for posts, files and
    commits.
- **Live**: watches `.forum/posts`, so a post an agent writes appears while
  you look at it.
- **Look**: to be decided with the user before T9.

## 8. Build plan

| Task | What | Who |
| --- | --- | --- |
| T2 | Core: schema, read and write, link grammar, validator, tests | builder, reviewed by manager |
| T3 | Core: index, search, ranking, staleness, speed tests on 5k generated posts | builder, reviewed by manager |
| T4 | CLI | builder |
| T5 | Claude adapter: hooks, skill, installer; start using it on forumia itself | manager |
| T6 | App shell: open a workspace, search, thread view, live reload | manager + builder |
| T7 | Graph view | builder |
| T8 | Compose, reply, review queue | builder |
| T9 | Design pass on the app | manager, with the user |

T4 and T6 can run at the same time once T3 is done; they share no files.
Later, the other repos in the workspace (around, sea_guy, le_reader) get a
`.forum/` once forumia has been used on itself.

## 9. Open questions for the user

1. **Should tasks move into the forum too?** `TRACKER.md` could become a
   generated view of task and decision posts. That ties the two together
   fully, but changes the workflow every project uses. Proposed: not now;
   revisit after T5.
2. **Look of the app**: reuse the Tokyo Night Storm palette from
   firefox-homepage, or something else?
3. **Almost no Rust**: carried over from le_reader. Confirm it applies here.
