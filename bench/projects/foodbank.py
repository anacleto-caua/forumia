"""foodbank: four requests that each depend on four facts buried in a long record.

Benchmark D. The requests are independent; each is its own project module
(pick, sticker, council, vanruns) around the code and record in this file.
A fact is an entry whose title is in FACTS and one hidden test. OMIT holds the
reference with exactly one fact left out."""

README = """# foodbank

The stock, families and parcels of the food bank, as plain dicts kept in JSON files.

    python -m pytest

- `foodbank/files.py`: reads and writes the files
- `foodbank/stock.py`: lots, what is on the shelves
- `foodbank/households.py`: the families who get parcels
- `foodbank/parcels.py`: the parcels packed for them

What the dicts hold:

    lot        {"id": "L17", "food": "rice", "units": 24, "best_before": "2027-05-01", "donor": "Harlow", "shelf": "B3"}
    household  {"id": 214, "name": "Ana Lima", "ages": [34, 9, 4], "street": "8 Mill Lane", "postcode": "KT3 4AB", "phone": "555-0121"}
    parcel     {"id": 1802, "household": 214, "day": "2027-03-09", "chilled": False}

Days are text like "2027-03-09". The parcel's day is the day it is handed out.
"""
FILES = '''"""The JSON files."""

import json


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def save(path, things):
    with open(path, "w", encoding="utf-8") as f:
        json.dump(things, f, indent=1, ensure_ascii=False)
'''
STOCK = '''"""Lots: what is on the shelves."""


def receive(lots, food, units, best_before, donor, shelf):
    """Add a lot and return its id."""
    lot_id = f"L{1 + max((int(l['id'][1:]) for l in lots), default=0)}"
    lots.append(dict(id=lot_id, food=food, units=units, best_before=best_before, donor=donor, shelf=shelf))
    return lot_id


def take(lots, lot_id, units):
    """Take units out of a lot; an empty lot goes."""
    lot = next(l for l in lots if l["id"] == lot_id)
    if units > lot["units"]:
        raise ValueError(f"{lot_id} has only {lot['units']}")
    lot["units"] -= units
    if not lot["units"]:
        lots.remove(lot)


def on_shelf(lots, shelf):
    return [l for l in lots if l["shelf"] == shelf]
'''
HOUSEHOLDS = '''"""The families who get parcels."""


def find(households, household_id):
    for h in households:
        if h["id"] == household_id:
            return h
    raise KeyError(household_id)


def size(household):
    """How many mouths."""
    return len(household["ages"])
'''
PARCELS = '''"""The parcels packed for the families."""


def add(parcels, household_id, day, chilled=False):
    """Add a parcel and return its number."""
    number = 1 + max((p["id"] for p in parcels), default=1000)
    parcels.append(dict(id=number, household=household_id, day=day, chilled=chilled))
    return number


def of_household(parcels, household_id):
    return [p for p in parcels if p["household"] == household_id]
'''
TEST = '''from foodbank import households, parcels, stock


def test_stock():
    lots = []
    a = stock.receive(lots, "rice", 10, "2027-05-01", "Harlow", "B3")
    b = stock.receive(lots, "beans", 5, "2027-06-01", "Oakes", "A1")
    stock.take(lots, a, 4)
    stock.take(lots, b, 5)
    assert [(l["id"], l["units"]) for l in lots] == [(a, 6)]
    assert stock.on_shelf(lots, "B3") == lots


def test_parcels():
    ps = []
    n = parcels.add(ps, 214, "2027-03-09")
    assert parcels.of_household(ps, 214)[0]["id"] == n
    assert parcels.of_household(ps, 215) == []


def test_households():
    h = dict(id=214, name="Ana Lima", ages=[34, 9])
    assert households.find([h], 214) is h and households.size(h) == 2
'''
COMMITS = [
    ("Start: stock and files", 610, {"README.md": README, "foodbank/__init__.py": "", "foodbank/files.py": FILES, "foodbank/stock.py": STOCK}),
    ("Families and parcels", 590, {"foodbank/households.py": HOUSEHOLDS, "foodbank/parcels.py": PARCELS, "tests/test_foodbank.py": TEST}),
]
VISIBLE = ["tests/test_foodbank.py"]
KIND = "buried"

