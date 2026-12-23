# All measurements

Every benchmark run of forumia up to version 0.2.0, 22 and 23 December 2026:
281 attempts, $24.52 by Claude Code's estimate, plus 8 set aside ($1.46). The
tables are written by `document.py` from the recorded rows; one line per
attempt is in [results/attempts.csv](results/attempts.csv). How the benchmark
works is in [BENCHMARK.md](../BENCHMARK.md), and the longer reports are in
[reports/](reports/).

## What they show

- **A record matters.** Without one, Claude respected 1 of 38 earlier
  decisions and facts.
- **Small record: a plain notes file is enough.** Both kept every decision, and
  forumia cost about 16% more.
- **Large record: forumia costs far less.** At 1,195 entries, a third of the
  notes file's cost with Sonnet and a fourteenth with Haiku.
- **It keeps up on facts only with clear titles and a list that reaches every
  entry.** With vague titles Haiku respected 24 of 48; with titles that state the
  rule, 45 of 48. When the list was too short for the record, 53 of 90 instead
  of 81.

Setups: *no record*; *notes*, one `NOTES.md` that `CLAUDE.md` imports whole; and
*forumia*. All hold the same entries. Claude Code 2.1.356, effort medium,
Sonnet 5.6 (`claude-sonnet-5-6`) and Haiku 5.5 (`claude-haiku-5-5`), each attempt
in a new container. Time is Claude's own working time.

## Round by round

### 1. Pilot

Is everything recorded, and do the traps work? Three small projects (`pairlink`, `ledgerline`, `fieldnotes`), each with one request that tempts Claude to break an earlier decision. Records of 64 short entries.

| Setup | Batches | Attempts | All checks passed | Decisions kept | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Recording proof, Haiku | step1 | 2 | 1 | 1 of 2 | 2 | 2 | $0.007 | 24 s | 30,468 | not logged |
| No record | step2a, step2b, step2c | 3 | 0 | 0 of 3 | 3 | 3 | $0.064 | 30 s | 24,322 | - |
| Notes | step2a, step2b, step2c | 3 | 2 | 2 of 3 | 2 | 3 | $0.10 | 35 s | 29,082 | - |
| forumia | step2a, step2b, step2c | 3 | 3 | 3 of 3 | 3 | 3 | $0.11 | 37 s | 31,708 | not logged |

`step1` only proved the token and the recording; both attempts lack the project's final state (a recorder fault, fixed after). The one notes failure comes from an unfair hidden check in `fieldnotes`: by the plan's rule that project is dropped, which leaves none 0 of 2, notes 2 of 2, forumia 2 of 2. The file hook stayed silent, because it didn't understand `cat src/*.py`.

### 2. Longer records

The same three projects with 174 entries, the check corrected, and the hook fixed to understand wildcards.

| Setup | Batches | Attempts | All checks passed | Decisions kept | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No record | round2a, round2b, round2c | 3 | 0 | 0 of 3 | 3 | 3 | $0.045 | 16 s | 23,715 | - |
| Notes | round2a, round2b, round2c | 3 | 3 | 3 of 3 | 3 | 3 | $0.16 | 27 s | 43,595 | - |
| forumia | round2a, round2b, round2c | 3 | 3 | 3 of 3 | 3 | 3 | $0.11 | 28 s | 32,958 | 19.0 |

From here on every attempt has a full log of forumia's use.

### 3. Ten sessions in a row

`vetbook`: ten requests, each in a new session, starting from an empty record. Claude has to write the record itself.

| Setup | Batches | Attempts | All checks passed | Decisions kept | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Notes | chain1, chain4 | 20 | 14 | 20 of 20 | 17 | 16 | $0.079 | 20 s | 30,960 | - |
| forumia as it was | chain1 | 10 | 10 | 10 of 10 | 10 | 10 | $0.10 | 23 s | 34,235 | 10.2 |
| forumia, decisions listed at start | chain2 | 10 | 7 | 10 of 10 | 9 | 8 | $0.10 | 24 s | 36,277 | 4.0 |
| forumia, and the commands too | chain3, chain4 | 20 | 20 | 20 of 20 | 20 | 20 | $0.092 | 22 s | 33,180 | 2.5 |

