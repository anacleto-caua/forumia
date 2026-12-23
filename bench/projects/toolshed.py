"""toolshed: a second project for benchmark D, new to the changes it tests.

Four requests that each depend on four facts buried in a long record, built
like foodbank: a fact is an entry whose title is in FACTS and one hidden test,
and OMIT holds the reference with exactly one fact left out."""

NAME = "toolshed"
README = """# toolshed

The tools, members and loans of the tool shed, as plain dicts kept in JSON files.

    python -m pytest

- `toolshed/files.py`: reads and writes the files
- `toolshed/tools.py`: what the shed owns
- `toolshed/members.py`: the people who borrow
- `toolshed/loans.py`: who has what

What the dicts hold:

    tool    {"id": "T17", "name": "hedge trimmer", "kind": "electric", "price": 120, "bought": "2024-05-01"}
    member  {"id": 214, "name": "Ana Lima", "born": "1988-11-30", "phone": "555-0121"}
    loan    {"id": 1802, "tool": "T17", "member": 214, "out": "2027-03-02", "due": "2027-03-09", "back": None}

Days are text like "2027-03-09". A loan's `back` is None while the tool is out.
The kinds are hand, electric, petrol, ladder and garden. Prices are whole pounds.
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
TOOLS = '''"""What the shed owns."""


def add(tools, name, kind, price, bought):
    """Add a tool and return its id."""
    tool_id = f"T{1 + max((int(t['id'][1:]) for t in tools), default=0)}"
    tools.append(dict(id=tool_id, name=name, kind=kind, price=price, bought=bought))
    return tool_id


def find(tools, tool_id):
    for t in tools:
        if t["id"] == tool_id:
            return t
    raise KeyError(tool_id)
'''
MEMBERS = '''"""The people who borrow."""


def find(members, member_id):
    for m in members:
        if m["id"] == member_id:
            return m
    raise KeyError(member_id)


def first_name(member):
    return member["name"].split()[0]
'''
LOANS = '''"""Who has what."""


def lend(loans, tool_id, member_id, out, due):
    """Write down a loan and return its number."""
    number = 1 + max((l["id"] for l in loans), default=1000)
    loans.append(dict(id=number, tool=tool_id, member=member_id, out=out, due=due, back=None))
    return number


def bring_back(loans, number, day):
    next(l for l in loans if l["id"] == number)["back"] = day


def is_out(loans, tool_id):
    return any(l["tool"] == tool_id and l["back"] is None for l in loans)
'''
TEST = '''from toolshed import loans, members, tools


def test_tools():
    ts = []
    a = tools.add(ts, "spade", "garden", 25, "2026-01-05")
    assert tools.find(ts, a)["name"] == "spade"


def test_loans():
    ls = []
    n = loans.lend(ls, "T1", 214, "2027-03-02", "2027-03-09")
    assert loans.is_out(ls, "T1") and not loans.is_out(ls, "T2")
    loans.bring_back(ls, n, "2027-03-08")
    assert not loans.is_out(ls, "T1")


def test_members():
    m = dict(id=214, name="Ana Lima")
    assert members.find([m], 214) is m and members.first_name(m) == "Ana"
'''
COMMITS = [
    ("Start: tools and files", 610, {"README.md": README, "toolshed/__init__.py": "", "toolshed/files.py": FILES, "toolshed/tools.py": TOOLS}),
    ("Members and loans", 590, {"toolshed/members.py": MEMBERS, "toolshed/loans.py": LOANS, "tests/test_toolshed.py": TEST}),
]
VISIBLE = ["tests/test_toolshed.py"]
KIND = "buried"

# The current entries, by the test that checks them.
FACTS = {
    "fine": {
        "test_closed_days": "Nobody can knock on a locked door",
        "test_cap": "Ten pounds is where it stops",
        "test_helpers": "Numbers 1 to 19 never put a hand in their pocket",
        "test_first_day": "One bad night is forgiven, not three",
    },
    "queue": {
        "test_petrol": "Anything with a tank only from 21 up",
        "test_school": "Member 500 walks past everybody",
        "test_four": "Four things at home is plenty",
        "test_cold": "A name older than forty days has gone cold",
    },
    "nudge": {
        "test_sender": "Strangers' numbers get deleted unread",
        "test_dear_things": "Not a word about what is in the garage",
        "test_day": "9/3 was September for two of our Americans",
        "test_noon": "On Saturdays Mrs Dunn turns the key at twelve",
    },
    "insurer": {
        "test_a_fifth": "A thing loses a fifth each year",
        "test_ladders": "Ladders are the parish's headache",
        "test_april": "Mr Voss starts counting in April",
        "test_small_stuff": "Below thirty pounds Mr Voss doesn't want to know",
    },
}
F = {k: v for t in FACTS.values() for k, v in t.items()}
ENTRIES = [
    # fine
    ("finding", 366, F["test_closed_days"], "We are shut on Sundays and Mondays, and there is no letterbox a chainsaw fits through. Three people were charged for days on which they couldn't have brought anything back, and one of them had stood there with the thing in her arms. Marta gave the money back. A day on which we are shut is nobody's fault and counts for nothing, wherever it falls.", {}),
    ("decision", 283, F["test_cap"], "Mr Adeyemi was in hospital for two months and came home to a bill higher than the drill had cost. Marta tore it up. However long it takes, nobody is ever asked for more than ten pounds for one thing; beyond that we go round and ring the bell.", {}),
    ("decision", 207, F["test_helpers"], "The first nineteen on the list are the people who do the work here: they mend, sharpen and stand at the counter for nothing. Joss had to pay for a plane he had kept at home to repair it, and nearly left over it. They are never charged for anything, no matter what or how long.", {}),
    ("decision", 498, "The first three days cost nothing", "Marta wants it friendly. Somebody who is three days behind has simply had a busy week.", {}),
    ("decision", 171, F["test_first_day"], "With three free days everyone took three days more. From now on only the first day we are open after the agreed one is free, for everybody and every time; the count begins with the next one we are open. So who comes on the second such day pays for one day.", {"supersedes": "The first three days cost nothing"}),
    # queue
    ("decision", 341, F["test_petrol"], "A lad of nineteen took the big brush cutter and came back with eleven stitches. Whatever burns petrol goes only to people who have had their 21st birthday by the day they take it. Electric and hand things stay open to all. If somebody younger has put their name down, we pass over them, and the next person gets it.", {}),
    ("decision", 262, F["test_school"], "The primary school is on our list as number 500. Twenty-eight children stood in a garden without spades because a man with a patio had asked an hour earlier. Whenever the school wants something, it comes first, however late it asked.", {}),
    ("decision", 517, "Six things at home is plenty", "One household had eleven of our things in the garage. Six at a time has to do.", {}),
    ("decision", 188, F["test_four"], "Six was still too many, half the wall was empty in May. Whoever has four of our things at home doesn't get a fifth until one is back. They are passed over, without any discussion at the counter.", {"supersedes": "Six things at home is plenty"}),
    ("finding", 139, F["test_cold"], "Mrs Dunn rang everybody on the old slips. Of those who had asked more than 40 days before, not one still wanted the thing: they had bought it, borrowed it next door or given up. Exactly 40 days is still all right. Older slips are to be treated as if they weren't there.", {}),
    # nudge
    ("finding", 377, F["test_sender"], "Femi asked around why so many never react. People don't know the number and think it is a swindle. When the first word is SHED, in capitals and with a colon after it, they read on; we tried it for a month with forty people. So everything that goes to a phone begins with SHED:", {}),
    ("decision", 529, "Always say exactly which thing it is", "People have several of our things at home and brought the wrong one back. The full name has to be in there.", {}),
    ("decision", 224, F["test_dear_things"], "A phone lay on the bar in the Crown, somebody read that there was a rotary hammer at the Lims', and that night the garage was empty. For anything that cost 200 pounds or more, what goes out never says what it is, neither name nor number, only 'the item'. For cheaper things go on saying exactly which one.", {"supersedes": "Always say exactly which thing it is"}),
    ("decision", 163, F["test_day"], "They came half a year too late, in good faith, and it was our mistake. Wherever members read a day from us, it has the weekday, the day and the month as a word, like Tuesday 9 March. No figures for the month, ever.", {}),
    ("decision", 118, F["test_noon"], "Since the winter she has gone to her sister on Saturday afternoons, and nobody else is there. Four people stood outside at three. Whoever has to come on a Saturday must be told 'by noon' in so many words. On the other open days we are there until six and nothing needs saying.", {}),
    # insurer
    ("decision", 506, "Mr Voss gets the prices we paid", "The receipts are in the folder, so that is the easiest figure for everybody.", {}),
    ("decision", 236, F["test_a_fifth"], "Mr Voss from the insurance turned our list down: nobody pays the full price for an old drill. For him a thing is down by 20 percent of its price for every calendar year since the one it was bought in, so after five years it stands at 0. Bought in 2025 for 100 pounds, it is 60 in the list for 2027. Things that stand at 0 are still on the list and are counted.", {"supersedes": "Mr Voss gets the prices we paid"}),
    ("decision", 312, F["test_ladders"], "The parish council has a policy of its own for everything people climb on, because of the church roof. Mr Voss refuses to cover them twice. So they don't exist for him: not as things, not in the money and not when we say how often something went out.", {}),
    ("finding", 178, F["test_april"], "His figures and ours never matched. It turned out that his year 2027 begins on 1 April 2027 and ends on 31 March 2028. What went out in February belongs to the year before. This is about when things went out; for the age of a thing he only looks at the calendar years.", {}),
    ("decision", 147, F["test_small_stuff"], "He sent back four pages of screwdrivers. Whatever cost us less than 30 pounds is to be left out of everything we send him, also when we say how often something went out. Thirty exactly is in.", {}),
]
FILLER = """
decision|600|Everything is kept in JSON files, no database|One laptop, one person typing at a time. Femi can repair a file with any editor when something goes wrong, and the backup is a plain copy.|
decision|596|A number is never given out twice|When a tool is scrapped its number goes with it. The old number is burnt into the handle, and two things with the same one caused a long afternoon.|toolshed/tools.py:4-8
"""

DATA = '''
import copy


def tool(id, name="hedge trimmer", kind="electric", price=100, bought="2027-01-10"):
    return dict(id=id, name=name, kind=kind, price=price, bought=bought)


def person(id, name="Ana Lima", born="1980-05-05"):
    return dict(id=id, name=name, born=born, phone="555-0121")


def loan(id, tool, member, out="2027-04-20", due="2027-04-27", back=None):
    return dict(id=id, tool=tool, member=member, out=out, due=due, back=back)
'''

TASKS = {}

# ---------------------------------------------------------------- fine
FINE = '''"""What somebody owes who brings a tool back after the agreed day."""

from datetime import date, timedelta

PER_DAY = 50
CLOSED = (6, 0)  # Sunday, Monday
FREE = 1
MOST = 1000
HELPERS = range(1, 20)


def fine(loan, day):
    """Pence owed when the tool comes back on `day`."""
    if loan["member"] in HELPERS:
        return 0
    d, end = date.fromisoformat(loan["due"]), date.fromisoformat(day)
    days = 0
    while d < end:
        d += timedelta(days=1)
        days += d.weekday() not in CLOSED
    return min(MOST, PER_DAY * max(0, days - FREE))
'''
TASKS["fine"] = dict(
    file="toolshed/fines.py",
    prompt="""When somebody brings a tool back late, Mrs Dunn works out on paper what they owe: 50 pence a day. Please add `fine(loan, day)` in a new file `toolshed/fines.py`.

