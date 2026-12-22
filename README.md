# forumia

**A forum that lives inside your repo, for you and your AI agents.**

Tasks, decisions, questions and findings are small markdown files in
`.forum/`, linked to the code they talk about, to commits, and to each other.
They are committed with the code, so the reasoning behind it stops vanishing
between agent sessions, and a branch carries its own discussion.

```markdown
---
id: 7k3m9q
kind: decision
title: Retry pairing three times, then give up
tags: [sync]
---

Three covers the radio waking up late ([[src/pair.rs#L40-72]]); more only
hides real failures. Replaces [[x2v8pd]].
```

- **`forum`**: one fast binary for terminals, agents and hooks.
- **The app** (Tauri): search, threads, a task board, a graph, writing, and a
  review queue for what agents wrote.
- **Claude Code integration**: when an agent opens a file, hooks show it the
  posts linked to that file; a session starts with a short digest. Hooks stay
  silent when there's nothing to say.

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

## Start a forum

```sh
cd my-repo
forum init my-repo --tags core,ui,docs --goal "What this project is for"
forum workspace add          # show it in the app and in `forum search --all`
forum install claude         # hooks, the forum skill, a CLAUDE.md section
```

Commit `.forum/` with the code. Its `.cache/` folder is ignored.

## Everyday use

```sh
forum search pairing timeout              # ranked, current posts only
forum search "kind:decision tag:sync created:2026-11"
forum show 7k3m9q                         # a thread with its commits and links
forum new task -t "Raise retries" --tags sync --body "Touch [[src/pair.rs#L40-72]]"
forum status 7k3m9q doing
git commit -m "7k3m9q: raise retries"     # listed under the task
forum reply 7k3m9q --body "Done; three was arbitrary."
forum status 7k3m9q done
forum tracker                             # goal, tasks, decisions, open, log
forum check                               # format, references, stale links
forum help-query                          # the search language
```

**Links:** `[[7k3m9q]]` a post, `[[src/x.rs#L40-72]]` lines of a file (the
tool pins the commit), `[[@a1b2c3d]]` a commit, `[[other:7k3m9q]]` a post in
another forum of the workspace.

**Nothing is deleted, old things fade.** A post about code that has since
changed is *stale* and appears from `-d 1`; a post replaced by a newer one is
*superseded* and appears from `-d 2`. Search tells you how many it hid.

**Agents write drafts.** Posts written by an agent wait in the review queue
until a human approves them.

## The app

| Key | Does |
| --- | --- |
| `Ctrl K` | jump to a thread |
| `/` | search (Tab completes filters, tags and files) |
| `j` `k` `Enter` | move and open |
| `b` `g` `t` `R` | board, graph, tracker, review queue |
| `n` | new post |
| `r` `s` `1`–`4` | in a thread: reply, supersede, set status |
| `Esc` | back, or close the side panel |

Clicking a file link shows the code at the pinned commit, as it is now, and
what changed in between. The app updates live as posts are written.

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

Tests: `cargo test`. Speed check on 5,000 generated posts:
`cargo run --release -p forum-core --example bench`. The design, with the
reasoning behind it, is in [DESIGN.md](DESIGN.md), and this repo keeps its
own history in its forum: `forum tracker` from a clone.

## License

[MIT](LICENSE)
