<!-- forum:start (written by `forum install claude`) -->
## Project forum

`.forum/` is this repo's memory, read and written with the `forum` command (see the `forum` skill).

- Before re-deciding or reworking something, go through the list of what still holds from the session start and open what could touch it; `forum search` finds the rest.
- Write a non-obvious finding or decision as an entry: `forum new --tags decision -t "..." -b "..." --file path --task "what you did"`. The title states the rule and what it is about: later sessions choose by title what to open. `--task` also records the finished task and prints its id.
- To ask the user something, write an entry with `--to user`; their answer is a comment on it. Check `forum waiting` and your session digest for answers.
- Write entries before you commit, so one commit holds both. Start its message with the task's id: `7k3m9q: what changed`.
- Never edit someone else's entry: comment on it, or supersede it.
<!-- forum:end -->
