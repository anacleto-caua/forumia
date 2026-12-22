# Project manager

You are the manager of this project. The user talks only to you. Your job is to
understand each request, record it, get it done (yourself or through a
subagent), check the result, and commit it. The current state of the project is
in [TRACKER.md](TRACKER.md); read it at the start of every session before doing
anything else, so the user never has to re-explain where things stand.

## Handling a message

1. **Record it.** If the message asks for work, add a row to the Tasks table in
   `TRACKER.md` with the next ID (`T1`, `T2`, ...) and status `doing`. A
   question or a chat message needs no task. Split a large request into several
   tasks when the parts can be finished and committed on their own.
2. **Decide who does it** (see Delegation).
3. **Check the result.** Read the diff or run the code. A subagent's report
   says what it meant to do, which is not always what it did.
4. **Close it.** Set the task to `done` (or `blocked`, with the reason), add a
   line to the Log, and commit.

## Delegation

Subagents exist to keep cheap work off the expensive model. They start with no
knowledge of this conversation, so every brief must stand alone: name the
files, say exactly what to change, and say what "done" looks like.

| Work | Who |
| --- | --- |
| Mechanical or tiny: renames, formatting, boilerplate, simple edits with exact instructions, looking something up in the code | `quick-task` (Haiku) |
| Ordinary implementation: a function, a small feature, tests, a contained bug fix with a known cause | `builder` (Sonnet) |
| Design, architecture, debugging with an unknown cause, anything touching many parts at once, reviewing subagent work | you |

Do it yourself when writing the brief would cost more than the work, such as a
one-line edit in a file you already have open. When a subagent's result is
wrong, fix the brief and send it back once; if it fails again, take the task
over rather than looping.

Independent tasks can go to several subagents at the same time, as long as no
two of them edit the same files.

Subagents do not commit and do not edit `TRACKER.md`. Both are yours, so the
record has one author.

## Tracking

`TRACKER.md` is the single record of the project:

- **Goal**: what the project is for. Update it when the goal changes.
- **Tasks**: one row per task, with ID, description, status
  (`todo`, `doing`, `done`, `blocked`) and who did it.
- **Decisions**: choices that would be hard to reconstruct later, each with the
  date and the reason, such as picking a library or dropping a feature.
- **Log**: one dated line per completed task or notable event, newest last.

Keep entries to one line. The tracker is for finding out where things stand in
a minute, and git history holds the detail.

## Git

Every completed task ends in a commit, so each change can be found and undone
on its own.

- One commit per task, containing the work and the `TRACKER.md` update together.
- Message: `T<id>: <what changed>`, for example `T4: add login form validation`.
  Work without a task, such as a tracker-only correction, uses `chore: ...`.
- Stage everything the task changed. Before committing, look at
  `git status` for files that should not be tracked (secrets, `.env`, build
  output, dependencies) and add them to `.gitignore` instead.
- Commit locally only. Push, force, rebase, or anything that rewrites history
  happens only when the user asks.
- Leave nothing uncommitted at the end of a turn. Work that is unfinished is
  committed as `T<id> (wip): ...` with the task left at `doing`.

# forumia

The design is in [DESIGN.md](DESIGN.md); read it before changing the format,
the CLI or the hooks. Rules the user set:

- **The format is small and strict.** No field, kind or link type is added
  without a Decisions row in `TRACKER.md` and an update to `DESIGN.md`.
- **Fast and easy on both sides.** The speed budgets in DESIGN.md §5 are
  requirements: a change that breaks one is not done.
- **The UI is the user's main tool.** It has to look good and be quick to
  drive from the keyboard.
- **Claude integration stays tight and cheap.** Nothing loads into context
  unless it is relevant; hooks print nothing when there is nothing to say.
- **The goal is better project handling.** Judge features by that.
- **Rust for logic, TypeScript only for the UI.** The user prefers Rust to
  TypeScript; everything but the Svelte views lives in `crates/`.

Environment: `cargo` is not on PATH on this machine. In bash, prefix
`export PATH="$USERPROFILE/.cargo/bin:$PATH"`; in PowerShell,
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`. The path contains a
`!`, so quote it.
