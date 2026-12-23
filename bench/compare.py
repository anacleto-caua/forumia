"""Benchmark D over the rounds of 2026-12-23: facts, cost and misses per setup.

    python compare.py [-m]      -m also lists what was missed
"""

import collections
import json
import sys

show = "-m" in sys.argv
sys.argv = ["facts.py", "no such batch"]
from facts import FACTS, IDS, RANK, seen  # noqa: E402

# batch letters -> test, model, setup (None: the attempt's own arm)
SETS = {
    "t": ("subtle titles", "haiku", "forumia"), "n": ("subtle titles", "haiku", "notes"), "o": ("subtle titles", "haiku", "forumia-old"), "s": ("subtle titles", "sonnet", None),
    "p": ("plain titles", "haiku", None), "q": ("plain titles", "sonnet", "forumia"),
    "kn": ("parish", "haiku", "notes"), "kl": ("parish", "haiku", "forumia-long"), "ks": ("parish", "haiku", "forumia-short"),
    "xn": ("parish", "sonnet", "notes"), "xl": ("parish", "sonnet", "forumia-long"), "xs": ("parish", "sonnet", "forumia-short"),
}
# The plain titles left out what only the old titles said (Wednesday, number
# 100), so in parish nobody can know these two. All 18 attempts failed them.
VOID = {"parish_vanruns": "test_bridge", "parish_council": "test_dummy"}
total, missed = collections.defaultdict(collections.Counter), collections.Counter()
for line in open("runs/attempts.jsonl", encoding="utf-8"):
    r = json.loads(line)
    letters = r["batch"].rstrip("0123456789")
    if letters not in SETS or r["project"] not in FACTS:
        continue
    test, model, arm = SETS[letters]
    arm = arm or r["arm"]
    if letters == "t" and r["arm"] == "notes":
        arm = "notes"
    best = seen(r["attempt"])
    t = total[test, model, arm]
    t["runs"] += 1
    t["problems"] += bool(r["problems"])
    checks = {k: v for k, v in r["tests"]["kept"].items() if k != VOID.get(r["project"])}
    t["success"] += bool(r["works"] and r["unbroken"] and all(checks.values()))
    for k in ("works", "unbroken"):
        t[k] += bool(r[k])
    t["usd"] += r["cost_usd"]
    t["sec"] += r["agent_sec"]
    t["peak"] = max(t["peak"], r["peak_context"])
    for check, ok in checks.items():
        title = FACTS[r["project"]][check]
        t["kept"] += ok
        t["of"] += 1
        if not ok:
            how = "" if arm == "notes" or arm == "none" else RANK[best[IDS[title]]]
            t["missed: " + (how or "?")] += 1
            missed[test, model, arm, title, how] += 1
for k, t in total.items():
    n = t["runs"]
    print(*k, f"| {t['kept']}/{t['of']} facts, all right {t['success']}/{n}, works {t['works']}, unbroken {t['unbroken']} | ${t['usd'] / n:.3f} {t['sec'] / n:.0f}s peak {t['peak']} |", {a: b for a, b in t.items() if a.startswith("missed")}, "PROBLEMS" if t["problems"] else "")
if show:
    for k, n in missed.most_common():
        print(n, *k, sep=" | ")
