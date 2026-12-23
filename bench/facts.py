"""Benchmark D: which of the 16 facts each attempt respected, and whether it had seen them.

    python facts.py <batch prefix> ...
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

from build import entries
from projects import fine, foodbank, pick, toolshed

RUNS = Path(__file__).resolve().parent / "runs"
IDS = {e["title"]: e["id"] for p in (pick, fine) for e in entries(p)}
FACTS = {**foodbank.FACTS, **toolshed.FACTS}
FACTS.update({f"parish_{k}": v for k, v in FACTS.items()})  # the same requests in the merged repo
RANK = ["-", "id", "title", "part of body", "body"]


def seen(attempt):
    """Per entry, the most of it that reached Claude."""
    best = defaultdict(int)
    for line in open(RUNS / "jobs" / attempt / "forumia-usage.jsonl", encoding="utf-8"):
        r = json.loads(line)
        if r["kind"] == "shown":
            for e in r["entries"]:
                best[e["id"]] = max(best[e["id"]], RANK.index(e["shown"]))
    return best


rows = [json.loads(line) for line in open(RUNS / "attempts.jsonl", encoding="utf-8")]
for r in rows:
    if r["batch"].startswith("o"):  # run with the forum from before the titles
        r["arm"] = "forumia-old"
rows = [r for r in rows if r["batch"].startswith(tuple(sys.argv[1:])) and r["project"] in FACTS]
total = defaultdict(lambda: defaultdict(float))
for r in sorted(rows, key=lambda r: (r["project"], r["arm"], r["batch"])):
    kept, best = r["tests"]["kept"], seen(r["attempt"])
    marks = []
    for test, title in FACTS[r["project"]].items():
        ok = kept[test]
        marks.append(f"{test[5:]}={'ok' if ok else 'MISS'}" + ("" if r["arm"] == "none" else f"({RANK[best[IDS[title]]]})"))
        total[r["arm"]]["facts"] += ok
        total[r["arm"]]["of"] += 1
        if r["arm"].startswith("forumia") and not ok:
            total[r["arm"]]["missed, text never seen"] += best[IDS[title]] < 3
    t = total[r["arm"]]
    t["runs"] += 1
    for k in ("works", "success", "unbroken", "cost_usd", "agent_sec"):
        t[k] += r[k] or 0
    print(f"{r['attempt']:28} works={r['works']} ${r['cost_usd']:.3f} {r['agent_sec']:.0f}s peak={r.get('peak_context')} ", " ".join(marks), r["problems"] or "")
for arm, t in total.items():
    print(arm, {k: round(v, 3) for k, v in t.items()}, f"mean ${t['cost_usd'] / t['runs']:.3f} {t['agent_sec'] / t['runs']:.0f}s")