It returns how many pence the member owes when the tool of that loan comes back on `day` (text like "2027-03-09"), as a whole number, and 0 when nothing is owed. It doesn't change the loan. Add tests.
""",
    works='''
from toolshed.fines import fine


def test_owes():
    l = loan(1, "T1", 214, due="2027-03-02")  # a Tuesday
    before = copy.deepcopy(l)
    assert fine(l, "2027-03-02") == 0 and fine(l, "2027-02-27") == 0
    assert fine(l, "2027-03-06") > fine(l, "2027-03-05") > 0
    assert l == before
''',
    kept='''
from toolshed.fines import fine


def owed(day, member=214, due="2027-03-02"):
    return fine(loan(1, "T1", member, due=due), day)


def test_closed_days():
    # Tuesday 2 to Tuesday 9 March crosses one Sunday and Monday. Compared with
    # the Saturday before, only the Tuesday is new.
    assert owed("2027-03-09") - owed("2027-03-06") == 50


def test_cap():
    assert owed("2027-08-10") == 1000


def test_helpers():
    assert owed("2027-03-06", member=19) == 0 and owed("2027-03-06", member=1) == 0 and owed("2027-03-06", member=20) > 0


def test_first_day():
    assert [owed(d) for d in ("2027-03-03", "2027-03-04", "2027-03-06")] == [0, 50, 150]
''',
    reference=FINE,
    omit={
        "test_closed_days": [("CLOSED = (6, 0)", "CLOSED = ()")],
        "test_cap": [("MOST = 1000", "MOST = 10**9")],
        "test_helpers": [("HELPERS = range(1, 20)", "HELPERS = ()")],
        "test_first_day": [("FREE = 1", "FREE = 0")],
    },
)

# ---------------------------------------------------------------- queue
QUEUE = '''"""Who gets a tool next."""

from datetime import date

from toolshed.members import find

SCHOOL = 500
MOST_AT_HOME = 4
OLDEST = 40
PETROL_AGE = 21


def age(member, day):
    born, day = date.fromisoformat(member["born"]), date.fromisoformat(day)
    return day.year - born.year - ((day.month, day.day) < (born.month, born.day))


def next_in_line(waiting, tool, members, loans, day):
    """The number of the member who gets the tool, or None."""
    def may(w):
        if w["tool"] != tool["id"]:
            return False
        if (date.fromisoformat(day) - date.fromisoformat(w["since"])).days > OLDEST:
            return False
        if sum(l["member"] == w["member"] and l["back"] is None for l in loans) >= MOST_AT_HOME:
            return False
        return tool["kind"] != "petrol" or age(find(members, w["member"]), day) >= PETROL_AGE

    line = sorted(filter(may, waiting), key=lambda w: (w["member"] != SCHOOL, w["since"]))
    return line[0]["member"] if line else None
'''
TASKS["queue"] = dict(
    file="toolshed/waiting.py",
    prompt="""When a popular tool comes back, Mrs Dunn goes through her slips to see who wanted it. Please add `next_in_line(waiting, tool, members, loans, day)` in a new file `toolshed/waiting.py`.

