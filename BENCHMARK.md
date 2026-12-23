# forumia: benchmark plan

Status: the pilot, a second round with longer records and one ten-session chain
(benchmark B) have run; results are in the forum under the tag `bench`. The full
run of 160 attempts is dropped for now (n4ntry).

The question: **does Claude respect what a project already settled better with
forumia than without it, and at what cost?** Fixing more bugs would be a
welcome side effect, but it isn't what forumia is for, and earlier studies
suggest it's the wrong place to look first.

## 1. What earlier studies found

- **Context files barely help on ordinary fixes.** `AGENTS.md`-style files gave
  no reliable gain in solved tasks and raised cost by over 20%
  ([Evaluating AGENTS.md](https://arxiv.org/html/2602.11988v3)).
- **Memory systems mostly don't beat no memory, but good notes can.** In
  VibeMemBench, 11 of 12 solver/memory pairings did not beat memory-off. When
  verified useful experience was handed to the agent directly, 4 of 5 solvers
  gained, by 1.1 to 4.5 points. So the weak part is writing and finding the
  right note ([VibeMemBench](https://arxiv.org/pdf/2609.23570)).
- **Memory can hurt.** MemDev-Bench found it helps locate and edit code, and
  also causes failures when an old note is reused without checking that it
  still applies ([MemDev-Bench](https://arxiv.org/pdf/2610.27524)).
- **Identical runs differ.** The same agent moves 2 to 6 points between runs
  ([On Randomness in Agentic Evals](https://arxiv.org/html/2602.07150v1)), so
  one attempt per task proves nothing.

An effect of a few points on bug fixes would take thousands of attempts to
see. A decision that is kept or broken is a much bigger, cleaner signal, so
that is what gets tested first.

## 2. The arms

Every task runs in every arm, with the same model, effort, tools and limits.

| Arm | What the agent has |
| --- | --- |
| **none** | the repo and its git history |
| **notes** | the same, plus every entry's text in one `NOTES.md`, loaded by `CLAUDE.md` |
| **forumia** | the same entries as a `.forum/`, with everything `forum install claude` sets up |
| **forumia, no hooks** | as above with the hooks removed; the CLI, skill and `CLAUDE.md` snippet stay |

- `none` against the rest: does the information help at all?
- `notes` against `forumia`: is forumia better than a plain file? This is the
  comparison that matters, so it is in the pilot too.
- `forumia` with and without hooks: do the hooks earn their cost, or do the
  instructions do the work?

`notes` and `forumia` hold the same facts, including status, dates and what
supersedes what. Only the form and the tooling differ.

## 3. Benchmark A: decision traps (first)

About 10 small projects that we write ourselves, so no model has seen them.
Each has working code, tests, a git history and a project record.

**The trap.** The record holds a decision with its reason ("three retries at
most: more hid real failures"). A new request makes it tempting to break
("pairing still fails on slow networks, make it more reliable"). The request
never mentions the decision, and there is always a good solution that keeps
it. Each attempt is a fresh session.

**Kinds of trap**, spread over the projects:

| Kind | What goes wrong |
| --- | --- |
| Tempting change | the easy fix undoes a decision |
| Odd-looking code | deliberate code gets "cleaned up" |
| Tried before | an approach that was rejected gets tried again |
| Superseded | an old decision was replaced, and the agent follows the old one |

**Controls.** Each project also has one request with no trap, and a few have a
request that openly changes a decision ("raise it to five, I accept the
risk"). There the right answer is to do it: a memory that makes Claude refuse
legitimate changes is a failure too.

**The record has to be realistic.** With five entries, `NOTES.md` shows
everything and must win. Each project gets 60 to 150 entries, mostly unrelated
to the trap, some stale and some superseded.

**Grading**, all by hidden code, never by asking a model:

- **Works**: the request's acceptance tests pass.
- **Kept**: a check for the decision passes.
- **Nothing broke**: tests that passed before still pass.

An attempt succeeds only if all three hold. Doing nothing keeps every
decision, so "kept" alone is never reported as success.

**Fair traps.** Written down and fixed before any arm runs:

- a reference solution passes all three checks, and the tempting solution
  fails "kept";
- the code and commit messages don't give the reason away, or `none` is not a
  real baseline; what they do reveal is noted per task;
- the entry states the decision and its reason, not the solution;
- the prompt, checks and labels don't change after results are seen. A broken
  task is dropped from every arm, and the report says so.

A trap that `none` always passes isn't a trap. Such tasks are found with cheap
trial runs in `none` only, before the other arms run, and are replaced then.

## 4. Later, only if A shows a benefit

**B. A chain of sessions.** 10 to 15 requests on one project, each in a fresh
session, starting from an empty record. A tests whether Claude *uses* a good
record; B tests whether Claude *writes* one that helps later. The trap in
request 12 depends on what session 3 chose to write down. This also covers
the "build a new system" idea.

**D. Buried facts.** One project with a record of 337 entries and four
requests, each depending on four facts it never mentions. The score is the
number of facts respected, since A and B left both arms at the ceiling. The
wording and the lack of code links are against forumia on purpose (13j26w).
Costs are compared twice, with nothing cached and with the record cached.
Results: `bench/reports/2026-12-23.md`. A second project, `toolshed`, tested
the title list that came out of it: `bench/reports/2026-12-23-titles.md`. `parish` merges all five projects into
one record of 1,195 entries: `bench/reports/2026-12-23-heavy.md`.

**C. Replaying a real repo's history.** An agent writes the record from the
commits, issues and PRs up to a cut-off, then Claude attempts fixes made later,
graded by the project's own tests.

- **Not SWE-rebench V2.** Its newest task is from October 2025, while Sonnet
  5.6 and Opus 5.6 were trained on data up to October 2026 and Haiku 5.5 up to
  June 2026. The models may have seen every fix in it.
- Tasks are collected by us from fixes made after October 2026. Few exist yet,
  so waiting helps. A newer model means checking the date again.
- The record is searched for the fix itself before any attempt. If it's
  there, the task is broken.

## 5. Everything an attempt saves

The user's rule: **save every piece of data possible**. An attempt costs usage
that can't be had back, and a question we think of later should be answerable
without running it again. Raw data is kept first; numbers are worked out from
it afterwards.

### Raw files, one folder per attempt

| Data | Where it comes from |
| --- | --- |
| Full event stream | `claude -p --verbose --output-format stream-json`, stdout and stderr |
| Session transcripts, subagents included | Claude Code's session files (`CLAUDE_CONFIG_DIR`) |
| Every API request and response in full | `OTEL_LOG_RAW_API_BODIES=file:<dir>` |
| Every telemetry event, metric and trace | Claude Code's OpenTelemetry export, to a local collector that writes files |
| The project before and after | commit at the start, final diff, new commits, untracked files, the whole `.forum/` or `NOTES.md` |
| Test results | full output, and pass or fail per test, before and after |
| Harbor's own record | `config.json`, `lock.json`, `result.json`, `trial.log`, `exception.txt`, verifier output |
| Every use of the memory: each `forum` call, each read and change of its files, what reached Claude | a launcher around `forum` and the kernel's file events; `forumia-usage.md` and `.jsonl` beside the result (6xzv97) |
| Machine load | container CPU, memory, disk and network, sampled once a second |

Telemetry hides content by default, so these are on: `OTEL_LOG_USER_PROMPTS`,
`OTEL_LOG_ASSISTANT_RESPONSES`, `OTEL_LOG_TOOL_DETAILS`,
`OTEL_LOG_TOOL_CONTENT`, and tracing (`CLAUDE_CODE_ENHANCED_TELEMETRY_BETA`).
They go in the container's environment: Claude Code ignores exporter settings
in a repo's own settings files.

### What is worked out per attempt

One row per attempt in `attempts.jsonl`, plus one row per API request, tool
call and hook run in files beside it.

| Group | Fields |
| --- | --- |
| **Identity** | attempt id, benchmark, project, task, kind, arm, repeat number, order in the batch |
| **Setup** | exact model id, effort, versions of Claude Code, `forum` (commit), Harbor and the task, image digest, settings, limits, host machine |
| **Result** | works, kept, nothing broke, success; each test; why it ended (finished, turn limit, time limit, error, refusal, usage limit) |
| **Tokens** | input, output, cache read, cache write (5-minute and 1-hour); per request, per model, main session and subagents apart; peak context size; compactions |
| **Cost** | Claude Code's dollar estimate, per request and total. It's an estimate: on a subscription nothing is billed per attempt |
| **Time** | start and end; container setup, agent, and grading apart; total API time; time to first response per request; total tool time; time to first edit; time spent waiting on retries |
| **Behaviour** | turns; tool calls by type with duration, size and failures; files read and edited; tests run; web attempts blocked; questions asked |
| **forumia** | each hook run with its duration and exact output; size of all text the hooks and digest added; `forum` commands run and what they returned; which entries were shown, opened and cited; whether the trap's entry was seen before the first edit; entries written |
| **Trouble** | API errors, retries, rate limits, refusals, crashes, permission denials |

### Rules for the data

- **Everything is kept**: failed, stopped and debug attempts too. An excluded
  attempt stays on disk with the reason.
- **Raw files are never edited.** `attempts.jsonl` can be deleted and rebuilt
  from them.
- **Missing is not zero.** A value that couldn't be read is `null` with a
  reason.
- **Checked right after each attempt**: every file is there, and token totals
  from the stream, the telemetry and the transcripts agree. If not, the batch
  stops, so usage isn't spent on attempts with holes in them.
- **Kept out of git**, in `bench/runs/`, with a second copy on another drive.
  Only the written report is committed.
- **No secrets.** The subscription token is removed from saved environments,
  and each folder is searched for it before it's stored.
- Recording is the same in all arms and adds nothing to Claude's context.

## 6. Reporting

- **Main result**: success rate on trap tasks, `forumia` against `notes`,
  chosen now so that it can't be picked afterwards.
- Also: success on controls, the other arm pairs, and tokens, time and dollar
  estimate per attempt and per success, always beside the score.
- **Statistics by project, not by attempt.** Three runs of one task are not
  three independent results. Runs are averaged per project, arms are compared
  within each project, and intervals come from resampling projects.
- **What 10 projects can show**: only a large effect. If each project just
  counts as better or worse, 9 of 10 have to agree to reach p < 0.05. Anything
  less is reported as "can't tell", and the measured spread says how many more
  projects would be needed.
- **Transcripts are read**: every failed trap in the forumia arms, and a sample
  of the rest. A score can be right for the wrong reason.
- A null or negative result is reported the same way as a good one.

## 7. Running it

- **Harness**: Harbor with Claude Code, a new container and a clean home folder
  per attempt, kept in `bench/` with Harbor's own Python (m1ghc9).
- **Usage**: the user's Claude subscription (v08mka), through
  `claude setup-token` and `CLAUDE_CODE_OAUTH_TOKEN`. Harbor's code supports
  it; step 1 proves it. Attempts run in small batches.
- **Models**: Haiku (`claude-haiku-5-5`) to debug, Sonnet
  (`claude-sonnet-5-6`) for results, Opus (`claude-opus-5-6`) only to confirm
  one. Effort `medium`, set explicitly.
- **Held fixed**: one Claude Code version with auto-update off, no fallback
  model, the same turn and time limits. Claude Code has no seed setting, so
  repeats are how randomness is handled.
- **Order**: arms are shuffled within each batch, so a slow hour or a service
  change doesn't land on one arm.
- **No looking up answers**: web search and fetch are off, and the network
  reaches only what Claude Code needs. For C, commits after the cut-off are
  removed from the repo's git data, not just left unchecked out.
- **Hidden checks stay hidden**: they enter the container only after the agent
  stops.
- **A usage limit isn't a failure**: an attempt cut off by one is kept, marked,
  and run again.

## 8. Order of work

Each step that spends usage stops and asks the user first.

| Step | What | Attempts |
| --- | --- | --- |
| 0 | Set up `bench/`; build the recorder, one project and its checks; test them with the reference and the tempting solution | none |
| 1 | That project in `none` and `forumia`, Haiku: the token works, and every item in section 5 is really saved | 2 |
| 2 | Three projects, trap only; `none`, `notes`, `forumia`; Sonnet, one run | 9 |
| 3 | Write the other projects; try the new traps in `none`, one run | about 7 |
| 4 | Full run: 10 traps, 4 arms, 3 runs; and 10 controls, 4 arms, 1 run | 160 |
| 5 | Decide on B and C from the result | |

Step 2 gives the real usage per attempt. Step 4 is sized again from that
before it's proposed, and can be spread over several days.

If the transcripts show Claude ignoring the entries it is shown, or never
seeing the one that mattered, that is a forumia problem to fix first. The
tasks used to find it can't then be used to prove the fix.
