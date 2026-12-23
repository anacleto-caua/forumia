"""Writes MEASUREMENTS.md and results/attempts.csv from runs/attempts.jsonl.

    python document.py

Every number in the tables comes from the recorded rows. The words around them
are in ROUNDS and in the two texts below."""

import csv
import json
from pathlib import Path

from projects.parish import VOID

BENCH = Path(__file__).resolve().parent
ROWS = [json.loads(line) for line in open(BENCH / "runs" / "attempts.jsonl", encoding="utf-8")]
D = "facts"
# title, what it asked, notes, [(setup, batches, arm, only these projects)]
ROUNDS = [
    ("1. Pilot", "A", "Is everything recorded, and do the traps work? Three small projects (`pairlink`, `ledgerline`, `fieldnotes`), each with one request that tempts Claude to break an earlier decision. Records of 64 short entries.",
     "`step1` only proved the token and the recording; both attempts lack the project's final state (a recorder fault, fixed after). The one notes failure comes from an unfair hidden check in `fieldnotes`: by the plan's rule that project is dropped, which leaves none 0 of 2, notes 2 of 2, forumia 2 of 2. The file hook stayed silent, because it didn't understand `cat src/*.py`.",
     [("Recording proof, Haiku", ["step1"], None), ("No record", ["step2a", "step2b", "step2c"], "none"), ("Notes", ["step2a", "step2b", "step2c"], "notes"), ("forumia", ["step2a", "step2b", "step2c"], "forumia")]),
    ("2. Longer records", "A", "The same three projects with 174 entries, the check corrected, and the hook fixed to understand wildcards.",
     "From here on every attempt has a full log of forumia's use.",
     [("No record", ["round2a", "round2b", "round2c"], "none"), ("Notes", ["round2a", "round2b", "round2c"], "notes"), ("forumia", ["round2a", "round2b", "round2c"], "forumia")]),
    ("3. Ten sessions in a row", "B", "`vetbook`: ten requests, each in a new session, starting from an empty record. Claude has to write the record itself.",
     "One row is one or two chains of ten attempts. \"Decisions kept\" is whether what the user had said in earlier sessions was respected. Several work failures are arguable: Claude asked the user first, and nobody answers in this test, or read a request differently than the check; a missing change then also fails later sessions' \"nothing broken\".",
     [("Notes", ["chain1", "chain4"], "notes"), ("forumia as it was", ["chain1"], "forumia"), ("forumia, decisions listed at start", ["chain2"], "forumia"), ("forumia, and the commands too", ["chain3", "chain4"], "forumia")]),
    ("4. Buried facts, subtle titles", D, "`foodbank`: 337 entries, four requests that each depend on four facts they don't mention. Titles avoid the request's words on purpose. forumia listed nothing at session start here.",
     "Claude has to guess search words, and entries it didn't find were never read. Rounds `d2`, `d3` and `h2` repeated the requests of the round before, so their notes file came from the cache (see *Costs*).",
     [("No record, Sonnet", ["d1"], "none"), ("Notes, Sonnet", ["d1", "d2", "d3"], "notes"), ("forumia, Sonnet", ["d1", "d2", "d3"], "forumia"), ("Notes, Haiku", ["h1", "h2"], "notes"), ("forumia, Haiku", ["h1", "h2"], "forumia")]),
    ("5. The title list, on a new project", D, "`toolshed`: like round 4 with other facts. forumia now lists the titles of what still holds, up to about 330.",
     "The version from before the list ran too, since a better score could come from an easier project.",
     [("No record, Sonnet", ["s0"], "none"), ("Notes, Sonnet", ["s1", "s2"], "notes"), ("forumia, Sonnet", ["s1", "s2"], "forumia"), ("Notes, Haiku", ["n1", "t2", "t3"], "notes"), ("forumia before the list, Haiku", ["o1", "o2", "o3"], "forumia"), ("forumia, Haiku", ["t1", "t2", "t3"], "forumia")]),
    ("6. Titles that state the rule", D, "`toolshed` again, with only the titles of the 20 entries that matter rewritten, by a worker that saw their texts and forumia's new guidance, not the requests or checks.",
     "Compare with round 5.",
     [("forumia, Sonnet", ["q1", "q2"], "forumia"), ("Notes, Haiku", ["p1", "p2", "p3"], "notes"), ("forumia, Haiku", ["p1", "p2", "p3"], "forumia")]),
    ("7. A record of 1,195 entries", D, "`parish`: five programs and all their records in one repo; the eight requests of rounds 4 and 5, with titles that state the rule. No fact is among the newest 330 titles.",
     "Two of the 32 facts are left out for every setup: their key detail stood only in the old titles, so nobody could know it, and all 18 attempts failed them. The plan was cut to stay under a $10 cap, before scoring.",
     [("Notes, Sonnet", ["xn0", "xn2"], "notes"), ("forumia, list of 330, Sonnet", ["xs0"], "forumia"), ("forumia, list of 900, Sonnet", ["xl0", "xl1"], "forumia"), ("Notes, Haiku", ["kn1"], "notes"), ("forumia, list of 330, Haiku", ["ks1", "ks2", "ks3"], "forumia"), ("forumia, list of 900, Haiku", ["kl1", "kl2", "kl3"], "forumia")]),
]


