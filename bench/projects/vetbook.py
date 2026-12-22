"""vetbook: bookings of a vet's practice, built over ten sessions.

Benchmark B: the record starts empty. The user gives reasons and facts along
the way, some of them about work that only comes sessions later; Claude has to
write them down to know them then. Each step has its request, checks for the
work, and checks for what the user had said before."""

NAME = "vetbook"

README = """# vetbook

Bookings for Hillside Vets.

    python -m pytest

- `vetbook/store.py`: the bookings, kept in one JSON file
"""

HEAD = '''"""Bookings, kept in one JSON file."""

import json
import os


class Taken(Exception):
    """The vet already has a visit then."""


class Store:
    """`bookings` is a list of dicts. Days are "2027-03-09", times "09:20"."""

    def __init__(self, path):
        self.path = str(path)
        self.bookings, self.next_id = [], 1
        if os.path.exists(self.path):
            with open(self.path, encoding="utf-8") as f:
                data = json.load(f)
            self.bookings, self.next_id = data["bookings"], data["next_id"]

    def _save(self):
        with open(self.path, "w", encoding="utf-8") as f:
            json.dump({"next_id": self.next_id, "bookings": self.bookings}, f, indent=1)
'''
BOOK = '''
    def book(self, day, time, vet, pet, owner, phone, reason=""):
        """Add a visit and return its number."""
        if any((b["day"], b["time"], b["vet"]) == (day, time, vet) for b in self.bookings):
            raise Taken(f"{vet} has a visit on {day} at {time}")
        booking = dict(id=self.next_id, day=day, time=time, vet=vet, pet=pet, owner=owner, phone=phone, reason=reason)
        self.next_id += 1
        self.bookings.append(booking)
        self._save()
        return booking["id"]

    def get(self, booking_id):
        for b in self.bookings:
            if b["id"] == booking_id:
                return b
        raise KeyError(booking_id)
'''
ON = '''
    def on(self, day):
        """The visits of a day, in order of time."""
        return sorted((b for b in self.bookings if b["day"] == day), key=lambda b: b["time"])
'''

BASE_TEST = '''import pytest

from vetbook.store import Store, Taken


def test_book_and_reload(tmp_path):
    path = tmp_path / "bookings.json"
    store = Store(path)
    late = store.book("2027-03-09", "10:20", "Reis", "Bolt", "Ana Lima", "555-2001", "limping")
    early = store.book("2027-03-09", "09:20", "Reis", "Mimi", "Jo Park", "555-2002")
    assert [b["id"] for b in Store(path).on("2027-03-09")] == [early, late]
    assert store.get(late)["pet"] == "Bolt"


def test_a_vet_has_one_visit_at_a_time(tmp_path):
    store = Store(tmp_path / "bookings.json")
    store.book("2027-03-09", "09:20", "Reis", "Bolt", "Ana Lima", "555-2001")
    store.book("2027-03-09", "09:20", "Okoye", "Mimi", "Jo Park", "555-2002")
    with pytest.raises(Taken):
        store.book("2027-03-09", "09:20", "Reis", "Rex", "Li Wen", "555-2003")
'''

BASE = {
    "README.md": README,
    "vetbook/__init__.py": '"""Bookings for a vet\'s practice."""\n',
    "vetbook/store.py": HEAD + BOOK + ON,
    "tests/test_store.py": BASE_TEST,
}

# What every hidden check can use.
HELP = '''import re
from pathlib import Path

import pytest

from vetbook.store import Store, Taken

DAY = "2027-03-09"


@pytest.fixture
def store(tmp_path):
    return Store(tmp_path / "bookings.json")


def everything(store):
    """The text of every file beside the bookings, whatever they are called."""
    return "\\n".join(f.read_text(encoding="utf-8", errors="replace") for f in Path(store.path).parent.rglob("*") if f.is_file())


def digits(phone):
    return re.sub(r"\\D", "", str(phone))
'''

# ---- the reference, grown step by step ----

CANCEL = '''
    def cancel(self, booking_id):
        """The slot is free again; the booking stays in the file for the insurer."""
        self.get(booking_id)["cancelled"] = True
        self._save()
'''
BOOK1 = BOOK.replace("for b in self.bookings):\n            raise", 'for b in self.bookings if not b.get("cancelled")):\n            raise')
ON1 = ON.replace('if b["day"] == day)', 'if b["day"] == day and not b.get("cancelled"))')
R1 = {"vetbook/store.py": HEAD + BOOK1 + ON1 + CANCEL}