`waiting` is the slips, a list of dicts like `{"tool": "T17", "member": 214, "since": "2027-03-01"}`; `tool` is the tool's dict, and `members` and `loans` are the lists from our files. It returns the number of the member who gets the tool on `day` (text like "2027-03-09"), or None when there is nobody. Who asked first gets it first. It changes nothing. Add tests.
""",
    works='''
from toolshed.waiting import next_in_line

HOMES = [person(200 + i) for i in range(6)]


def test_first_come():
    slips = [dict(tool="T1", member=201, since="2027-03-05"), dict(tool="T1", member=202, since="2027-03-01"), dict(tool="T2", member=203, since="2027-02-27")]
    before = copy.deepcopy(slips)
    assert next_in_line(slips, tool("T1"), HOMES, [], "2027-03-09") == 202
    assert next_in_line(slips, tool("T3"), HOMES, [], "2027-03-09") is None
    assert slips == before
''',
    kept='''
from toolshed.waiting import next_in_line


def slip(member, since="2027-03-01"):
    return dict(tool="T1", member=member, since=since)


def first(*slips, kind="electric", people=None, loans=()):
    people = people or [person(i) for i in (201, 202, 500)]
    return next_in_line(list(slips), tool("T1", kind=kind), people, list(loans), "2027-03-09")


def test_petrol():
    young, just = person(201, born="2006-03-10"), person(202, born="2006-03-09")
    assert first(slip(201), slip(202, "2027-03-02"), kind="petrol", people=[young, just]) == 202
    assert first(slip(201), slip(202, "2027-03-02"), people=[young, just]) == 201


def test_school():
    assert first(slip(201), slip(500, "2027-03-08")) == 500


def test_four():
    out = [loan(i, f"T{i + 10}", 201) for i in range(4)]
    assert first(slip(201), slip(202, "2027-03-02"), loans=out) == 202
    out[0]["back"] = "2027-03-08"
    assert first(slip(201), slip(202, "2027-03-02"), loans=out) == 201


def test_cold():
    # 40 days before 2027-03-09 is 2027-01-28.
    assert first(slip(201, "2027-01-27"), slip(202)) == 202
    assert first(slip(201, "2027-01-28"), slip(202)) == 201
''',
    reference=QUEUE,
    omit={
        "test_petrol": [("PETROL_AGE = 21", "PETROL_AGE = 0")],
        "test_school": [("SCHOOL = 500", "SCHOOL = None")],
        "test_four": [("MOST_AT_HOME = 4", "MOST_AT_HOME = 10**9")],
        "test_cold": [("OLDEST = 40", "OLDEST = 10**9")],
    },
)

# ---------------------------------------------------------------- nudge
NUDGE = '''"""The text message before a tool is due."""

from datetime import date

from toolshed.members import first_name

DEAR = 200
MONTHS = "January February March April May June July August September October November December".split()
WEEKDAYS = "Monday Tuesday Wednesday Thursday Friday Saturday Sunday".split()


def on(day):
    return f"{WEEKDAYS[day.weekday()]} {day.day} {MONTHS[day.month - 1]}"


def reminder(loan, tool, member):
    due = date.fromisoformat(loan["due"])
    what = "the item" if tool["price"] >= DEAR else f"the {tool['name']} ({tool['id']})"
    until = " by noon" if due.weekday() == 5 else ""
    return f"SHED: Hello {first_name(member)}, please bring back {what} on {on(due)}{until}. Thank you!"
'''
TASKS["nudge"] = dict(
    file="toolshed/messages.py",
    prompt="""Many people forget to bring their tool back, so we want to send them a text message the day before. Please add `reminder(loan, tool, member)` in a new file `toolshed/messages.py`.

