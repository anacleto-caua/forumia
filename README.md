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
- **Claude Code integration**: a session starts with your new comments and
  what still waits on you; opening a file shows the entries about it. Hooks
  stay silent when there's nothing to say.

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

Commit `.forum/` with the code. Its `.cache/` folder is ignored. A forum from
before the remodel is converted with `forum migrate`.

## Everyday use

```sh
forum search pairing timeout              # ranked, current entries only
forum search "tag:decision tag:sync created:2026-11"
forum show 7k3m9q                         # an entry with its comments
forum new -t "Raise retries" --tags task,sync --file src/pair.rs#L40-72
forum new -t "Keep three retries?" --tags question --to user --set priority=high
forum waiting                             # what waits on the user
forum comment 7k3m9q --body "Yes, keep three."
forum status 7k3m9q done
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
```

Tests: `cargo test`. Speed check on 5,000 generated entries:
`cargo run --release -p forum-core --example bench`. The design, with the
reasoning behind it, is in [DESIGN.md](DESIGN.md), and this repo keeps its
own memory in `.forum/`: `forum tracker` from a clone.

## License

[MIT](LICENSE)