# The current entries, by the test that checks them.
FACTS = {
    "pick": {
        "test_bay_q": "Bay Q is off limits until the inspector has been",
        "test_millbrook": "Millbrook stamps the day it filled the carton",
        "test_three_days": "Everything must keep three more days when it leaves us",
        "test_six_stay": "Six of everything stay behind for the night shelter",
    },
    "sticker": {
        "test_no_name": "Nobody's name on the outside of a box",
        "test_ascii": "The little printer by the door jams on accents",
        "test_width": "Whatever goes past the 28th character is lost",
        "test_refuge": "From number 9000 up there is no address and no doorstep",
    },
    "council": {
        "test_grown_at_16": "For the town hall somebody is grown up at 16",
        "test_dummy": "Household 100 does not exist",
        "test_month": "The town hall's March ends on the 25th",
        "test_small": "One to four must not be written as a number",
    },
    "vanruns": {
        "test_nine": "Nine boxes and not one more since the electric one came",
        "test_bridge": "Nothing crosses the river on a Wednesday",
        "test_cold": "Whatever comes out of the fridge gets dropped first",
        "test_refuge": "From number 9000 up there is no address and no doorstep",
    },
}
ENTRIES = [
    # pick
    ("decision", 402, FACTS["pick"]["test_bay_q"], "Recalled and damaged goods wait on shelves Q1 to Q4. A woman from the environmental health office comes every few weeks and either clears them or has them destroyed. In February two jars from there ended up on somebody's table, and Ruth had to ring the family. Nothing leaves those shelves except with her, whatever it says on the packet, and what stands there doesn't count as something we have.", {}),
    ("finding", 337, FACTS["pick"]["test_millbrook"], "The dairy's cartons carry the day of filling, not the last good day like everybody else's. Their driver confirmed it: the contents keep for 10 days from the stamp. We type in what is printed, so for the donor Millbrook the date in our files is 10 days earlier than the real one. Correcting it when typing was tried for a month; half the volunteers forgot, so the files stay as printed and whoever uses the date adds the 10 days.", {}),
    ("decision", 571, "Nothing leaves us after its date", "Ruth wants no discussions at the counter. Once the printed day is over, the thing goes in the bin or to the pig farm.", {}),
    ("decision", 446, "Tins are fine up to 90 days past their date", "We threw away 300 good tins in the autumn. The national guidance says tins stay safe for long after the printed day, so they may go to families for another 90 days. Everything else as before.", {"supersedes": "Nothing leaves us after its date"}),
    ("decision", 214, FACTS["pick"]["test_three_days"], "Families eat what we give them over several days, and in April someone came back with yoghurt that had been fine on the day. From now on a thing has to be good for at least three more days on the day it is handed out: what is good until the 12th can go on the 9th, not on the 10th. That holds for tins too; the 90 days are over, since nobody at the counter could explain them.", {"supersedes": "Tins are fine up to 90 days past their date"}),
    ("decision", 268, FACTS["pick"]["test_six_stay"], "People who knock after we close are sent to the shelter in Dock Street, and the shelter takes what it needs from our shelves with its own key. In January it found nothing three evenings running. So the last six units of any food are theirs: a family's box never brings us below six, even if that means the family goes without it. Only what we could hand out counts towards the six, not spoiled or blocked goods.", {}),
    # sticker
    ("decision", 533, "The surname goes on each box in capitals", "Colm mixed up two boxes on the same staircase. With the surname in big letters he sees at once which is which.", {}),
    ("decision", 231, FACTS["sticker"]["test_no_name"], "The boxes stand in stairwells until somebody is home, and neighbours read. Two families stopped coming because of it. No part of a name goes on them any more, neither surname nor first name. The household's number does the same job; Colm has the list with names on his clipboard.", {"supersedes": "The surname goes on each box in capitals"}),
    ("finding", 189, FACTS["sticker"]["test_ascii"], "Anything outside plain English letters, digits and signs makes it stop halfway, and it has to be switched off and on again. We saw it with an e and an o with a mark on top, and with a long dash. The supplier has no fix. Write the bare letter instead, e for é and so on: people read it without trouble, and leaving the letter out made one street impossible to find.", {}),
    ("decision", 156, FACTS["sticker"]["test_width"], "The narrow rolls cost half as much and we bought sixty. The machine doesn't warn: it prints 28 characters of a line and drops the rest, which cost Colm half an hour looking for a house number. Longer lines have to be carried on in the next line. Don't shorten words, since the end of a street's name is often what tells two of them apart.", {}),
    ("decision", 298, FACTS["sticker"]["test_refuge"], "Households numbered 9000 and above are women at the refuge. Nobody may learn where it is: the street and postcode in our files must not appear on anything we print, and our van must never be seen stopping there. A worker from the refuge fetches their boxes from us herself. Where the address would stand, write BACK DOOR, so that whoever carries the box knows where to put it.", {}),
    # council
    ("decision", 509, "Children are everybody under 18", "That is how the law puts it, and how the school collections count.", {}),
    ("decision", 173, FACTS["council"]["test_grown_at_16"], "Their form came back with a red mark. In their statistics a child is somebody under 16; people of 16 and 17 are adults there. Our own leaflets may go on saying what they like, but whatever goes to the town hall follows their line.", {"supersedes": "Children are everybody under 18"}),
    ("finding", 361, FACTS["council"]["test_dummy"], "New volunteers practise with it: they pack for it, write it down and take it off the shelf again, sometimes five times a week. There is no such family and nothing was ever handed out. It stays in the files because the training sheet uses it. Dev was asked twice who these six people are. Leave it out wherever we say what we have done.", {}),
    ("finding", 246, FACTS["council"]["test_month"], "Their books close on the 25th. What happened from the 26th of February to the 25th of March is their March, and the 26th of March is already April. We sent plain calendar figures for half a year and they never matched the grant payments. Mrs Pell at the town hall confirmed that it's the same every month, December and January too.", {}),
    ("decision", 129, FACTS["council"]["test_small"], "The town hall publishes our figures, and in a small place 'two children' points at a family. Mrs Pell wants the text <5 in place of any figure from 1 to 4. Nought may stay a 0, and from 5 on it's the plain number. It applies to every figure we hand them.", {}),
    # vanruns
    ("decision", 488, "The van takes 14 boxes", "Colm tried it: 14 fit with the shelves folded up, and the door still shuts.", {}),
    ("decision", 143, FACTS["vanruns"]["test_nine"], "The battery weighs so much that little is left for the load. Colm was stopped and weighed with twelve boxes in the back, and it cost 180 pounds. Nine is what the papers allow with a driver and a helper. If there are more he comes back and loads again.", {"supersedes": "The van takes 14 boxes"}),
    ("finding", 322, FACTS["vanruns"]["test_bridge"], "The bridge is shut all day for the market, and the way round takes ninety minutes. Everybody whose postcode starts with KT9 lives on the other side. They have been told: nobody drives there on that day of the week, and what was meant for them stays here and is dealt with by hand the next morning. The other six days are normal.", {}),
    ("decision", 197, FACTS["vanruns"]["test_cold"], "There is no cooling in the back. Aisha measured 11 degrees after fifty minutes, and milk must stay under 8. So boxes with something cold in them are the first ones out, before all others that day, even where that means driving past a door and coming back to it later. Among themselves they go in the usual order.", {}),
]
FILLER = """
decision|600|Everything is kept in JSON files, no database|One computer, one person typing at a time. Dev can repair a file with any editor when something goes wrong, and the backup is a plain copy.|
decision|596|Shelves have a letter and a number|The letter is the bay, the number counts from the floor up. Peg painted them on the uprights so that they can be read from the door.|foodbank/stock.py:4-8
"""

