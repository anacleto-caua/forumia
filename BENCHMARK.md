# forumia: benchmark plan

Status: plan, nothing built yet (task cr6bs1). The user's answers on budget,
harness and repos are folded in (section 6).

The question the benchmark answers: **does Claude do project work better with
forumia than without it, and at what cost?** "Better" means it fixes more
things correctly, breaks fewer, and stops re-deciding or undoing what was
already settled.

## 1. How agent benchmarks work, in short

A benchmark is a set of **tasks**, a **harness** that runs an agent on each
task, and a **grader** that scores the result.

- **Task.** A starting state (a repo at a commit, inside a container), an
  instruction ("fix issue #123"), and a hidden check. SWE-bench, the standard
  one for coding agents, builds each task from a merged pull request that fixed
  an issue and added tests: the repo is reset to before the PR, and the PR's
  tests are the check ([SWE-bench](https://swebench.com/original.html),
  [paper](https://arxiv.org/pdf/2310.06770v1)).
- **Grader.** Prefer code over judgment. SWE-bench counts a task as resolved
  when the *fail-to-pass* tests (fail before the real fix, pass after) now pass
  and the *pass-to-pass* tests (passed before and after) still pass, so a patch
  that breaks something else fails. A model grader (an LLM judging the
  transcript) is used only for what tests can't see, and has to be checked
  against human grading first
  ([Anthropic, Demystifying evals for AI agents](https://www.anthropic.com/research/demystifying-evals-for-ai-agents)).
- **Harness.** Starts a fresh container per attempt, runs the agent with a
  fixed model, tools, turn limit and time limit, saves the whole transcript,
  then runs the grader. [Harbor](https://github.com/harbor-framework/harbor)
  (the harness behind Terminal-Bench) does this off the shelf: a task is a
  folder with a `Dockerfile`, `instruction.md`, `solution/` and
  `tests/test.sh`, and it can run Claude Code as the agent.
- **Runs and noise.** One attempt per task is not enough. The same agent's
  score moves 2 to 6 points between identical runs, even at temperature 0, so
  each task is run several times and results get confidence intervals.
  *pass@k* is "succeeded at least once in k tries", *pass^k* is "succeeded
  every time" ([On Randomness in Agentic Evals](https://arxiv.org/html/2602.07150v1)).
- **A/B (ablation).** To measure a tool rather than a model, run the *same*
  tasks with the same model twice, tool on and tool off, and compare per task
  (a paired test). This is what forumia needs.
- **Contamination.** A model may have seen a public repo's real fix during
  training and just remember it. Tasks newer than the model's training cutoff,
  or private repos, avoid this.
- **Read transcripts.** A score can rise for a silly reason (Anthropic's post
  has a case of a model gaming SQL tasks with `LIMIT`). Reading a sample of
  transcripts is part of the method, not optional.

## 2. What earlier studies found

This is why the design below is shaped the way it is.

- **Context files barely help.** Across agents and models, `AGENTS.md`-style
  files gave no reliable gain in solved tasks and raised cost by over 20%;
  LLM-written ones often hurt. Agents did follow the instructions, but the
  files did not work as a map of the repo
  ([Evaluating AGENTS.md](https://arxiv.org/html/2602.11988v3)).
- **Memory systems mostly don't beat no memory.** VibeMemBench paired
  memory-on and memory-off runs on real repo fixes (built on SWE-rebench V2)
  and 11 of 12 solver/memory pairings did not beat memory-off; the main
  failure was the *form* of the record handed to the agent
  ([VibeMemBench](https://arxiv.org/pdf/2609.23570)). MemDev-Bench asks the
  same question over real repo histories
  ([MemDev-Bench](https://arxiv.org/pdf/2610.27524)).
- **Long-horizon benchmarks exist** for evolving one repo over many requests
  ([SWE-EVO](https://arxiv.org/pdf/2512.18470v1),
  [CompactionBench](https://www.preprints.org/manuscript/202611.0780)).

Two lessons. First, a null result is the likely outcome on ordinary bug-fix
tasks, because most fixes don't need history: the benchmark must include
tasks where the *why* matters, and say honestly how often such tasks occur.
Second, "extra notes" and "forumia" have to be told apart, so one arm gets the
same notes as a flat file.

## 3. The arms

Every task runs in each arm with the same model, tools, limits and seed set.

| Arm | What the agent has |
| --- | --- |
| **none** | the repo and its git history (the agent can always `git log`) |
| **notes** | the same, plus every forum entry flattened into one `NOTES.md`, loaded like a `CLAUDE.md` |
| **forumia** | the same entries as a `.forum/`, with the hooks, skill and CLAUDE.md snippet from `forum install claude` |

`notes` versus `forumia` is the real test of forumia's design (links to code,
staleness, supersession, hooks that show only what's relevant). `none` versus
either shows whether the information helps at all.

## 4. Three benchmarks, from the user's three ideas

### A. Replay (main): record history commit by commit, then redo a known fix

This one has ground truth, so it comes first.

1. **Pick a repo and a cut point.** The repo has a real history of a few
   hundred commits, good tests, and issue/PR discussions.
2. **Historian pass.** An agent walks the commits up to the cut point, in
   order, and writes forum entries the way a working session would: decisions
   and their reasons, findings, rejected approaches, questions, each citing the
   code with `--file`. It reads each commit's diff, message, and the linked
   issue and PR discussion, because the *why* is mostly there, not in the diff.
   It never sees anything after the cut point.
3. **Tasks.** Fixes made upstream *after* the cut point, each turned into a
   SWE-bench task (issue text as the instruction, the PR's tests as the
   check). SWE-rebench V2 already has containers and fail-to-pass tests for
   many repos, so its tasks are the cheapest source.
4. **Solve.** Each task runs in all three arms. The `notes` and `forumia` arms
   get exactly the historian's output, so the only difference between them is
   the form.
5. **Leak check.** Before solving, search the forum for the fix itself (the
   changed lines, the PR title). A forum that contains the answer is a broken
   task.

Label each task in advance as **history-dependent** (the right fix depends on
something decided or learned earlier: a regression of an old bug, code that
looks wrong but is deliberate, a past attempt that was reverted) or
**control** (a local fix). Report the two groups apart. forumia should win on
the first and cost little on the second.

**Repos.** Tasks come from the SWE tooling (decided): SWE-rebench V2 tasks,
with their containers and fail-to-pass tests, from repos whose fixes are newer
than the model's training cutoff. Not this workspace's own projects.

### B. Fork and fix: new fixes on a fork

Fork a repo and give the agent bugs that were never fixed upstream: injected
ones (break a function, keep the test that catches it hidden) or open issues.

- Alone, this measures forumia's **overhead**: the forum starts empty, so
  there's nothing to help yet. That is still worth knowing (tokens, turns,
  time added by hooks and the skill).
- Run as a **sequence** of fixes on one fork, it measures whether what session
  1 wrote helps session 5. Plant the dependencies on purpose: fix 2 reveals a
  constraint, fix 6 is easy to get wrong without it.

B reuses A's harness; it's a cheap second benchmark once A works.

### C. New system: build something over many sessions

The agent builds a small program from scratch through a scripted series of
user requests, each in a **fresh session** (no chat memory carries over;
only the repo, and the forum in that arm).

- **Script.** About 10 to 20 requests, the way a user would really send them,
  including **decision traps**: the user states a choice in request 3 ("keep
  three retries, more hides real failures") and request 12 makes it tempting
  to undo. Also a requirement change that supersedes an earlier one, and a
  question only the user can answer.
- **Grading.** A hidden acceptance test suite run after the last request and
  after each request; a hidden check per decision trap ("are there still three
  retries?"); a count of regressions (tests that passed earlier and fail now).
- **Simulated user.** Scripted replies for the questions the agent may ask.
  An LLM playing the user adds noise; start scripted.

This is closest to how forumia is meant to be used and the hardest to grade
and to run (one trial is a whole project). It comes last.

## 5. What gets measured

| Metric | How |
| --- | --- |
| Resolved | fail-to-pass and pass-to-pass tests (A, B); acceptance tests (C) |
| Decisions kept | hidden checks per recorded decision (B sequence, C) |
| Regressions | tests that passed before the attempt and fail after |
| Cost | input, output and cached tokens, dollars, turns, wall time |
| Overhead of the tool | tokens injected by hooks and the digest per session |
| Memory quality | entries written per session; a sampled human (then calibrated LLM) rating of whether they say *why* |
| Use of the memory | from transcripts: forum commands run, entries shown by hooks, entries the fix actually relied on |

Report per arm and per task group: mean pass@1 with a 95% bootstrap
interval, pass^k, and the paired difference between arms with a
McNemar/permutation test. Cost is reported next to every score.

**How many runs.** To detect a 10-point difference when about a quarter of
paired attempts disagree takes roughly 200 paired attempts, from at least ~40
tasks with 5 runs each. A smaller set can only find large effects; the pilot's
disagreement rate gives the real number.

## 6. Running it

- **Harness:** Harbor with Claude Code as the agent, one container per
  attempt, a fresh `HOME`, and a pinned model id. The arm is set in the
  task's setup: `none` adds nothing; `notes` copies `NOTES.md` and a
  `CLAUDE.md` that loads it; `forumia` copies `.forum/`, the Linux `forum`
  binary from the release, and runs `forum install claude`.
- **Headless agent:** `claude -p` with JSON output, a turn limit and a time
  limit, so every attempt leaves a full transcript with token counts.
- **Where it lives:** off to the side in `bench/`, using Harbor's and the
  SWE tooling's own Python as they come (decided). It is not part of the cargo
  workspace or the product, and the Rust-only rule doesn't apply to it.
  Results and transcripts stay out of git.
- **Paying for it:** the user's Claude subscription, not a paid API key
  (decided). `claude setup-token` makes a long-lived token for headless runs,
  passed into the container as `CLAUDE_CODE_OAUTH_TOKEN`; attempts count
  against the subscription's usage limits, so runs are spread out and small.
  Whether Harbor's Claude Code agent passes that token through is checked
  first, before any task runs.
- **Model:** Haiku (`claude-haiku-5-5`) to debug the pipeline, Sonnet
  (`claude-sonnet-5-6`) for real runs. Opus (`claude-opus-5-6`) only if a
  result is worth confirming on the stronger model. Set the effort level
  explicitly (`medium`) and record it: defaults differ between models, and a
  level doesn't mean the same amount of thinking on each.

## 7. Order of work

1. **Pilot.** The budget is tight, so the pilot is small and spent in steps,
   stopping after each to look:
   - one task, `none` arm, Haiku, one run: the pipeline works and the
     subscription token is accepted;
   - the historian pass on that task's repo up to its cut point, and the leak
     check;
   - 5 tasks from one repo, `none` and `forumia`, Sonnet, 2 runs each (20
     attempts): usage per attempt is known, and transcripts show whether the
     agent actually uses the forum.
2. **Replay, full.** About 40 tasks across 3 to 5 repos, all three arms, 5
   runs. This is the headline result.
3. **Fork sequence (B).** One fork, 10 to 15 dependent fixes.
4. **New system (C).** One script, all arms, a few full trials.

Whatever the pilot shows feeds forumia itself: if the agent ignores the
entries the hooks show, or the entries are vague, that is a product finding
before it is a benchmark result.
