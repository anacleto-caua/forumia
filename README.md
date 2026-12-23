# forumia

**A structured memory that lives inside your repo, for your AI agent and you.**

Claude writes down what it decides, finds and plans as small markdown entries
in `.forum/`, linked to the code they are about, to commits and to each
other. It reads them back, links them and supersedes them, so the reasoning
behind the code stops vanishing between sessions. You read the same memory,
post to it, comment on anything, and answer what Claude asks you.

```markdown
---
id: 7k3m9q
title: Retry pairing three times, then give up?
tags: [question, sync]
to: user
files: [src/pair.rs#L40-72@a1b2c3d]
links: [x2v8pd]
priority: high
author: {kind: agent, tool: claude-code, model: claude-opus-5-6}
created: 2026-12-22T14:03:00Z
---

Three covers the radio waking up late; more only hides real failures.
Replaces the plan in [[x2v8pd]]. OK to keep three?
```

- **Entries are free-form.** Only `id`, `author` and `created` are required.
  Tags are your own, and so is any other field (`priority: high`). Three tags
  mean something to the tool: `task`, `decision` and `question`.
- **Links live in the front matter** (`files`, `links`, `on`, `supersedes`),
  so the whole graph is readable without parsing prose.
- **Comments are entries** with `on: <id>`. An entry addressed to you
  (`to: user`) waits until you comment on it.
- **`forum`**: one fast binary for terminals, Claude and hooks.
- **The app** (Tauri): search, what's waiting on you, entries with their
  comments, a task board, a graph.
- **Claude Code integration**: a session starts with your new comments, what
  still waits on you, and the decisions and findings that still hold (by title
  once there are many). Opening a file shows the entries about it. Hooks stay
  silent when there's nothing to say.

## Does it help?

Measured on made-up projects with Claude Code, against the same record in one
`NOTES.md` that Claude always loads:

| Record | Setup | Facts respected | Cost per request |
| --- | --- | --- | --- |
| 1,195 entries, Sonnet 5.6 | notes | 14 of 14 | $0.79 |
| | **forumia** | 30 of 30 | **$0.26** |
| 1,195 entries, Haiku 5.5 | notes | 23 of 30 | $0.27 |
| | **forumia** | 81 of 90 | **$0.019** |
| Small, growing over ten sessions, Sonnet 5.6 | **notes** | all | **$0.079** |
| | forumia | all | $0.092 |

So: **for a small project a notes file is as good and a little cheaper; forumia
pays off as the record grows.** It needs titles that say what the rule is; with
vague ones Haiku missed half the facts. These are few runs per setup, made by
the project itself. Everything measured, limits and mistakes included, is in
[bench/MEASUREMENTS.md](bench/MEASUREMENTS.md).

## Install

Grab `forum` from the [latest release](https://github.com/anacleto-caua/forumia/releases/latest),
rename it to `forum` (`forum.exe` on Windows) and put it on your PATH, for
example in `~/.local/bin`.

| System | Asset |
| --- | --- |
| Windows x64 | `forum-windows-x86_64.exe` |
| Linux x64 | `forum-linux-x86_64` |
| macOS, Apple Silicon | `forum-macos-aarch64` |
| macOS, Intel | `forum-macos-x86_64` |

`SHA256SUMS` in the same release has the checksums.

## Start a memory

```sh
cd my-repo
forum init my-repo --goal "What this project is for"
forum workspace add          # show it in the app and in `forum search --all`
forum install claude         # hooks, the forum skill, a CLAUDE.md section
```

Commit `.forum/` with the code. Its `.cache/` folder is ignored.

**Upgrading from 0.1:** put the new `forum` on your PATH, then run `forum
migrate` and `forum install claude` in each repo. What changed is in
[CHANGELOG.md](CHANGELOG.md).

## Everyday use

```sh
forum search pairing timeout              # ranked, current entries only
forum search "tag:decision tag:sync created:2026-11"
forum show 7k3m9q x2v8pd                  # entries with their comments
forum new -t "Raise retries" --tags task,sync --file src/pair.rs#L40-72
forum new -t "Pairing retries stop at 3" --tags decision -b "Why" --task "Limit retries"
                                          # a decision and its finished task
forum new -t "Keep three retries?" --tags question --to user --set priority=high
forum waiting                             # what waits on the user
forum comment 7k3m9q --body "Yes, keep three."
forum status 7k3m9q done -b "Turned out easy"
git commit -m "7k3m9q: raise retries"     # listed under the task
forum tracker                             # goal, tasks, decisions, waiting, open, log
forum check                               # format, references, stale links
```

**Nothing is deleted, old things fade.** An entry about code that has since
changed is *stale* and appears from `-d 1`, unless it is a decision or still
open: those stay listed, marked stale. An entry replaced by a newer one
is *superseded* and appears from `-d 2`. Search tells you how many it hid.

## The app

| Key | Does |
| --- | --- |
| `Ctrl K` | jump to an entry |
| `/` | search (Tab completes filters, tags, fields and files) |
| `j` `k` `Enter` | move and open |
| `w` `b` `g` `t` | waiting on you, board, graph, tracker |
| `n` | new entry |
| `c` `s` `1`–`4` | in an entry: comment, supersede, set status |
| `Esc` | back, or close the side panel |

Clicking a file link shows the code at the pinned commit, as it is now, and
what changed in between. The app updates live as entries are written.

## Build from source

Needs Rust 1.91+, Node 22+ and git.

```sh
cargo build --release -p forum-cli                 # target/release/forum
cd app && npm install && npx tauri build --no-bundle   # target/release/forumia
```

```
crates/core   the format, links, index, search, staleness, rendering
crates/cli    the `forum` binary, hooks and installer
claude/       the skill, the CLAUDE.md section, the query reference
app/          the Tauri app (Rust commands in src-tauri, Svelte views in src)
bench/        the benchmark: projects, runner, measurements
```

Tests: `cargo test`. Speed check on 5,000 generated entries:
`cargo run --release -p forum-core --example bench`. The design, with the
reasoning behind it, is in [DESIGN.md](DESIGN.md), and this repo keeps its
own memory in `.forum/`: `forum tracker` from a clone.

## License

[MIT](LICENSE)