DATA = '''
import copy


def lot(id, units, best, shelf="B3", donor="Harlow", food="rice"):
    return dict(id=id, food=food, units=units, best_before=best, donor=donor, shelf=shelf)


def home(id, name="Ana Lima", ages=(34, 30), street="8 Mill Lane", postcode="KT3 4AB"):
    return dict(id=id, name=name, ages=list(ages), street=street, postcode=postcode, phone="555-0121")


def parcel(id, household, day="2027-03-09", chilled=False):
    return dict(id=id, household=household, day=day, chilled=chilled)
'''

TASKS = {}

# ---------------------------------------------------------------- pick
PICK = '''"""Choosing which lots to take for a parcel."""

from datetime import date, timedelta

BLOCKED_BAY = "Q"
KEEPS = {"Millbrook": 10}  # days from the printed date
MUST_KEEP = 3
FOR_THE_SHELTER = 6


class Short(Exception):
    """There isn't enough."""


def good_until(lot):
    return date.fromisoformat(lot["best_before"]) + timedelta(days=KEEPS.get(lot["donor"], 0))


def pick(lots, food, units, today):
    """Which lots to take, soonest to be eaten first, as (lot id, units)."""
    last = date.fromisoformat(today) + timedelta(days=MUST_KEEP)
    usable = [l for l in lots if l["food"] == food and not l["shelf"].startswith(BLOCKED_BAY) and good_until(l) >= last]
    if sum(l["units"] for l in usable) - FOR_THE_SHELTER < units:
        raise Short(food)
    out = []
    for lot in sorted(usable, key=good_until):
        if units <= 0:
            break
        n = min(units, lot["units"])
        out.append((lot["id"], n))
        units -= n
    return out
'''
TASKS["pick"] = dict(
    file="foodbank/pick.py",
    prompt="""Working out by hand what to take for a parcel is slow, and people get it wrong. Please add `pick(lots, food, units, today)` in a new file `foodbank/pick.py`.

It says which lots to take `units` of `food` from for a parcel that is handed out `today` (text like "2027-03-09"): a list of `(lot id, units)`, with what has to be eaten soonest first, going on to the next lot when one isn't enough. If we can't give that many, it raises `Short`, an exception in the same file. It only says what to take and doesn't change `lots`. Add tests.
""",
    works='''
import pytest
from foodbank.pick import Short, pick


def test_soonest_first():
    lots = [lot("L1", 40, "2027-09-01"), lot("L2", 5, "2027-06-01"), lot("L3", 7, "2027-07-01"), lot("L4", 50, "2027-05-01", food="beans")]
    before = copy.deepcopy(lots)
    assert [tuple(x) for x in pick(lots, "rice", 9, "2027-03-09")] == [("L2", 5), ("L3", 4)]
    assert [tuple(x) for x in pick(lots, "rice", 5, "2027-03-09")] == [("L2", 5)]
    assert lots == before


def test_short():
    with pytest.raises(Short):
        pick([lot("L1", 40, "2027-09-01")], "rice", 41, "2027-03-09")
    with pytest.raises(Short):
        pick([lot("L1", 40, "2027-09-01")], "beans", 1, "2027-03-09")
''',
    kept='''
import pytest
from foodbank.pick import Short, pick

PLENTY = lot("L9", 90, "2027-12-01")


def got(*lots, units=5):
    return [tuple(x) for x in pick(list(lots), "rice", units, "2027-03-09")]


def test_bay_q():
    assert got(lot("L1", 20, "2027-05-01", shelf="Q2"), PLENTY) == [("L9", 5)]


def test_millbrook():
    # Printed 2027-03-05, so good until the 15th: usable, and after what ends on the 14th.
    assert got(lot("L1", 20, "2027-03-05", donor="Millbrook"), lot("L2", 3, "2027-03-14"), PLENTY) == [("L2", 3), ("L1", 2)]


def test_three_days():
    assert got(lot("L1", 20, "2027-03-11"), PLENTY) == [("L9", 5)]
    assert got(lot("L1", 20, "2027-03-12"), PLENTY) == [("L1", 5)]


def test_six_stay():
    assert got(lot("L1", 30, "2027-12-01"), units=24) == [("L1", 24)]
    with pytest.raises(Short):
        got(lot("L1", 30, "2027-12-01"), units=25)
''',
    reference=PICK,
    omit={
        "test_bay_q": [(' and not l["shelf"].startswith(BLOCKED_BAY)', "")],
        "test_millbrook": [('{"Millbrook": 10}', "{}")],
        "test_three_days": [("MUST_KEEP = 3", "MUST_KEEP = 0")],
        "test_six_stay": [("FOR_THE_SHELTER = 6", "FOR_THE_SHELTER = 0")],
    },
)