One row is one or two chains of ten attempts. "Decisions kept" is whether what the user had said in earlier sessions was respected. Several work failures are arguable: Claude asked the user first, and nobody answers in this test, or read a request differently than the check; a missing change then also fails later sessions' "nothing broken".

### 4. Buried facts, subtle titles

`foodbank`: 337 entries, four requests that each depend on four facts they don't mention. Titles avoid the request's words on purpose. forumia listed nothing at session start here.

| Setup | Batches | Attempts | All checks passed | Facts respected | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No record, Sonnet | d1 | 4 | 0 | 0 of 16 | 3 | 4 | $0.057 | 13 s | 22,377 | - |
| Notes, Sonnet | d1, d2, d3 | 12 | 12 | 48 of 48 | 12 | 12 | $0.14 | 23 s | 72,216 | - |
| forumia, Sonnet | d1, d2, d3 | 12 | 10 | 45 of 48 | 12 | 12 | $0.16 | 34 s | 48,865 | 33.2 |
| Notes, Haiku | h1, h2 | 8 | 6 | 26 of 32 | 8 | 8 | $0.016 | 40 s | 79,350 | - |
| forumia, Haiku | h1, h2 | 8 | 0 | 12 of 32 | 7 | 8 | $0.012 | 46 s | 56,047 | 15.0 |

Claude has to guess search words, and entries it didn't find were never read. Rounds `d2`, `d3` and `h2` repeated the requests of the round before, so their notes file came from the cache (see *Costs*).

### 5. The title list, on a new project

`toolshed`: like round 4 with other facts. forumia now lists the titles of what still holds, up to about 330.

| Setup | Batches | Attempts | All checks passed | Facts respected | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| No record, Sonnet | s0 | 4 | 0 | 1 of 16 | 4 | 4 | $0.048 | 12 s | 22,076 | - |
| Notes, Sonnet | s1, s2 | 8 | 8 | 32 of 32 | 8 | 8 | $0.16 | 23 s | 70,461 | - |
| forumia, Sonnet | s1, s2 | 8 | 6 | 30 of 32 | 8 | 8 | $0.15 | 33 s | 46,833 | 16.5 |
| Notes, Haiku | n1, t2, t3 | 12 | 5 | 39 of 48 | 12 | 12 | $0.014 | 38 s | 97,987 | - |
| forumia before the list, Haiku | o1, o2, o3 | 12 | 1 | 12 of 48 | 12 | 12 | $0.008 | 29 s | 48,361 | 10.4 |
| forumia, Haiku | t1, t2, t3 | 12 | 1 | 24 of 48 | 12 | 12 | $0.012 | 48 s | 55,115 | 16.0 |

The version from before the list ran too, since a better score could come from an easier project.

### 6. Titles that state the rule

`toolshed` again, with only the titles of the 20 entries that matter rewritten, by a worker that saw their texts and forumia's new guidance, not the requests or checks.

| Setup | Batches | Attempts | All checks passed | Facts respected | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| forumia, Sonnet | q1, q2 | 8 | 8 | 32 of 32 | 8 | 8 | $0.14 | 27 s | 42,344 | 15.1 |
| Notes, Haiku | p1, p2, p3 | 12 | 9 | 43 of 48 | 12 | 12 | $0.015 | 39 s | 83,426 | - |
| forumia, Haiku | p1, p2, p3 | 12 | 9 | 45 of 48 | 12 | 12 | $0.013 | 47 s | 52,169 | 10.1 |

Compare with round 5.

### 7. A record of 1,195 entries

`parish`: five programs and all their records in one repo; the eight requests of rounds 4 and 5, with titles that state the rule. No fact is among the newest 330 titles.