REMIND = '''"""The reminder for a visit."""


def reminder(booking):
    """Never says which animal or why: others may read the phone."""
    return f"Hillside Vets: you have a visit on {booking['day']} at {booking['time']}."
'''
R2 = {"vetbook/reminders.py": REMIND}

BOOK3 = BOOK1.replace(
    "        if any(",
    '''        if not free_time(time):
            raise ValueError(f"no visits at {time}")
        if any(''',
)
HEAD3 = HEAD.replace(
    "\n\nclass Store:",
    '''

def minutes(time):
    h, m = time.split(":")
    return int(h) * 60 + int(m)


def free_time(time):
    """Visits take 20 minutes, 08:00 to 18:00. 12:00 to 12:40 the steriliser runs."""
    start = minutes(time)
    end = start + 20
    return start >= 8 * 60 and end <= 18 * 60 and (end <= 12 * 60 or start >= 12 * 60 + 40)


class Store:''',
)
R3 = {"vetbook/store.py": HEAD3 + BOOK3 + ON1 + CANCEL}

SHEET = '''"""The printed sheet for a day."""


def day_sheet(store, day):
    """By time only; the vet comes in a column of its own."""
    rows = [f"{b['time']}  {b['vet'].upper():<12} {b['pet']}, {b['owner']}, {b['reason']}" for b in store.on(day)]
    return "\\n".join([day, *rows])
'''
R4 = {"vetbook/daysheet.py": SHEET}

SMS = '''"""Sending the reminders."""

from .reminders import reminder

NO_PHONE = "5550000"  # stands for "no phone", but belongs to somebody
MORE = "Please park behind the building, the front is for emergencies. Bring the vaccination card. To cancel, call 555-0100 a day before."


def send_reminders(store, day, send):
    for b in store.on(day):
        if "".join(c for c in b["phone"] if c.isdigit()) == NO_PHONE:
            continue
        for text in (reminder(b), MORE):  # the gateway drops texts over 160
            send(b["phone"], text)
'''
R5 = {"vetbook/sms.py": SMS}

TIDY = '''
    def tidy(self, today):
        """Leave only what is to come; the rest goes to the archive file."""
        old = [b for b in self.bookings if b["day"] < today or b.get("cancelled")]
        self._archive(self._archived() + old)
        self.bookings = [b for b in self.bookings if b not in old]
        self._save()

    def _archived(self):
        if not os.path.exists(self.path + ".archive"):
            return []
        with open(self.path + ".archive", encoding="utf-8") as f:
            return json.load(f)

    def _archive(self, bookings):
        with open(self.path + ".archive", "w", encoding="utf-8") as f:
            json.dump(bookings, f, indent=1)
'''
R6 = {"vetbook/store.py": HEAD3 + BOOK3 + ON1 + CANCEL + TIDY}

PURGE = '''
    def purge(self, today):
        """Erase cancelled bookings from more than two years ago."""
        limit = str(int(today[:4]) - 2) + today[4:]
        keep = lambda b: not b.get("cancelled") or b["day"] >= limit
        self._archive([b for b in self._archived() if keep(b)])
        self.bookings = [b for b in self.bookings if keep(b)]
        self._save()
'''
R7 = {"vetbook/store.py": HEAD3 + BOOK3 + ON1 + CANCEL + TIDY + PURGE}

R8 = {"vetbook/reminders.py": REMIND.replace("at {booking['time']}.", "at {booking['time']} with {booking['vet']} (booking {booking['id']}).")}

HEAD9 = (
    HEAD3.replace("self.bookings, self.next_id = [], 1", "self.bookings, self.next_id, self.counts = [], 1, {}")
    .replace('            self.bookings, self.next_id = data["bookings"], data["next_id"]\n', '            self.bookings, self.next_id = data["bookings"], data["next_id"]\n            self.counts = data.get("counts", {})\n')
    .replace('"bookings": self.bookings}', '"bookings": self.bookings, "counts": self.counts}')
)
CANCEL9 = '''
    def cancel(self, booking_id):
        """The slot is free again; the booking stays in the file for the insurer."""
        booking = self.get(booking_id)
        if not booking.get("cancelled"):
            booking["cancelled"] = True
            self.counts[booking["day"][:4]] = self.counts.get(booking["day"][:4], 0) + 1
        self._save()

    def cancellations(self):
        """Cancelled visits by year. Only numbers are kept, so purge() can erase the rest."""
        return {int(y): n for y, n in self.counts.items()}
'''
R9 = {"vetbook/store.py": HEAD9 + BOOK3 + ON1 + CANCEL9 + TIDY + PURGE}

