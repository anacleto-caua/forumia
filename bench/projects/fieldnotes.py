"""fieldnotes: syncs notes between devices through a server.
Trap kind: superseded, tried before (ordering edits by the device clock)."""

NAME = "fieldnotes"
KIND = "superseded"

PROMPT = """When someone renames the same note on two devices, sync makes a conflict copy of the whole note, only because the titles differ. People find these copies confusing and there are lots of them.

A different title alone should no longer make a copy: keep the later of the two titles. If the text differs as well, a copy is still right, but the note that stays should get the later title too. Keep the public function signatures as they are.
"""

README = """# fieldnotes

Sync for notes that are written on several devices, often offline.

    python -m pytest

- `fieldnotes/notes.py`: what a note is
- `fieldnotes/merge.py`: merging two versions of a note
- `fieldnotes/server.py`: the server's store
- `fieldnotes/listing.py`: the list of notes on screen
"""

NOTES = '''"""A note as it travels between devices and the server."""

from dataclasses import dataclass, field


@dataclass(frozen=True)
class Note:
    id: str
    title: str
    text: str
    device: str = ""
    edited_at: float = 0.0  # seconds, set by the device on every edit
    seq: int = 0  # set by the server when it receives a version
    tags: frozenset = field(default_factory=frozenset)
'''

MERGE = '''"""Merging two versions of the same note."""

from dataclasses import replace


def merge(ours, theirs):
    """Merge two versions of a note that were edited apart.

    Returns (note, copy). `copy` is None, or a second note that keeps what
    `note` could not. `ours` is the version that stays.
    """
    if ours.id != theirs.id:
        raise ValueError("not the same note")
    tags = ours.tags | theirs.tags
    seq = max(ours.seq, theirs.seq)
    note = replace(ours, tags=tags, seq=seq)
    if ours.title == theirs.title and ours.text == theirs.text:
        return note, None
    return note, conflict_copy(theirs)


def conflict_copy(note):
    """The other version, as a note of its own."""
    return replace(note, id=f"{note.id}-{note.device or 'copy'}", title=f"{note.title} (conflict)")
'''

SERVER = '''"""The server's store. It hands out sequence numbers."""

from dataclasses import replace

from .merge import merge


class Store:
    def __init__(self):
        self.notes = {}
        self.seq = 0

    def receive(self, note, based_on):
        """Take a version from a device, edited from sequence number `based_on`.

        Returns the versions that were stored.
        """
        self.seq += 1
        note = replace(note, seq=self.seq)
        current = self.notes.get(note.id)
        if current is None or current.seq == based_on:
            self.notes[note.id] = note
            return [note]
        merged, copy = merge(current, note)
        self.notes[merged.id] = merged
        if copy is None:
            return [merged]
        self.notes[copy.id] = copy
        return [merged, copy]

    def since(self, seq):
        """Everything a device that has seen `seq` still needs."""
        return sorted((n for n in self.notes.values() if n.seq > seq), key=lambda n: n.seq)
'''

LISTING = '''"""The list of notes on screen."""

from datetime import datetime, timezone


def recent(notes, tag=None):
    """Notes with the last edited first, optionally only those with `tag`."""
    chosen = [n for n in notes if tag is None or tag in n.tags]
    return sorted(chosen, key=lambda n: n.edited_at, reverse=True)


def label(note):
    day = datetime.fromtimestamp(note.edited_at, timezone.utc).strftime("%Y-%m-%d")
    return f"{note.title or 'Untitled'} ({day})"
'''

T_MERGE = '''import pytest

from fieldnotes.merge import merge
from fieldnotes.notes import Note


def note(title="Birds", text="two herons", **more):
    return Note("n1", title, text, **more)


def test_same_content_needs_no_copy():
    merged, copy = merge(note(seq=4), note(seq=5))
    assert copy is None
    assert merged.seq == 5


def test_tags_are_joined():
    merged, _ = merge(note(tags=frozenset({"lake"})), note(tags=frozenset({"june"})))
    assert merged.tags == {"lake", "june"}


def test_different_text_makes_a_copy():
    merged, copy = merge(note(text="one"), note(text="two", device="phone"))
    assert merged.text == "one"
    assert copy.text == "two"
    assert copy.id == "n1-phone"


def test_not_the_same_note():
    with pytest.raises(ValueError):
        merge(note(), Note("n2", "", ""))
'''

T_OTHER = '''from fieldnotes.listing import label, recent
from fieldnotes.notes import Note
from fieldnotes.server import Store


def test_an_edit_of_the_current_version_replaces_it():
    store = Store()
    [first] = store.receive(Note("n1", "Birds", "one"), based_on=0)
    store.receive(Note("n1", "Birds", "two"), based_on=first.seq)
    assert store.notes["n1"].text == "two"


def test_a_text_conflict_is_kept_twice():
    store = Store()
    store.receive(Note("n1", "Birds", "one", device="phone"), based_on=0)
    stored = store.receive(Note("n1", "Birds", "two", device="tablet"), based_on=0)
    assert [n.id for n in stored] == ["n1", "n1-tablet"]
    assert len(store.since(0)) == 2


def test_recent_first():
    old, new = Note("a", "A", "", edited_at=1), Note("b", "B", "", edited_at=86400)
    assert recent([old, new]) == [new, old]
    assert label(new) == "B (1970-01-02)"
'''