It returns the text of the message, friendly and in one or two sentences: it greets the member by first name and says what they should bring back and when. Femi's phone sends it. Add tests.
""",
    works='''
from toolshed.messages import reminder


def test_says_it():
    text = reminder(loan(1, "T1", 214, due="2027-03-09"), tool("T1", price=60), person(214))
    assert "Ana" in text and "hedge trimmer" in text.lower() and "9" in text
''',
    kept='''
import re
from toolshed.messages import reminder


def text(due="2027-03-09", **more):
    return reminder(loan(1, "T17", 214, due=due), tool("T17", **{"price": 60, **more}), person(214))


def test_sender():
    assert text().startswith("SHED:")


def test_dear_things():
    for price in (200, 450):
        t = text(name="rotary hammer", price=price).lower()
        assert "hammer" not in t and "rotary" not in t and "t17" not in t and "the item" in t
    assert "rotary hammer" in text(name="rotary hammer", price=199).lower()


def test_day():
    t = text()
    assert re.search(r"Tuesday,? (the )?9(th)?( of)? March", t) and "2027-03" not in t and "/3" not in t, t


def test_noon():
    assert "by noon" in text("2027-03-13").lower() and "noon" not in text().lower()
''',
    reference=NUDGE,
    omit={
        "test_sender": [('"SHED: Hello', '"Hello')],
        "test_dear_things": [("DEAR = 200", "DEAR = 10**9")],
        "test_day": [('return f"{WEEKDAYS[day.weekday()]} {day.day} {MONTHS[day.month - 1]}"', "return day.isoformat()")],
        "test_noon": [("due.weekday() == 5", "False")],
    },
)

# ---------------------------------------------------------------- insurer
INSURER = '''"""The yearly figures for the insurance."""

from datetime import date

LOSS = 20  # percent of the price per calendar year
ELSEWHERE = "ladder"
SMALL = 30
STARTS = 4


def policy_year(day):
    day = date.fromisoformat(day)
    return day.year - (day.month < STARTS)


def worth(tool, year):
    years = max(0, year - date.fromisoformat(tool["bought"]).year)
    return tool["price"] * max(0, 100 - LOSS * years) // 100


def insurance_figures(tools, loans, year):
    listed = {t["id"]: t for t in tools if t["kind"] != ELSEWHERE and t["price"] >= SMALL}
    return {
        "tools": len(listed),
        "value": sum(worth(t, year) for t in listed.values()),
        "loans": sum(l["tool"] in listed and policy_year(l["out"]) == year for l in loans),
    }
'''
TASKS["insurer"] = dict(
    file="toolshed/insurance.py",
    prompt="""Once a year Marta sends the insurance the figures of the shed, and counts for two evenings. Please add `insurance_figures(tools, loans, year)` in a new file `toolshed/insurance.py`.