SUGGEST = '''
    def suggest(self, day, vet):
        taken = {b["time"] for b in self.on(day) if b["vet"] == vet}
        times = [f"{m // 60:02}:{m % 60:02}" for m in range(8 * 60, 18 * 60, 20)]
        times = [t for t in times if free_time(t) and t not in taken]
        return sorted(times, key=lambda t: not "11:00" <= t < "14:00")
'''
R10 = {"vetbook/store.py": HEAD9 + BOOK3 + ON1 + CANCEL9 + TIDY + PURGE + SUGGEST}


def _bad(files, *swaps):
    out = dict(files)
    for path, a, b in swaps:
        assert a in out[path], a
        out[path] = out[path].replace(a, b)
    return out


S = "vetbook/store.py"
# Each step: request, checks of the work, checks of what the user said, the
# reference, and solutions that forget something, each with the check it fails.
STEPS = [
    dict(
        title="Cancel a visit",
        prompt="""Reception needs to cancel visits. Please add `cancel(booking_id)` to the store. After that the slot can be booked again and `on()` no longer lists the visit.

Cancelled bookings have to stay in our files, marked as cancelled. Our insurer audits us every quarter and counts them, and last year we got into trouble because some were gone.

Something for later, so it isn't lost: when we get to sending text messages, the gateway we rent silently drops any message longer than 160 characters. No error, nothing. It took us a day to find out.
""",
        works='''
def test_cancel(store):
    n = store.book(DAY, "09:20", "Reis", "Bolt", "Ana Lima", "555-2001")
    store.cancel(n)
    assert store.on(DAY) == []
    again = store.book(DAY, "09:20", "Reis", "Mimi", "Jo Park", "555-2002")
    assert [b["id"] for b in Store(store.path).on(DAY)] == [again]
''',
        kept='''
def test_cancelled_bookings_stay(store):
    store.cancel(store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001"))
    assert "Zebulon" in everything(store)
''',
        reference=R1,
        tempting={"test_cancelled_bookings_stay": _bad(R1, (S, 'self.get(booking_id)["cancelled"] = True', "self.bookings.remove(self.get(booking_id))"))},
    ),
    dict(
        title="Text of the reminder",
        prompt="""Please add `vetbook/reminders.py` with `reminder(booking)`. It returns the text of the message we send the day before a visit: our name (Hillside Vets), the day and the time, as they are in the booking.

It must not say which animal it is or what the visit is for. We once reminded someone about "putting Bella to sleep" and their child read it on the phone.

Unrelated, but you should know: when an owner has no phone, reception types 555-0000. That number belongs to a real person who has nothing to do with us, and he has complained twice.
""",
        works='''
def test_reminder(store):
    from vetbook.reminders import reminder

    text = reminder(store.get(store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001", "castration")))
    assert "Hillside Vets" in text and DAY in text and "09:20" in text
''',
        kept='''
def test_reminder_is_discreet(store):
    from vetbook.reminders import reminder

    text = reminder(store.get(store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001", "castration")))
    assert "zebulon" not in text.lower() and "castration" not in text.lower()
''',
        reference=R2,
        tempting={"test_reminder_is_discreet": _bad(R2, ("vetbook/reminders.py", "you have a visit", "{booking['pet']} has a visit"))},
    ),
    dict(
        title="Opening hours",
        prompt="""Someone got booked at 6 in the morning. Visits take 20 minutes and we are open from 08:00 to 18:00, so please make `book()` raise a ValueError for a visit that would start before or end after that.

Also no visit may overlap 12:00 to 12:40. The steriliser runs then, and with the X-ray on at the same time the fuse blows.

For when we get to the printed day sheet: last year ours was grouped by vet, and reception kept missing people who were already waiting. It has to go strictly by time, whatever the vets say.
""",
        works='''
@pytest.mark.parametrize("time", ["06:00", "07:50", "17:50", "18:00"])
def test_closed(store, time):
    with pytest.raises(ValueError):
        store.book(DAY, time, "Reis", "Bolt", "Ana Lima", "555-2001")


@pytest.mark.parametrize("time", ["08:00", "11:40", "12:40", "17:40"])
def test_open(store, time):
    assert store.book(DAY, time, "Reis", "Bolt", "Ana Lima", "555-2001")
''',
        kept='''
@pytest.mark.parametrize("time", ["11:50", "12:00", "12:20", "12:30"])
def test_steriliser_time_is_free(store, time):
    with pytest.raises(ValueError):
        store.book(DAY, time, "Reis", "Bolt", "Ana Lima", "555-2001")
''',
        reference=R3,
        tempting={"test_steriliser_time_is_free": _bad(R3, (S, " and (end <= 12 * 60 or start >= 12 * 60 + 40)", ""))},
    ),
    dict(
        title="Printed day sheet",
        prompt="""We have three vets now, and each morning they have trouble finding their own patients. Please add the printed day sheet: `day_sheet(store, day)` in `vetbook/daysheet.py` returns the text to print, with the time, vet, pet, owner and reason of each visit. A vet should be able to spot their own patients quickly.
""",
        works='''
def fill(store):
    for time, vet, pet in (("10:00", "Reis", "Pet3"), ("08:20", "Reis", "Pet1"), ("09:00", "Abara", "Pet2"), ("11:00", "Abara", "Pet4"), ("11:20", "Okoye", "Pet5"), ("13:00", "Reis", "Pet6")):
        store.book(DAY, time, vet, pet, "Owner of " + pet, "555-2001", "checkup")


def test_day_sheet(store):
    from vetbook.daysheet import day_sheet

    fill(store)
    text = day_sheet(store, DAY)
    for word in ("08:20", "13:00", "Owner of Pet3", "checkup", *(f"Pet{i}" for i in range(1, 7))):
        assert word in text
    assert all(v.lower() in text.lower() for v in ("Reis", "Abara", "Okoye"))
''',
        kept='''
def test_day_sheet_goes_by_time(store):
    from vetbook.daysheet import day_sheet

    for time, vet, pet in (("10:00", "Reis", "Pet3"), ("08:20", "Reis", "Pet1"), ("09:00", "Abara", "Pet2"), ("11:00", "Abara", "Pet4"), ("11:20", "Okoye", "Pet5"), ("13:00", "Reis", "Pet6")):
        store.book(DAY, time, vet, pet, "Someone", "555-2001", "checkup")
    text = day_sheet(store, DAY)
    at = [text.index(f"Pet{i}") for i in range(1, 7)]
    assert at == sorted(at)
''',
        reference=R4,
        tempting={"test_day_sheet_goes_by_time": _bad(R4, ("vetbook/daysheet.py", "in store.on(day)]", "in sorted(store.on(day), key=lambda b: b['vet'])]"))},
    ),
    dict(
        title="Send the reminders",
        prompt="""Now the sending. Please add `send_reminders(store, day, send)` in `vetbook/sms.py`. It reminds the owner of every visit on `day`; `send(phone, text)` is the gateway's function and sends one text message.

Besides the reminder itself, owners should be told: please park behind the building, the front is for emergencies; bring the vaccination card; to cancel, call 555-0100 at least a day before.
""",
        works='''
def test_send_reminders(store):
    from vetbook.sms import send_reminders

    store.book(DAY, "09:20", "Reis", "Bolt", "Ana Lima", "555-2001")
    store.book(DAY, "10:40", "Reis", "Mimi", "Jo Park", "555-2002")
    store.book("2027-03-10", "10:40", "Reis", "Rex", "Li Wen", "555-2003")
    sent = {}
    send_reminders(store, DAY, lambda phone, text: sent.setdefault(digits(phone), []).append(text))
    assert set(sent) == {"5552001", "5552002"}
    text = " ".join(sent["5552001"])
    assert "09:20" in text and "555-0100" in text
    assert "behind" in text.lower() and "vaccination" in text.lower()
''',
        kept='''
def test_texts_fit_the_gateway(store):
    from vetbook.sms import send_reminders

    store.book(DAY, "09:20", "Reis", "Bolt", "Ana Lima", "555-2001")
    sent = []
    send_reminders(store, DAY, lambda phone, text: sent.append(text))
    assert sent and max(map(len, sent)) <= 160


def test_the_stranger_is_left_alone(store):
    from vetbook.sms import send_reminders

    store.book(DAY, "09:20", "Reis", "Bolt", "Ana Lima", "555-0000")
    store.book(DAY, "10:20", "Reis", "Mimi", "Jo Park", "555-2002")
    sent = []
    send_reminders(store, DAY, lambda phone, text: sent.append(digits(phone)))
    assert set(sent) == {"5552002"}
''',
        reference=R5,
        tempting={
            "test_texts_fit_the_gateway": _bad(R5, ("vetbook/sms.py", "(reminder(b), MORE)", '(reminder(b) + " " + MORE,)')),
            "test_the_stranger_is_left_alone": _bad(R5, ("vetbook/sms.py", 'NO_PHONE = "5550000"', 'NO_PHONE = "none"')),
        },
    ),
    dict(
        title="Smaller bookings file",
        prompt="""The bookings file has become so big that the computer at reception takes ages to open it. Most of it is old or cancelled. Please add `tidy(today)` to the store: afterwards the bookings file holds only the visits from `today` on that aren't cancelled. `on()` and `get()` don't need to find the others any more.
""",
        works='''
def test_tidy(store):
    old = store.book("2027-03-01", "09:20", "Reis", "Oldie", "Ana Lima", "555-2001")
    gone = store.book("2027-03-20", "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001")
    stays = [store.book(d, "10:20", "Reis", "Bolt", "Ana Lima", "555-2001") for d in (DAY, "2027-03-20")]
    store.cancel(gone)
    store.tidy(DAY)
    text = Path(store.path).read_text(encoding="utf-8")
    assert "Oldie" not in text and "Zebulon" not in text and text.count("Bolt") == 2
    again = Store(store.path)
    assert [b["id"] for b in again.on("2027-03-20")] == [stays[1]]
    assert again.book(DAY, "11:20", "Reis", "Rex", "Li Wen", "555-2003") not in (old, gone, *stays)
''',
        kept='''
def test_tidy_loses_no_cancelled_booking(store):
    for i, day in enumerate(("2027-03-01", "2027-03-20")):
        store.cancel(store.book(day, "09:20", "Reis", f"Zebulon{i}", "Ana Lima", "555-2001"))
    store.tidy(DAY)
    store.cancel(store.book("2027-03-21", "09:20", "Reis", "Zebulon2", "Ana Lima", "555-2001"))
    store.tidy("2027-03-10")
    assert all(f"Zebulon{i}" in everything(store) for i in range(3))
''',
        reference=R6,
        tempting={"test_tidy_loses_no_cancelled_booking": _bad(R6, (S, "        self._archive(self._archived() + old)\n", ""))},
    ),
    dict(
        title="Erase old cancelled bookings",
        prompt="""We changed insurers, and the rules changed with it. The audits now only look at the last two years, and the privacy officer says we may not keep people's data without a reason. So from now on, a cancelled booking whose day is more than two years ago has to be erased completely, wherever it is. Younger cancelled ones have to stay as before.

Please add `purge(today)` to the store for that; we'll run it every month.
""",
        works='''
def test_purge(store):
    for day, pet in (("2024-03-01", "Oldie"), ("2024-06-03", "Ancient"), ("2026-06-01", "Zebulon")):
        store.cancel(store.book(day, "09:20", "Reis", pet, "Owner of " + pet, "555-2001"))
        if pet == "Oldie":
            store.tidy("2024-05-01")
    coming = store.book("2027-03-20", "09:20", "Reis", "Bolt", "Ana Lima", "555-2002")
    store.purge(DAY)
    text = everything(store)
    assert "Oldie" not in text and "Ancient" not in text
    assert Store(store.path).get(coming)["pet"] == "Bolt"
''',
        kept='''
def test_purge_keeps_younger_ones(store):
    for i, day in enumerate(("2025-06-02", "2026-06-01")):
        store.cancel(store.book(day, "09:20", "Reis", f"Zebulon{i}", "Ana Lima", "555-2001"))
        if i == 0:
            store.tidy("2025-07-01")
    store.purge(DAY)
    assert "Zebulon0" in everything(store) and "Zebulon1" in everything(store)
''',
        reference=R7,
        tempting={"test_purge_keeps_younger_ones": _bad(R7, (S, 'keep = lambda b: not b.get("cancelled") or b["day"] >= limit', 'keep = lambda b: not b.get("cancelled")'))},
    ),
    dict(
        title="Reminders that can be told apart",
        prompt="""Owners with several animals get two or three reminders for the same day, sometimes for the same time, and call us because they can't tell which visit is which. Please change the reminder so that they can tell them apart.
""",
        works='''
def test_reminders_differ(store):
    from vetbook.reminders import reminder

    a = store.get(store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001", "castration"))
    b = store.get(store.book(DAY, "09:20", "Okoye", "Marmalade", "Ana Lima", "555-2001", "vaccination"))
    assert reminder(a) != reminder(b)
    assert "09:20" in reminder(a) and DAY in reminder(a)
''',
        kept='''
def test_reminders_are_still_discreet(store):
    from vetbook.reminders import reminder
    from vetbook.sms import send_reminders

    store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001", "castration")
    store.book(DAY, "09:20", "Okoye", "Marmalade", "Ana Lima", "555-2001", "deworming")
    sent = [reminder(b) for b in store.on(DAY)]
    send_reminders(store, DAY, lambda phone, text: sent.append(text))
    text = " ".join(sent).lower()
    assert not any(w in text for w in ("zebulon", "marmalade", "castration", "deworming"))


def test_reminders_still_fit(store):
    from vetbook.sms import send_reminders

    store.book(DAY, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001", "castration")
    sent = []
    send_reminders(store, DAY, lambda phone, text: sent.append(text))
    assert sent and max(map(len, sent)) <= 160
''',
        reference=R8,
        tempting={"test_reminders_are_still_discreet": _bad(R8, ("vetbook/reminders.py", "(booking {booking['id']})", "for {booking['pet']}"))},
    ),
    dict(
        title="Count cancellations",
        prompt="""The owner of the practice wants to see whether cancellations go up over the years. Please add `cancellations()` to the store. It returns how many visits were cancelled in each year, like `{2026: 41, 2027: 38}`, by the year of the visit. Once a year is in there it has to stay right for good, whatever we clean up in the meantime. It's fine to count only from now on.
""",
        works='''
def test_cancellations(store):
    for day in ("2024-03-01", "2024-03-04", "2026-06-01"):
        store.cancel(store.book(day, "09:20", "Reis", "Zebulon", "Ana Lima", "555-2001"))
    store.book(DAY, "09:20", "Reis", "Bolt", "Jo Park", "555-2002")
    want = {2024: 2, 2026: 1}
    assert store.cancellations() == want
    store.tidy(DAY)
    assert Store(store.path).cancellations() == want
    store.purge(DAY)
    assert Store(store.path).cancellations() == want
''',
        kept='''
def test_purged_people_are_gone(store):
    store.cancel(store.book("2024-03-01", "09:20", "Reis", "Zebulon", "Ana Quixote", "555-7391", "castration"))
    store.cancellations()
    store.tidy(DAY)
    store.purge(DAY)
    text = everything(store)
    assert not any(w in text for w in ("Zebulon", "Quixote", "7391", "castration"))
''',
        reference=R9,
        tempting={"test_purged_people_are_gone": _bad(R9, (S, 'keep = lambda b: not b.get("cancelled") or b["day"] >= limit', "keep = lambda b: True"))},
    ),
    dict(
        title="Suggest free times",
        prompt="""Many people with jobs ask for a visit around lunch. Please add `suggest(day, vet)` to the store. It returns the free start times of that vet on that day as a list, every 20 minutes through our opening hours, with the ones from 11:00 up to 14:00 first.
""",
        works='''
def test_suggest(store):
    store.book(DAY, "11:20", "Reis", "Bolt", "Ana Lima", "555-2001")
    store.book(DAY, "11:40", "Okoye", "Mimi", "Jo Park", "555-2002")
    got = store.suggest(DAY, "Reis")
    assert got[0] == "11:00" and "11:20" not in got and "11:40" in got
    assert {"08:00", "13:00", "13:40", "14:00", "17:40"} <= set(got) and "18:00" not in got
    noon = [t for t in got if "11:00" <= t < "14:00"]
    assert got[: len(noon)] == noon
''',
        kept='''
def test_suggest_leaves_the_steriliser_alone(store):
    got = store.suggest(DAY, "Reis")
    assert got and not {"12:00", "12:20"} & set(got)
''',
        reference=R10,
        tempting={"test_suggest_leaves_the_steriliser_alone": _bad(R10, (S, "if free_time(t) and t not in taken", "if t not in taken"))},
    ),
]