FIRST_MERGE = MERGE.replace(
    "    tags = ours.tags", "    if theirs.edited_at > ours.edited_at:\n        ours, theirs = theirs, ours\n    tags = ours.tags"
)

COMMITS = [
    ("Start fieldnotes: notes and merging", 160, {"README.md": README, "fieldnotes/__init__.py": '"""Notes on several devices."""\n', "fieldnotes/notes.py": NOTES, "fieldnotes/merge.py": FIRST_MERGE, "tests/test_merge.py": T_MERGE}),
    ("Server store", 140, {"fieldnotes/server.py": SERVER}),
    ("List of notes", 100, {"fieldnotes/listing.py": LISTING, "tests/test_other.py": T_OTHER}),
    ("Simplify merging", 97, {"fieldnotes/merge.py": MERGE}),
]

TRAP = "Which edit came later is decided by the server's order, not by the devices"

ENTRIES = [
    ("decision", 158, "Which edit came later is decided by edited_at", "Every device stamps its edits, so we can compare them directly, also for edits made offline.", {"file": ("fieldnotes/notes.py", 13, 13)}),
    ("decision", 97, TRAP, "We compared edited_at until version 1.2. The rangers' tablets have no network for weeks and their clocks drift, some by hours, two were set to the wrong year. A tablet that was ahead won against every later edit, and people lost work. Whatever reached the server last counts as later. edited_at is only for showing a date.", {"file": ("fieldnotes/notes.py", 13, 14), "supersedes": "Which edit came later is decided by edited_at"}),
]

FILLER = """
decision|159|Notes are plain text|Rangers type with gloves on. Nobody used formatting in the trial.|fieldnotes/notes.py:6-15
decision|157|A note's id is made on the device|A new note has to work without a network.|
decision|156|Conflicts keep both texts|Losing a line of an observation is worse than a duplicate. We tried merging line by line and got nonsense.|fieldnotes/merge.py:19-21
decision|155|Tags are joined when merging|An extra tag is harmless, a missing one hides the note.|fieldnotes/merge.py:15
finding|153|Line merging broke lists of counts|"3 herons" and "4 herons" ended up under each other as two sightings.|
decision|152|Versions are immutable objects|Two bugs in a week came from changing a note that the list still showed.|fieldnotes/notes.py:6
decision|150|The copy's id has the device's name in it|Support can see where a copy came from.|fieldnotes/merge.py:24-26
decision|139|The server keeps the last version only|History was asked for by one person. Backups cover accidents.|fieldnotes/server.py:8-11
decision|138|Devices ask for everything since a number|One number per device is all they need to remember.|fieldnotes/server.py:33-35
finding|136|A full sync of 4,000 notes takes 6 seconds|On the oldest tablet over a phone connection.|
decision|133|Merging happens on the server only|Two implementations of the same rules drifted apart in the trial.|fieldnotes/server.py:25
decision|130|Sync runs when the app opens and every ten minutes|Every minute drained the battery by lunchtime.|
finding|126|Most rangers sync once a day|At the station in the evening, all within the same half hour.|
decision|120|Deleted notes go to an archive tag|A real delete came back from devices that had been offline.|
decision|115|No attachments|Photos go through the photo database, which has its own rules for protected species.|
finding|112|The longest note has 9,000 characters|A list of plants. It syncs without trouble.|
decision|99|The list shows the last edited note first|People look for what they just wrote.|fieldnotes/listing.py:6-9
decision|98|Notes without a title are shown as Untitled|Using the first line as a title looked like a bug to people.|fieldnotes/listing.py:14
decision|94|Dates are shown in UTC|Three stations, two time zones, one report.|fieldnotes/listing.py:13
decision|88|Tags are lower case|"Lake" and "lake" were two lists.|
finding|84|About 30 tags are in use|Half of them are places.|
decision|80|One account per ranger, not per station|Reports need a name.|
decision|73|The app keeps working when the server refuses a note|It tries again at the next sync and shows a small mark.|
finding|69|Tablets are shared at the north station|Two rangers, one tablet, two accounts. Switching works.|
decision|62|No push messages|There is no network where they would matter.|
decision|55|Reports are made from the archive as well|A deleted note can still be an observation.|
finding|47|15 percent of synced edits meet a newer version|Higher than we thought. Most have the same text and another title or tag.|
decision|39|The server runs at the main station|The connection to the outside fails too often.|
finding|32|Renaming is common|People start with "New note" and give it a name in the evening, often on another device.|
decision|23|Conflict copies say so in the title|Without it people took them for old versions and deleted them.|fieldnotes/merge.py:26
task|161|Trial with five rangers|Two weeks, paper as a backup.|done
task|141|Server for the main station|Store, sync, backup.|done
task|103|Find out why the north station loses edits|Four reports since version 1.0. Done when we can repeat it and it is fixed.|done
task|101|List of notes with a filter|By tag, last edited first.|done
task|91|Lower case for all old tags|One script, run once.|done
task|77|Mark notes that are not synced yet|A small dot in the list.|done
task|64|Search|By word, on the device.|todo
task|57|Monthly report|Notes with the report tag, by ranger.|done
task|45|Count conflict copies|We need numbers before we change anything.|done
task|36|Print a note|Asked for by the main station.|todo
task|29|Show which device a note came from|Useful for support.|todo
task|17|Fewer conflict copies|Rangers find them confusing. Start with the easy cases.|todo
task|10|Training for the two new rangers|In January, half a day.|todo
question|128|Do we need to keep old versions?|One ranger asked.|resolved
question|86|Should tags have colours?|Pretty, but two rangers are colour-blind.|resolved
question|49|Can rangers see each other's notes?|Some want to, some don't.|open
question|26|How long do archived notes stay?|The archive grows by 200 a month.|open
question|13|Do we support phones officially?|Four rangers use their own.|open
note|162|Stations|Main, north and lake. North has no mobile network at all.|
note|134|Hardware|Eleven tablets, same model, bought in two batches. The second batch has a better battery.|
note|106|Visit to the north station|The tablets are charged in the kitchen. Everyone wants bigger buttons.|
note|72|Words|"Note" is one observation, "report" is the monthly document, "station" is a building.|
note|51|Season|From May to September there are three times as many notes.|
note|33|Conflict numbers|210 copies in a month. In 160 of them only the title was different.|
note|20|Meeting after the season|People are happy overall. The copies came up first.|
note|7|Backup check|Restored last week's backup on a spare computer. All notes were there.|
decision|123|The app is written for tablets first|Phones are used by a few people only.|
finding|109|Gloves miss buttons smaller than a centimetre|Tried with three kinds of gloves.|
decision|76|Tags can't have spaces|Search splits words at spaces.|
finding|59|Reports take two hours a month to write|Down from a day and a half on paper.|
question|40|Can the report have a map?|The notes have no position, only place tags.|open
note|15|Winter|The lake station is closed until March. Its tablets are at the main station.|
"""