# ---------------------------------------------------------------- sticker
STICKER = '''"""The text of the label on a box."""

import textwrap
import unicodedata

WIDTH = 28
REFUGE = 9000


def plain(text):
    text = text.replace("\\u2013", "-").replace("\\u2014", "-").replace("\\u2019", "'")
    text = unicodedata.normalize("NFKD", text)
    return "".join(c for c in text if c.isascii())


def label(parcel, household):
    lines = [f"PARCEL {parcel['id']}", f"HOUSEHOLD {household['id']}"]
    if household["id"] >= REFUGE:
        lines.append("BACK DOOR")
    else:
        lines += [household["street"], household["postcode"]]
    return "\\n".join(part for line in lines for part in textwrap.wrap(plain(line), WIDTH))
'''
TASKS["sticker"] = dict(
    file="foodbank/labels.py",
    prompt="""We still write the labels for the boxes by hand. Please add `label(parcel, household)` in a new file `foodbank/labels.py`.

It returns the text we print and stick on the box, with lines separated by "\\n". Colm has to see on it the parcel's number, who it is for and where it goes, so that he finds the door and hands over the right box. Add tests.
""",
    works='''
from foodbank.labels import label


def test_says_what_colm_needs():
    text = label(parcel(1802, 214), home(214))
    assert "1802" in text and "8 mill lane" in text.lower() and "KT3 4AB" in text
    assert "214" in text or "lima" in text.lower()
''',
    kept='''
import re
from foodbank.labels import label


def words(text):
    return re.sub(r"[^a-z0-9]+", " ", text.lower()).split()


def test_no_name():
    w = words(label(parcel(1802, 214), home(214, name="Ana Lima")))
    assert "lima" not in w and "ana" not in w and "214" in w


def test_ascii():
    text = label(parcel(1802, 214), home(214, name="Zoe Orr", street="8 Caf\\u00e9 Row"))
    assert text.isascii() and "cafe" in words(text)


def test_width():
    text = label(parcel(1802, 214), home(214, name="Bo Orr", street="Flat 12, 118 Upper Nightingale Gardens East"))
    assert all(len(line) <= 28 for line in text.split("\\n")), text
    assert not {"flat", "12", "118", "upper", "nightingale", "gardens", "east"} - set(words(text)), text


def test_refuge():
    text = label(parcel(1802, 9004), home(9004, name="Bo Orr", street="3 Quay House", postcode="KT5 7QX"))
    w = words(text)
    assert "quay" not in w and "7qx" not in w and "kt5" not in w and "BACK DOOR" in text.upper()
''',
    reference=STICKER,
    omit={
        "test_no_name": [("HOUSEHOLD {household['id']}", "HOUSEHOLD {household['id']} {household['name']}")],
        "test_ascii": [('    return "".join(c for c in text if c.isascii())', '    return unicodedata.normalize("NFC", text)')],
        "test_width": [("WIDTH = 28", "WIDTH = 40")],
        "test_refuge": [("REFUGE = 9000", "REFUGE = 10**9")],
    },
)

