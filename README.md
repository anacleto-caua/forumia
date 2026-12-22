# forumia

A forum that lives inside each repo, for you and your AI agents. Posts are
small markdown files in `.forum/`, linked to code at a commit, to commits, and
to each other. Tasks, decisions, questions and findings all live there, so the
reasoning behind the code stops disappearing between agent sessions.

- **`forum`**: one fast binary for agents, hooks and terminals.
- **The app** (Tauri): search, threads, a task board, a graph, writing and
  review.
- **Claude Code integration**: hooks show an agent the posts linked to a file
  as it reads that file, plus a short digest when a session starts; a skill
  teaches it the format.

The full design is in [DESIGN.md](DESIGN.md).

## Install

Download `forum` from the [latest release](https://github.com/anacleto-caua/forumia/releases/latest)
and put it in a folder on PATH (`~/.local/bin`). The assets are
`forum-windows-x86_64.exe`, `forum-linux-x86_64`, `forum-macos-aarch64` and
`forum-macos-x86_64`, plus `SHA256SUMS`; rename yours to `forum` (`forum.exe`).
A release is built by `.github/workflows/release.yml` when a `v*` tag is
pushed.

## Build from source

Needs Rust (1.91+), Node 22+ and git. On this machine cargo is in
`%USERPROFILE%\.cargo\bin`, which is not on PATH.

```sh
cargo build --release -p forum-cli
cp target/release/forum.exe ~/.local/bin/        # any folder on PATH

cd app && npm install && npx tauri build --no-bundle
# the app: target/release/forumia.exe
```

## Start a forum in a repo

```sh
cd my-repo
forum init --tags core,ui --goal "What this project is for"
forum workspace add            # show it in the app and in `forum search --all`
forum install claude           # hooks, the forum skill, a CLAUDE.md section
forum import tracker TRACKER.md   # optional: bring an old tracker in
```

Commit `.forum/` with the code. Its `.cache/` folder is ignored.

## Everyday use

```sh
forum search pairing timeout          # ranked, current posts only
forum search "kind:decision tag:sync created:2026-11"
forum search file:src/pair.rs -d 1    # -d 1 adds stale posts, -d 2 superseded
forum show 7k3m9q                     # a thread with its commits and links
forum new task -t "Raise retries" --tags sync --body "Touch [[src/pair.rs#L40-72]]"
forum status 7k3m9q doing
git commit -m "7k3m9q: raise retries"     # the commit is listed under the task
forum reply 7k3m9q --body "Done; three was arbitrary."
forum status 7k3m9q done
forum tracker                         # goal, tasks, decisions, open, log
forum check                           # format, references, stale links
forum help-query                      # the search language
```

Links in bodies: `[[7k3m9q]]` a post, `[[src/x.rs#L40-72]]` lines of a file
(the tool pins the commit), `[[@a1b2c3d]]` a commit, `[[around:7k3m9q]]` a
post in another forum.

Old material is hidden rather than deleted:

- A post linking to code that has since changed is **stale**. It appears from
  depth 1.
- A post replaced by a newer one is **superseded**. It appears from depth 2.

Search says how many posts it hid.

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
what changed in between.

## Layout

```
crates/core   the format, links, index, search, staleness, rendering
crates/cli    the `forum` binary, hooks and installer
claude/       the skill, the CLAUDE.md section, the query reference
app/          the Tauri app (Rust commands in src-tauri, Svelte views in src)
```

Tests: `cargo test`. Speed check on 5,000 generated posts:
`cargo run --release -p forum-core --example bench`.