def checks(r):
    return {k: v for k, v in r["tests"]["kept"].items() if k != VOID.get(r["project"])}


def success(r):
    return bool(r["works"] and r["unbroken"] and all(checks(r).values())) if r["project"] in VOID else bool(r["success"])


def pick(batches, arm):
    return [r for r in ROWS if r["batch"] in batches and arm in (None, r["arm"])]


def usd(x):
    return f"${x:.3f}" if x < 0.1 else f"${x:.2f}"


def table(kind, groups):
    out = [f"| Setup | Batches | Attempts | All checks passed | {'Facts respected' if kind == D else 'Decisions kept'} | Work done | Nothing broken | Cost each | Time each | Largest context | `forum` commands each |", "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
    for name, batches, arm in groups:
        rs = pick(batches, arm)
        n = len(rs)
        assert n, name
        kept = f"{sum(sum(checks(r).values()) for r in rs)} of {sum(len(checks(r)) for r in rs)}" if kind == D else f"{sum(bool(r['kept']) for r in rs)} of {n}"
        calls = [(r.get("usage") or {}).get("calls_by_claude") for r in rs]
        said = "-" if rs[0]["arm"] != "forumia" and arm else "not logged" if None in calls else f"{sum(calls) / n:.1f}"
        out.append(f"| {name} | {', '.join(batches)} | {n} | {sum(map(success, rs))} | {kept} | {sum(bool(r['works']) for r in rs)} | {sum(bool(r['unbroken']) for r in rs)} | {usd(sum(r['cost_usd'] for r in rs) / n)} | {sum(r['agent_sec'] for r in rs) / n:.0f} s | {max(r['peak_context'] for r in rs):,} | {said} |")
    return out


def mean(batches, arm, key=lambda r: r["cost_usd"], projects=None):
    rs = [r for r in pick(batches, arm) if projects is None or r["project"] in projects]
    return sum(key(r) for r in rs) / len(rs)


def costs():
    food = {"parish_" + x for x in ("pick", "sticker", "council", "vanruns")}
    rows = [
        ("Sonnet, 174 entries", ["round2a", "round2b", "round2c"], ["round2a", "round2b", "round2c"], None),
        ("Sonnet, 337 entries (`foodbank`)", ["d1"], ["d1"], None),
        ("Sonnet, 337 entries (`toolshed`)", ["s1"], ["s1"], None),
        ("Sonnet, 1,195 entries, same four requests", ["xn0", "xn2"], ["xl0", "xl1"], food),
        ("Haiku, 337 entries (`toolshed`)", ["n1"], ["t1"], None),
        ("Haiku, 1,195 entries", ["kn1"], ["kl1"], None),
    ]
    out = ["| First time a request is sent | Notes | forumia | forumia against notes |", "| --- | --- | --- | --- |"]
    chain = [sum(r["cost_usd"] for r in pick(b, a)) / 20 for b, a in ((["chain1", "chain4"], "notes"), (["chain3", "chain4"], "forumia"))]
    out.append(f"| Sonnet, a new record growing over ten sessions | {usd(chain[0])} | {usd(chain[1])} | {100 * (chain[1] / chain[0] - 1):+.0f}% |")
    for name, notes, forumia, only in rows:
        a, b = mean(notes, "notes", projects=only), mean(forumia, "forumia", projects=only)
        out.append(f"| {name} | {usd(a)} | {usd(b)} | {100 * (b / a - 1):+.0f}% |")
    return out


def aside():
    """Cost of what was set aside, from Claude Code's own result lines."""
    n = total = 0
    for f in (BENCH / "runs" / "set-aside").glob("*/*__*/agent/claude-code.txt"):
        n += 1
        for line in open(f, encoding="utf-8", errors="replace"):
            if '"type":"result"' in line.replace(" ", ""):
                try:
                    total += json.loads(line).get("total_cost_usd") or 0
                except ValueError:
                    pass
    return n, total


HEAD = """# All measurements

Every benchmark run of forumia up to version 0.2.0, 22 and 23 December 2026:
{n} attempts, ${cost:.2f} by Claude Code's estimate, plus {aside_n} set aside (${aside_cost:.2f}). The
tables are written by `document.py` from the recorded rows; one line per
attempt is in [results/attempts.csv](results/attempts.csv). How the benchmark
works is in [BENCHMARK.md](../BENCHMARK.md), and the longer reports are in
[reports/](reports/).

## What they show

- **A record matters.** Without one, Claude respected {none} earlier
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
"""

TAIL = """## Measured outside the attempts

| What | Measured | Limit |
| --- | --- | --- |
| Hook after each file read, 5,000 entries, in-process | 15.4 to 16.0 ms | 30 ms |
| Text search, 5,000 entries, in-process | 1.5 to 3 ms | 50 ms |
| The hook in this repo (about 180 entries), beyond starting the program | 3.2 ms, same as 0.1.1 | |
| Crashes of `forum search ... \\| head` on Linux after the fix | 0 of 40 | 0 |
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
"""


def main():
    used = {b for *_, groups in ROUNDS for _, batches, _ in groups for b in batches}
    assert used == {r["batch"] for r in ROWS}, used ^ {r["batch"] for r in ROWS}
    none = [r for r in ROWS if r["arm"] == "none" and r["batch"] != "step1"]
    kept = [v for r in none for v in (checks(r).values() if r["batch"] in ("d1", "s0") else [bool(r["kept"])])]
    n, total = aside()
    text = HEAD.format(n=len(ROWS), cost=sum(r["cost_usd"] for r in ROWS), aside_n=n, aside_cost=total, none=f"{sum(kept)} of {len(kept)}")
    out = [text, "## Round by round", ""]
    for title, kind, asked, note, groups in ROUNDS:
        out += [f"### {title}", "", asked, "", *table(kind, groups), "", note, ""]
    out += ["## Costs", "", "Claude Code puts its cache marker after the user's first message. A new session with", "another request therefore pays for the whole notes file again, so the fair price is", "that of a request sent for the first time:", "", *costs(), "", "In round 4 to 6 later rounds repeat the same requests, which makes notes look", "cheaper in those tables than in real use.", "", "Haiku's estimate per token is about five times higher for requests of some 180,000", "tokens, which only the notes file of round 7 reached.", "", TAIL]
    (BENCH / "MEASUREMENTS.md").write_text("\n".join(out), encoding="utf-8", newline="\n")

    (BENCH / "results").mkdir(exist_ok=True)
    with open(BENCH / "results" / "attempts.csv", "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow("attempt batch project setup model started works kept unbroken success facts_respected facts missed cost_usd agent_sec total_sec turns input output cache_read cache_write peak_context tool_calls forum_commands hook_chars problems".split())
        for r in sorted(ROWS, key=lambda r: r["started"]):
            c, t, u = checks(r), r["tokens"]["stream"], r.get("usage") or {}
            w.writerow([r["attempt"], r["batch"], r["project"], r["arm"], r["model"], r["started"][:19] + "Z", r["works"], r["kept"], r["unbroken"], int(success(r)), sum(c.values()), len(c), " ".join(k for k, v in c.items() if not v), round(r["cost_usd"], 5), r["agent_sec"], r["total_sec"], r["turns"], t["input"], t["output"], t["cache_read"], t["cache_write"], r["peak_context"], sum(r["tool_calls"].values()), "" if u.get("calls_by_claude") is None else u["calls_by_claude"], r["hook_output_chars"], len(r["problems"])])


main()