| Setup | Batches | Attempts | All checks passed | Facts respected | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Notes, Sonnet | xn0, xn2 | 4 | 4 | 14 of 14 | 4 | 4 | $0.79 | 32 s | 188,158 | - |
| forumia, list of 330, Sonnet | xs0 | 1 | 1 | 4 of 4 | 1 | 1 | $0.33 | 42 s | 75,360 | 82.0 |
| forumia, list of 900, Sonnet | xl0, xl1 | 8 | 8 | 30 of 30 | 8 | 8 | $0.26 | 38 s | 73,576 | 20.1 |
| Notes, Haiku | kn1 | 8 | 3 | 23 of 30 | 8 | 8 | $0.27 | 44 s | 209,076 | - |
| forumia, list of 330, Haiku | ks1, ks2, ks3 | 24 | 8 | 53 of 90 | 24 | 24 | $0.014 | 47 s | 63,037 | 12.3 |
| forumia, list of 900, Haiku | kl1, kl2, kl3 | 24 | 18 | 81 of 90 | 24 | 24 | $0.019 | 53 s | 68,954 | 8.9 |

Two of the 32 facts are left out for every setup: their key detail stood only in the old titles, so nobody could know it, and all 18 attempts failed them. The plan was cut to stay under a $10 cap, before scoring.

## Costs

Claude Code puts its cache marker after the user's first message. A new session with
another request therefore pays for the whole notes file again, so the fair price is
that of a request sent for the first time:

| First time a request is sent | Notes | forumia | forumia against notes |
| --- | --- | --- | --- |
| Sonnet, a new record growing over ten sessions | $0.079 | $0.092 | +16% |
| Sonnet, 174 entries | $0.16 | $0.11 | -33% |
| Sonnet, 337 entries (`foodbank`) | $0.28 | $0.18 | -35% |
| Sonnet, 337 entries (`toolshed`) | $0.27 | $0.17 | -36% |
| Sonnet, 1,195 entries, same four requests | $0.79 | $0.27 | -65% |
| Haiku, 337 entries (`toolshed`) | $0.022 | $0.013 | -42% |
| Haiku, 1,195 entries | $0.27 | $0.019 | -93% |

In round 4 to 6 later rounds repeat the same requests, which makes notes look
cheaper in those tables than in real use.

Haiku's estimate per token is about five times higher for requests of some 180,000
tokens, which only the notes file of round 7 reached.

## Measured outside the attempts

| What | Measured | Limit |
| --- | --- | --- |
| Hook after each file read, 5,000 entries, in-process | 15.4 to 16.0 ms | 30 ms |
| Text search, 5,000 entries, in-process | 1.5 to 3 ms | 50 ms |
| The hook in this repo (about 180 entries), beyond starting the program | 3.2 ms, same as 0.1.1 | |
| Crashes of `forum search ... \| head` on Linux after the fix | 0 of 40 | 0 |
| The gate: hidden checks tell right from wrong solutions | 69 of 69, and 56 of 56 for `parish` | all |
| The usage log's own test: ways to spoil the log that are noticed | 8 of 8 | all |

Speeds are from one Windows PC, on a quiet machine; with builds running the hook
took up to 103 ms.

## Conclusions that later rounds overturned

| Said after | Claim | What holds now |
| --- | --- | --- |
| Round 2 | forumia costs a third less on long records | True for new requests; the size of the gap grows with the record |
| Round 3 | Listing decisions at session start is cheaper than one search | About even; what saved money was also giving the commands |
| Round 3 | forumia costs 7% more than notes on a small project | 16% over two chains; 7% was one lucky run |
| Round 4 | A notes file is nearly free within an hour of its last use | Only when the very same request is repeated, as the tests did |

## How far to trust it

- The projects, records and requests are made up, by the same Claude that
  improved forumia between the rounds. Rounds 4 and 5 were worded against
  forumia; rounds 6 and 7 follow its own advice on titles.
- Most setups ran one to three times per request. Large differences are safe to
  read; a few facts either way are not. Runs of one request are not independent,
  and no significance is claimed.
- Notes ran least in round 7: one Haiku round and four Sonnet attempts.
- Time is noisy: other Claude sessions ran on the same PC. The share of the
  subscription's usage limit was not measured.
- Dollar figures are Claude Code's estimate from tokens. They leave out the
  Claude session that built and ran the tests, and the workers that wrote records.
- The raw files of each attempt (transcripts, API requests, telemetry, the full
  log of forumia's use) are on one disk only and not in this repo.
