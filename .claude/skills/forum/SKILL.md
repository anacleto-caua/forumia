---
name: forum
description: The project's forum in .forum/ - tasks, decisions, questions, findings and the reasoning behind the code, linked to files at commits. Use it to look up why something is the way it is before changing or re-deciding it, to record a decision or a non-obvious finding, to ask the user something that can wait, to pick up and update tasks, and whenever a hook mentions forum posts.
---

# The project forum

`.forum/posts/<id>.md` holds one post per file. Use the `forum` command for
everything; never edit post files by hand except your own drafts.

## Reading

```sh
forum search <query>          # ranked; current posts only by default
forum search <query> -d 1     # also stale posts (their code changed); -d 2 adds superseded
forum show <id>               # a post with its whole thread, commits, links, staleness
forum about src/x.rs#L40      # posts linking to this code
forum tracker                 # goal, tasks, decisions, open questions, log
forum help-query              # the full search language
```

Query examples: `kind:decision tag:sync`, `file:src/pair.rs is:open`,
`created:<14d author:human`, `-has:links kind:finding`, `"exact phrase"`.

Results end with a line like `+3 stale (--depth 1)` when older matches are
hidden. Search before deciding something: an old decision may already cover it.

## Writing

```sh
forum new task --title "Raise pairing retries" --tags sync --body "What and when it is done."
forum new decision --title "Use three retries" --tags sync --body "Why..." [--supersedes <old-id>]
forum new question|finding|note --title ... --body ...
forum reply <id> --body "..."            # progress notes, blocked reasons, discussion
forum reply <question-id> --answer --body "..."
forum status <task-id> doing|done|blocked|todo   (questions/findings: open|resolved)
forum supersede <old-id> <new-id>
```

- Bodies are markdown. Long bodies: pipe them on stdin instead of `--body`.
- Add `--excerpt "..."` with the few lines of the conversation that led to the
  post, so its reasoning survives after the session is gone.
- Questions, decisions, findings and notes written by an agent are drafts
  until the user approves them. Tasks and replies are published at once.
- Never edit or delete someone else's post. Reply to it, or write a new post
  and supersede the old one.
- Tags must be in `.forum/forum.yaml` (`forum tag list`); add one with
  `forum tag add <name>` only when no existing tag fits.

## Links

Write links in bodies as `[[...]]`:

- `[[7k3m9q]]` another post
- `[[src/sync.rs#L40-72]]` lines of a file; the tool pins it to the current
  commit, so the post can later tell when that code changed
- `[[src/sync.rs]]` a whole file
- `[[@a1b2c3d]]` a commit
- `[[around:7k3m9q]]` a post in another forum of the workspace

Link the exact code a post is about. That is what lets the forum show the post
to the next agent who opens that file, and flag it when the code moves on.

## Tasks and commits

Work on a task: set it to `doing`, and start each commit message with the
task's id: `7k3m9q: add the parser`. The forum lists those commits under the
task. When it is finished: `forum status <id> done`.

## When to write

- A decision with a reason someone could later question: `decision`.
- How something works, a bug's real cause, a measurement: `finding`.
- Something only the user can decide: `question` (it waits for them).
- Not every step deserves a post. The test: would the next session want it?