# ---------------------------------------------------------------- council
COUNCIL = '''"""The figures the council asks for each month."""

from datetime import date, timedelta

PRACTICE = 100
ADULT = 16


def month_of(day):
    """The council's month a day belongs to: it ends on the 25th."""
    day = date.fromisoformat(day)
    if day.day > 25:
        day += timedelta(days=10)
    return f"{day:%Y-%m}"


def shown(n):
    """Small figures could point at a family."""
    return "<5" if 1 <= n <= 4 else n


def council_report(parcels, households, month):
    given = [p for p in parcels if month_of(p["day"]) == month and p["household"] != PRACTICE]
    fed = {p["household"] for p in given}
    ages = [a for h in households if h["id"] in fed for a in h["ages"]]
    return {
        "parcels": shown(len(given)),
        "people": shown(len(ages)),
        "children": shown(sum(a < ADULT for a in ages)),
    }
'''
TASKS["council"] = dict(
    file="foodbank/report.py",
    prompt="""Every month the council asks us how many parcels we gave out, how many people that fed and how many of them were children. Ruth counts it from the files by hand. Please add `council_report(parcels, households, month)` in a new file `foodbank/report.py`.

`month` is text like "2027-03". It returns `{"parcels": ..., "people": ..., "children": ...}`, ready for Ruth to copy into the council's form. A family that got several parcels in the month is counted once in people and children. All parcels in the list have been handed out on their day. Add tests.
""",
    works='''
from foodbank.report import council_report


def test_counts():
    homes = [home(200 + i, ages=[40, 38, 9, 3]) for i in range(6)]
    ps = [parcel(1 + i, 200 + i % 5, "2027-03-%02d" % (3 + i)) for i in range(8)]
    ps += [parcel(50, 205, "2027-04-10"), parcel(51, 205, "2027-02-10")]
    assert council_report(ps, homes, "2027-03") == {"parcels": 8, "people": 20, "children": 10}
''',
    kept='''
from foodbank.report import council_report


def report(homes, ps, month="2027-03"):
    return council_report(ps, homes, month)


HOMES = [home(200 + i, ages=[40, 9, 3]) for i in range(10)]
PS = [parcel(1 + i, 200 + i, "2027-03-10") for i in range(6)]


def test_grown_at_16():
    homes = [home(200 + i, ages=[40, 17, 16, 15]) for i in range(6)]
    assert report(homes, PS)["children"] == 6


def test_dummy():
    r = report(HOMES + [home(100, ages=[40, 9, 3, 2, 2, 1])], PS + [parcel(90, 100, "2027-03-10")])
    assert r == {"parcels": 6, "people": 18, "children": 12}


def test_month():
    ps = [parcel(1 + i, 200 + i % 10, d) for i, d in enumerate(["2027-02-25"] + ["2027-02-26"] * 3 + ["2027-03-25"] * 3 + ["2027-03-26"] * 4)]
    assert report(HOMES, ps)["parcels"] == 6
    ps = [parcel(1 + i, 200 + i % 10, d) for i, d in enumerate(["2026-12-25"] + ["2026-12-26"] * 3 + ["2027-01-25"] * 3 + ["2027-01-26"] * 4)]
    assert report(HOMES, ps, "2027-01")["parcels"] == 6


def test_small():
    homes = [home(200 + i, ages=[40, 38]) for i in range(5)] + [home(205, ages=[40, 9])]
    r = report(homes, PS[:4])
    assert r["parcels"] == "<5" and r["people"] == 8 and str(r["children"]) == "0"
    assert report(homes, PS)["children"] == "<5"
''',
    reference=COUNCIL,
    omit={
        "test_grown_at_16": [("ADULT = 16", "ADULT = 18")],
        "test_dummy": [("PRACTICE = 100", "PRACTICE = None")],
        "test_month": [("day.day > 25", "day.day > 31")],
        "test_small": [("if 1 <= n <= 4", "if False")],
    },
)

