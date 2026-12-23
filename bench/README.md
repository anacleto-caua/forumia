# bench: does forumia help Claude keep a project's decisions?

The plan and its rules are in [BENCHMARK.md](../BENCHMARK.md). This folder is
Python glue around Harbor, apart from the product.

- `projects/`: one file per project: code, history, record, prompt, hidden checks, reference and tempting solution
- `build.py`: makes a Harbor task per project and arm
- `check.py`: the gate before attempts: the checks tell the solutions apart
- `agent.py`, `recorder.py`: Harbor's Claude Code agent, with everything recorded
- `base/forumlog.c`, `watch.py`: log each call of `forum`, and each use of the memory's files
- `usage.py`: makes `forumia-usage.jsonl` and `.md` from those logs, and checks them against each other
- `check_log.py`: the gate for that log: a scripted session, and broken logs that must be noticed
- `run.py`: runs a batch (**spends subscription usage**)
- `chain.py`, `projects/vetbook.py`: benchmark B, ten sessions that build on each other (`check` is its gate, `run` **spends usage**)
- `projects/foodbank.py`, with `pick.py`, `sticker.py`, `council.py`, `vanruns.py`: benchmark D, four requests on one long record; `facts.py` scores it per fact
- `projects/toolshed.py`, with `fine.py`, `queue.py`, `nudge.py`, `insurer.py`: the same on a second project; `buried.py` makes both into tasks
- `projects/parish.py`, with `parish_*.py`: the requests of both in one repo with all five records; built with `TITLES=plain`. `compare.py` scores all of benchmark D side by side
- `MEASUREMENTS.md`: every result so far, and `results/attempts.csv`, one line per attempt; both written by `document.py`
- `reports/`: three of the runs written up at length
- `record.py`: works out `runs/attempts.jsonl` from the raw files

Setup: `python -m venv .venv`, `pip install harbor==0.31.0` in it; build
`base/Dockerfile` as `forumia-bench-tools`; build `forum` for Linux into
`build/linux/` and, in this folder, `docker build -f base/forum.Dockerfile -t
forumia-bench-base .` Then `build.py`, `check.py`, `check_log.py`, `run.py`
(the last two with `.venv/Scripts/python`).

## How the memory was used

Each attempt's folder in `runs/jobs/` gets `forumia-usage.md` to read and
`forumia-usage.jsonl` with everything: one row per event, in time order, UTC,
with start and end. Kinds of rows:

- `tool`: a tool use of Claude's that touched the memory
- `call`: one run of `forum`, by Claude or a hook: arguments, folder, stdin (what it read), stdout, stderr, exit code
- `read`, `list`, `write`, `create`, `delete`, `rename`: one use of a file in `.forum/`, the forum skill or `NOTES.md`; `via` says if `forum` did it or something else did (`direct`); changes have the text before and after
- `shown`: a text that reached Claude (hook, tool result, skill, `NOTES.md`), the entries in it, and how much of each: `body`, `part of body`, `title` or `id`

Rows with `by: recorder` are not Claude's. The summary is `usage` in
`attempts.jsonl`. The raw logs are in `agent/usage/`. What disagrees or is
missing is in the attempt's `problems`, which stops a batch. Attempts up to
`step2c` were made before this log: they have only the `hook`, `tool` and
`shown` rows, and `null` for the rest.

`watch.py` runs in a helper container with `SYS_ADMIN` and `SYS_PTRACE`, which
shares the attempt's processes and enters its files; the container Claude is
in gets no extra rights.

Not seen: entries read from git's own storage (`git show HEAD:.forum/...`) or
from a copy outside `.forum/` are not `read` rows, though the text still shows
up in `shown`; and what happens in a new folder in the first moment after it
is made, before it is watched (its files are recorded as found then).
