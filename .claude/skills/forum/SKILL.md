---
name: forum
description: The project's forum in .forum/ - the project's memory: tasks, decisions, questions and findings, linked to code at commits. Use it to look up why something is the way it is before changing or re-deciding it, to record a decision or a non-obvious finding, to ask the user something that can wait, to pick up and update tasks, and whenever a hook mentions forum entries.
---

# The project forum

`.forum/posts/<id>.md` holds one entry per file: YAML front matter plus a
markdown body. Use the `forum` command for everything; never edit entry files
by hand.

## Format

Only `id`, `author` and `created` are always there (the tool writes them).
Optional fields: `title`, `tags`, `status`, `on`, `to`, `files`, `links`,
`supersedes`, `source`, and any field of your own.

- **Tags** classify an entry and are free. Three are reserved: `task` (has a
  status `todo|doing|done|blocked`, collects commits), `decision` (never
  resolved; replaced by superseding), `question` (`open` until `resolved`).
  `forum tags` lists those in use; reuse one before inventing a near-duplicate.
- **Fields of your own**: `--set priority=high`. `true`/`false` are booleans,
  numbers are numbers, `a,b` is a list. Search them as `priority:high`.
- **Links live in the front matter**: `--file src/x.rs#L40-72` (code; pinned to
  HEAD), `--link 7k3m9q` / `--link @a1b2c3d` (entries, commits; `forum:id` for
  another forum). `[[ ]]` mentions in the body are copied there for you.
- **Comments**: an entry with `on: <id>`. Progress notes, a blocked reason and
  the user's answers are comments. Comments nest.
- **Waiting**: an entry with `--to user` waits until the user comments on it
  or it is `resolved`.
- **Stale**: the cited lines changed since the entry was written. A stale
  decision still holds until it is superseded; check it against the code.
  **Superseded**: a newer entry replaces it.

## Commands

```sh
forum search <query> [-d 0|1|2] [--json]   # forum help-query for the language
forum show <id>... [--json]                # entries, comments, commits, link state
forum about src/x.rs#L40                   # entries citing that code
forum new -t "Title" --tags task,ui -b "What, and what done looks like"
forum new -t "Keep 3 retries?" --tags question --to user --file src/pair.rs#L40-72
forum new --tags decision -t "Use X" --supersedes <old> --link 7k3m9q --set area=sync < body.md
forum new --tags decision -t "Use X" -b "Why" --file src/a.rs --task "Add X"  # and the finished task, linked
forum new --tags task --status done -t "Fix Y"  # finished work with nothing to decide
forum comment <id> -b "progress, a reason, an answer"
forum status <id> doing|done|blocked|todo [-b "note"]  # others: open|resolved
forum supersede <old> <new>
forum waiting [who]                        # entries waiting on someone (default user)
forum tags                                 # tags in use, with counts
forum tracker                              # goal, tasks, decisions, waiting, open, log
forum check [--fix]                        # format, links, staleness; --fix pins code links
forum digest                               # what's new
forum migrate                              # rewrite an old-format forum
```

- An entry needs a title or a body. Bodies are markdown; pipe long ones on stdin.
- A title states the rule or the fact, and what it is about, in the words of
  someone about to work on that: `Pairing retries stop at 3, or the lock shuts
  off`, not `Three is enough`. Later sessions see only the titles, and open
  what theirs seems to touch.
- `--excerpt "..."` records the few lines of conversation behind an entry.
- Agents' entries are written directly; there are no drafts.
- Never edit or delete someone else's entry: comment, or write a new one and
  supersede the old.

## Working

- Search before deciding something: an old decision may already cover it. The
  session start lists what still holds, in a longer forum by title: go through
  the titles and open what could touch your work, since a rule may not use the
  words you would search for.
- Work done in one sitting: when it is finished, one `forum new ... --task`
  (or `--tags task --status done`), then one commit `7k3m9q: what changed`
  with the code and the entries. `forum new` checks its links; `forum check`
  isn't needed after it.
- Longer work: a task set `doing`, commits that start with its id, and
  `forum status <id> done -b "note"` before the last commit.
- Write an entry when the next session would want it: a decision with a reason
  someone could question, a bug's real cause, a measurement. Not every step.
- Something only the user can decide: write it with `--to user`, carry on, and
  read their comment on it later (`forum waiting`, the session digest).