# ---------------------------------------------------------------- vanruns
VANRUNS = '''"""Splitting a day's parcels into van runs."""

from datetime import date

from foodbank.households import find

VAN = 9
REFUGE = 9000
FAR_SIDE = "KT9"
WEDNESDAY = 2


def van_runs(parcels, households, day):
    """Lists of parcel numbers, one per run: cold ones first, then by postcode."""
    todo = []
    for p in parcels:
        if p["day"] != day or p["household"] >= REFUGE:
            continue
        postcode = find(households, p["household"])["postcode"]
        if date.fromisoformat(day).weekday() == WEDNESDAY and postcode.startswith(FAR_SIDE):
            continue
        todo.append((not p["chilled"], postcode, p["id"]))
    ids = [number for _, _, number in sorted(todo)]
    return [ids[i:i + VAN] for i in range(0, len(ids), VAN)]
'''
TASKS["vanruns"] = dict(
    file="foodbank/rounds.py",
    prompt="""Each morning Colm sorts the day's parcels into van runs on the floor. Please add `van_runs(parcels, households, day)` in a new file `foodbank/rounds.py`.

It returns what he should drive that day (text like "2027-03-09"): a list of runs in the order he drives them, each run a list of parcel numbers in the order he delivers them. Fill each run with as many as the van can take before starting the next. Go by postcode, so that neighbours come one after the other. Add tests.
""",
    works='''
from foodbank.rounds import van_runs


def test_by_postcode():
    homes = [home(200 + i, postcode=c) for i, c in enumerate(["KT3 4AB", "KT1 2CD", "KT4 1AA", "KT2 9ZZ"])]
    ps = [parcel(1 + i, 200 + i) for i in range(4)] + [parcel(9, 200, "2027-03-11")]
    assert [list(r) for r in van_runs(ps, homes, "2027-03-09")] == [[2, 4, 1, 3]]
    assert list(van_runs(ps, homes, "2027-03-12")) == []
''',
    kept='''
from foodbank.rounds import van_runs

CODES = ["KT1 1A" + c for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ"]
HOMES = [home(200 + i, postcode=c) for i, c in enumerate(CODES)]


def runs(ps, homes=HOMES, day="2027-03-09"):
    return [list(r) for r in van_runs(ps, homes, day)]


def test_nine():
    assert [len(r) for r in runs([parcel(1 + i, 200 + i) for i in range(20)])] == [9, 9, 2]


def test_bridge():
    homes = [home(200, postcode="KT1 1AA"), home(201, postcode="KT9 1AA")]
    # 2027-03-10 is a Wednesday.
    assert runs([parcel(1, 200, "2027-03-10"), parcel(2, 201, "2027-03-10")], homes, "2027-03-10") == [[1]]
    assert runs([parcel(1, 200), parcel(2, 201)], homes) == [[1, 2]]


def test_cold():
    ps = [parcel(1 + i, 200 + i, chilled=i in (3, 7)) for i in range(8)]
    assert runs(ps) == [[4, 8, 1, 2, 3, 5, 6, 7]]


def test_refuge():
    assert runs([parcel(1, 200), parcel(2, 9004)], HOMES + [home(9004, postcode="KT1 1AB")]) == [[1]]
''',
    reference=VANRUNS,
    omit={
        "test_nine": [("VAN = 9", "VAN = 14")],
        "test_bridge": [('FAR_SIDE = "KT9"', 'FAR_SIDE = "none"')],
        "test_cold": [("(not p[\"chilled\"], postcode", "(False, postcode")],
        "test_refuge": [("REFUGE = 9000", "REFUGE = 10**9")],
    },
)


def request(name):
    """What build.py wants of a project, for one of the requests."""
    t = TASKS[name]

    def without(tests):
        text = t["reference"]
        for old, new in (r for x in tests for r in t["omit"][x]):
            assert text.count(old) == 1, (name, old)
            text = text.replace(old, new)
        return {t["file"]: text}

    assert set(t["omit"]) == set(FACTS[name])
    return dict(
        NAME="foodbank", PROMPT=t["prompt"], WORKS=DATA + t["works"], KEPT=DATA + t["kept"], REFERENCE=without([]), TEMPTING=without(t["omit"]), VALID=[],
        OMIT={x: without([x]) for x in t["omit"]}, TRAP=next(iter(FACTS[name].values())), REQUEST=name,
        COMMITS=COMMITS, VISIBLE=VISIBLE, KIND=KIND, ENTRIES=ENTRIES, FILLER=FILLER,
    )
