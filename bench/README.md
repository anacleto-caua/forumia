# bench: does forumia help Claude keep a project's decisions?

The plan and its rules are in [BENCHMARK.md](../BENCHMARK.md). This folder is
Python glue around Harbor, apart from the product.

- `projects/`: one file per project: code, history, record, prompt, hidden checks, reference and tempting solution
- `build.py`: makes a Harbor task per project and arm
- `check.py`: the gate before attempts: the checks tell the solutions apart
- `agent.py`, `recorder.py`: Harbor's Claude Code agent, with everything recorded
- `run.py`: runs a batch (**spends subscription usage**)
- `record.py`: works out `runs/attempts.jsonl` from the raw files

Setup: `python -m venv .venv`, `pip install harbor==0.31.0` in it; build
`base/Dockerfile` as `forumia-bench-tools`; build `forum` for Linux into
`build/linux/` (see `base/forum.Dockerfile`) and that image as
`forumia-bench-base`. Then `build.py`, `check.py`, `run.py`.
