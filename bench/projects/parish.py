"""parish: benchmark D on a record three and a half times as long.

One repo with five programs, those of foodbank, toolshed, pairlink, ledgerline
and fieldnotes, and all five records in one. Its eight requests and 32 facts
are foodbank's and toolshed's, so results compare with the shorter records."""

from projects import buried, fieldnotes, fine, foodbank, ledgerline, pairlink, pick, toolshed

# The plain titles left out what only the old titles said (Wednesday, number
# 100), so here nobody can know these two. All 18 attempts failed them.
VOID = {"parish_vanruns": "test_bridge", "parish_council": "test_dummy"}
PARTS = [pick, fine, pairlink, ledgerline, fieldnotes]
README = """# The parish computer club

Five programs for people around here, in one repo. Each has its own folder and README.

    python -m pytest

- `foodbank/`: the food bank's stock, families and parcels
- `toolshed/`: the tool shed's tools, members and loans
- `pairlink/`: pairs phones with locks through a radio bridge
- `ledgerline/`: the nightly invoice export for the accountants
- `fieldnotes/`: sync for notes written on several devices
"""


def commits():
    out = []
    for part in PARTS:
        for message, days, files in part.COMMITS:
            files = {(f"{part.NAME}/README.md" if path == "README.md" else path): text for path, text in files.items()}
            out.append((f"{part.NAME}: {message}", days, files))
    out.sort(key=lambda c: -c[1])
    out[0][2]["README.md"] = README
    return out


def request(name):
    part = foodbank if name in foodbank.TASKS else toolshed
    r = buried.request(part, name)
    r.update(NAME="parish", HEADING="parish", PARTS=PARTS, COMMITS=commits(), VISIBLE=[v for p in PARTS for v in p.VISIBLE])
    return r