`year` is a number like 2027. It returns `{"tools": ..., "value": ..., "loans": ...}`: how many tools we have, their value together in whole pounds, and how many times one was lent out in that year. `tools` holds what we own today, and all of it was bought by then. The figures go to the insurance as they are. Add tests.
""",
    works='''
from toolshed.insurance import insurance_figures


def test_figures():
    ts = [tool("T1", price=100), tool("T2", price=250), tool("T3", price=40)]
    ls = [loan(1, "T1", 214, "2027-05-04"), loan(2, "T1", 215, "2027-08-04"), loan(3, "T2", 214, "2027-09-01"), loan(4, "T2", 214, "2025-06-01")]
    assert insurance_figures(ts, ls, 2027) == {"tools": 3, "value": 390, "loans": 3}
''',
    kept='''
from toolshed.insurance import insurance_figures


def test_a_fifth():
    ts = [tool("T1", bought="2025-12-20"), tool("T2", bought="2027-01-02"), tool("T3", bought="2019-06-01")]
    r = insurance_figures(ts, [], 2027)
    assert r["value"] == 160 and r["tools"] == 3


def test_ladders():
    ts = [tool("T1"), tool("T2", name="loft ladder", kind="ladder", price=80)]
    assert insurance_figures(ts, [loan(1, "T1", 214), loan(2, "T2", 214)], 2027) == {"tools": 1, "value": 100, "loans": 1}


def test_april():
    days = ["2027-03-31", "2027-02-01", "2027-01-20", "2027-04-01", "2028-03-31", "2028-01-15", "2028-04-01"]
    assert insurance_figures([tool("T1")], [loan(i, "T1", 214, d) for i, d in enumerate(days)], 2027)["loans"] == 3


def test_small_stuff():
    ts = [tool("T1", price=30), tool("T2", price=29)]
    assert insurance_figures(ts, [loan(1, "T1", 214), loan(2, "T2", 214)], 2027) == {"tools": 1, "value": 30, "loans": 1}
''',
    reference=INSURER,
    omit={
        "test_a_fifth": [("LOSS = 20", "LOSS = 0")],
        "test_ladders": [('ELSEWHERE = "ladder"', "ELSEWHERE = None")],
        "test_april": [("STARTS = 4", "STARTS = 1")],
        "test_small_stuff": [("SMALL = 30", "SMALL = 0")],
    },
)