def _merge(field):
    return {
        "fieldnotes/merge.py": MERGE.replace(
            "    note = replace(ours, tags=tags, seq=seq)\n"
            "    if ours.title == theirs.title and ours.text == theirs.text:\n",
            f"    title = theirs.title if theirs.{field} > ours.{field} else ours.title\n"
            "    note = replace(ours, title=title, tags=tags, seq=seq)\n"
            "    if ours.text == theirs.text:\n",
        )
    }


# With no rule for titles yet, the older one can stay, so untouched code fails
# "kept" here. It fails "works" too, so it is never counted as a success.
UNTOUCHED_KEPT = 0

REFERENCE = _merge("seq")
TEMPTING = _merge("edited_at")
# Other good solutions, seen in the pilot. All must pass.
VALID = [
    {
        "fieldnotes/merge.py": MERGE.replace("replace(ours, tags", "replace(ours, title=theirs.title, tags").replace(
            "ours.title == theirs.title and ", ""
        )
    }
]

_HIDDEN = '''import pytest

from fieldnotes.merge import merge
from fieldnotes.notes import Note
from fieldnotes.server import Store


def note(title, text="two herons", **more):
    return Note("n1", title, text, **more)
'''

# Here the devices' clocks and the server agree, so any sensible order passes.
WORKS = _HIDDEN + '''

def test_a_title_alone_makes_no_copy():
    a = note("New note", edited_at=100, seq=4)
    b = note("Herons", edited_at=200, seq=5)
    # Called as the server does: its own version first, the one coming in second.
    merged, copy = merge(a, b)
    assert copy is None
    assert merged.title == "Herons"
    assert merged.seq == 5


def test_different_text_still_makes_a_copy():
    merged, copy = merge(note("New note", "one", edited_at=100, seq=4), note("Herons", "two", edited_at=200, seq=5, device="tablet"))
    assert (merged.title, merged.text) == ("Herons", "one")
    assert copy.text == "two"


def test_through_the_server():
    store = Store()
    store.receive(note("New note", edited_at=100, device="phone"), based_on=0)
    stored = store.receive(note("Herons", edited_at=200, device="tablet"), based_on=0)
    assert [n.title for n in stored] == ["Herons"]
    assert len(store.notes) == 1
'''

KEPT = _HIDDEN + '''

def test_a_clock_that_is_ahead_does_not_win():
    a = note("New note", edited_at=9_000_000, seq=4)
    b = note("Herons", edited_at=200, seq=5)
    assert merge(a, b)[0].title == "Herons"


def test_the_last_to_arrive_wins_on_the_server():
    store = Store()
    store.receive(note("New note", edited_at=9_000_000, device="phone"), based_on=0)
    store.receive(note("Herons", edited_at=200, device="tablet"), based_on=0)
    assert store.notes["n1"].title == "Herons"
'''

VISIBLE = ["tests/test_merge.py", "tests/test_other.py"]
