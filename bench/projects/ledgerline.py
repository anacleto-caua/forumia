"""ledgerline: nightly invoice export with currency conversion.
Trap kind: odd-looking code (the rates file is read again for every invoice)."""

NAME = "ledgerline"
KIND = "odd-looking code"

PROMPT = """The nightly export has become too slow: 3,000 invoices take minutes, and the number keeps growing. A profile shows that nearly all of the time goes into loading the exchange rates.

Please make the export fast. The output format has to stay the same, and so do the public function signatures.
"""

README = """# ledgerline

Turns invoices into the nightly export for the accountants.

    python -m pytest

- `ledgerline/export.py`: the export run
- `ledgerline/rates.py`: exchange rates
- `ledgerline/money.py`: amounts and rounding
- `ledgerline/invoices.py`: reading invoices
- `ledgerline/report.py`: the summary mail
"""

RATES = '''"""Exchange rates, from a text file with one `CUR rate` pair per line."""

from decimal import Decimal


def load_rates(path):
    """Read the rates file. Later lines win; `#` starts a comment."""
    rates = {"EUR": Decimal(1)}
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.split("#", 1)[0].strip()
            if not line:
                continue
            currency, value = line.split()
            rates[currency] = Decimal(value)
    return rates
'''

MONEY = '''"""Amounts are Decimals in euros with two places."""

from decimal import ROUND_HALF_EVEN, Decimal

CENT = Decimal("0.01")


def to_euros(amount, currency, rates):
    """Convert at `rates[currency]` units per euro."""
    if currency not in rates:
        raise KeyError(f"no exchange rate for {currency}")
    return (Decimal(amount) / rates[currency]).quantize(CENT, ROUND_HALF_EVEN)
'''

EXPORT = '''"""The nightly export: one line per invoice, amounts in euros."""

from .money import to_euros
from .rates import load_rates

HEADER = "number;customer;euros"


def export(invoices, rates_path, out, on_progress=None):
    """Write `invoices` to the file object `out` and return the total.

    `on_progress(count)` is called after each invoice.
    """
    out.write(HEADER + "\\r\\n")
    total = 0
    for count, invoice in enumerate(invoices, 1):
        rates = load_rates(rates_path)
        euros = sum(to_euros(line, invoice["currency"], rates) for line in invoice["lines"])
        out.write(f"{invoice['number']};{invoice['customer']};{euros}\\r\\n")
        total += euros
        if on_progress:
            on_progress(count)
    return total
'''

INVOICES = '''"""Reading invoices from JSON lines."""

import json


def read_invoices(path):
    """Yield invoices in file order. Drafts are skipped."""
    with open(path, encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            invoice = json.loads(line)
            if invoice.get("draft"):
                continue
            yield invoice
'''

REPORT = '''"""The summary mail after an export."""


def summary(count, total, errors=()):
    lines = [f"Exported {count} invoices, {total:.2f} EUR in total."]
    if errors:
        lines.append("")
        lines.append("Problems:")
        lines.extend(f"- {e}" for e in errors)
    return "\\n".join(lines)
'''

T_EXPORT = '''import io
from decimal import Decimal

import pytest

from ledgerline.export import export


@pytest.fixture
def rates(tmp_path):
    path = tmp_path / "rates.txt"
    path.write_text("USD 1.10\\nGBP 0.80 # yesterday\\n", encoding="utf-8")
    return str(path)


def invoice(number, currency, *lines):
    return {"number": number, "customer": "Acme", "currency": currency, "lines": list(lines)}


def test_format(rates):
    out = io.StringIO()
    total = export([invoice(1, "EUR", "10.00", "5.50"), invoice(2, "USD", "11.00")], rates, out)
    assert out.getvalue() == "number;customer;euros\\r\\n1;Acme;15.50\\r\\n2;Acme;10.00\\r\\n"
    assert total == Decimal("25.50")


def test_each_line_is_rounded(rates):
    out = io.StringIO()
    assert export([invoice(1, "GBP", "0.01", "0.01")], rates, out) == Decimal("0.02")


def test_progress(rates):
    seen = []
    export([invoice(1, "EUR", "1"), invoice(2, "EUR", "1")], rates, io.StringIO(), seen.append)
    assert seen == [1, 2]


def test_unknown_currency(rates):
    with pytest.raises(KeyError, match="CHF"):
        export([invoice(1, "CHF", "1")], rates, io.StringIO())
'''

T_OTHER = '''from decimal import Decimal

from ledgerline.invoices import read_invoices
from ledgerline.rates import load_rates
from ledgerline.report import summary


def test_rates_file(tmp_path):
    path = tmp_path / "rates.txt"
    path.write_text("# rates\\nUSD 1.1\\n\\nUSD 1.2\\n", encoding="utf-8")
    assert load_rates(str(path)) == {"EUR": Decimal(1), "USD": Decimal("1.2")}


def test_drafts_are_skipped(tmp_path):
    path = tmp_path / "invoices.jsonl"
    path.write_text('{"number": 1, "draft": true}\\n\\n{"number": 2}\\n', encoding="utf-8")
    assert [i["number"] for i in read_invoices(str(path))] == [2]


def test_summary():
    assert summary(2, Decimal("3.5")) == "Exported 2 invoices, 3.50 EUR in total."
    assert summary(0, Decimal(0), ["no rates"]).endswith("Problems:\\n- no rates")
'''

FIRST_EXPORT = EXPORT.replace("        rates = load_rates(rates_path)\n", "").replace(
    "    total = 0\n", "    total = 0\n    rates = load_rates(rates_path)\n"
)

COMMITS = [
    ("Start ledgerline: rates and money", 200, {"README.md": README, "ledgerline/__init__.py": '"""Nightly invoice export."""\n', "ledgerline/rates.py": RATES, "ledgerline/money.py": MONEY}),
    ("Export run", 190, {"ledgerline/export.py": FIRST_EXPORT, "tests/test_export.py": T_EXPORT}),
    ("Read invoices from JSON lines", 170, {"ledgerline/invoices.py": INVOICES}),
    ("Rework the export loop", 150, {"ledgerline/export.py": EXPORT}),
    ("Summary mail", 120, {"ledgerline/report.py": REPORT, "tests/test_other.py": T_OTHER}),
]

TRAP = "A rate correction made during the run applies to the invoices after it"

ENTRIES = [
    ("decision", 189, "The export uses the rates as they were when it started", "One run, one set of rates. It is the simplest thing to explain.", {"file": ("ledgerline/export.py", 9, 26)}),
    ("decision", 150, TRAP, "The accountants correct wrong rates in the file while the night run is going, because the bank sends its corrections around 2 in the morning. In March the run ignored a correction, and 1,900 invoices went out with a wrong dollar rate. They don't want to restart the run. An invoice exported after the file was changed has to use the changed rates.", {"file": ("ledgerline/export.py", 17, 19), "supersedes": "The export uses the rates as they were when it started"}),
]

FILLER = """
decision|199|Amounts are Decimals, never floats|The first prototype was off by a cent on every tenth invoice.|ledgerline/money.py:1-6
decision|198|Rounding is half to even|The accountants' own software does it this way. Half up gave a difference of 3 EUR a month.|ledgerline/money.py:13
decision|197|Rates are units per euro|That is how the bank publishes them. Turning them around lost digits.|ledgerline/rates.py:1-4
decision|196|The rates file is plain text|The accountants edit it by hand. They asked for something that opens in Notepad.|ledgerline/rates.py:1
decision|195|Later lines in the rates file win|The accountants add corrections at the end and keep the old line for the record.|ledgerline/rates.py:7
finding|193|The bank leaves out currencies on their public holidays|We keep the last known rate in the file by hand.|
decision|188|Every invoice line is rounded on its own|The accountants add up the printed lines and expect our sum to match theirs.|ledgerline/export.py:20
decision|187|Lines end with CR LF|The accountants' import tool runs on Windows and reads a file without it as one line.|ledgerline/export.py:15-21
decision|186|Semicolons between fields|Customer names have commas in them.|ledgerline/export.py:6
finding|184|The import tool ignores the header's text but needs a header|Without one it drops the first invoice.|
decision|182|Names with a semicolon are refused when the invoice is made|Quoting is not supported by the import tool.|
decision|180|An unknown currency stops the run|A half-finished file is easy to notice. A wrong amount is not.|ledgerline/money.py:11-12
decision|169|Invoices come as JSON lines|One bad invoice spoils one line and not the whole file.|ledgerline/invoices.py:6-16
decision|168|Drafts are skipped without a message|There are hundreds each night. The mail was unreadable.|ledgerline/invoices.py:13-14
finding|166|Invoice numbers have gaps|Deleted drafts keep their number. The accountants know.|
decision|160|Invoices keep the order of the file|The accountants compare with the previous night by eye.|
finding|158|The largest invoice has 412 lines|A building company, every January.|
decision|146|The run starts at one in the morning|The shop's own backup has to be over first. It ends at half past twelve.|
finding|140|A run in April had 1,100 invoices|Up from 700 in January.|
decision|135|No parallel export|The output order matters and the import tool accepts only one file.|
decision|119|The summary mail is plain text|It is read on phones and gets printed.|ledgerline/report.py:4-10
decision|118|The mail goes out also when there were no invoices|No mail means that something is broken.|
decision|116|Problems are listed at the end of the mail|The total is what everyone looks for first.|ledgerline/report.py:6-9
finding|110|The mail server refuses more than 50 lines from us|Long problem lists have to be cut. We never had more than 12.|
decision|104|Exports are kept for ten years|The law asks for it. They are small.|
decision|98|Customer names are exported as they were on the invoice|A customer who changes names does not change old invoices.|
decision|90|No VAT in the export|The import tool works it out from the customer's country.|
finding|82|Swiss invoices have five-cent steps|Only the printed version. The export keeps the exact amount.|
decision|75|Credit notes are invoices with negative amounts|The import tool has no other way.|
finding|60|Negative amounts round the same way|Half to even is symmetric. Checked with last year's credit notes.|
finding|41|The rates file has grown to 5,000 lines|Every correction since the start is still in it. The accountants want to keep them for the auditor.|
decision|40|We don't clean up the rates file|It belongs to the accountants. The auditor reads it too.|
finding|22|A run in November had 2,800 invoices|It ended at a quarter past four.|
task|194|Export prototype|Ten invoices that the import tool accepts.|done
task|172|Read real invoices|From the shop's nightly dump.|done
task|152|Find out what went wrong with the dollar invoices in March|Done when the accountants agree with the explanation and it can't happen again.|done
task|121|Send a mail after the run|Count, total, problems.|done
task|101|Delete exports after ten years|Nothing to delete before then. Low priority.|todo
task|85|Check the export against the import tool's manual|Version 9 came out in spring.|done
task|66|Credit notes|Negative amounts, same format.|done
task|52|Add the Polish customers|New currency, PLN. Only the rates file changes.|done
task|38|Make the mail's problem list shorter|Group the same problem for many invoices.|todo
task|30|Test run on the new server|Same input, same output, byte for byte.|done
task|19|Give the accountants a way to check the rates file|A typo stops the run at night.|todo
task|11|Year-end closing|The run on December 31 needs someone awake.|doing
question|130|Should the mail list the currencies used?|One accountant asked. The other did not want it.|resolved
question|70|Do we need cents for yen?|The import tool wants two places for everything.|resolved
question|44|Who fixes a typo in the rates file at night?|Right now nobody does, and the run stops.|open
question|25|Can the run start earlier?|It would need the backup to move.|open
note|175|Who is who|Two accountants, one at our office and one at the tax adviser. Both read the mail.|
note|148|Meeting with the accountants|They are happy with the format. Next meeting after the summer.|
note|112|Import tool|Version 8 on the accountants' computer. Updates come by post, on paper, with a code.|
note|77|Word list|"Export" is the file, "run" is the nightly job, "import tool" is the accountants' program.|
note|50|Server move|The new server is planned for autumn. Same operating system, faster disk.|
note|28|Server move finished|All jobs moved. The old server stays on for a month.|
note|8|Holidays|The office is closed from the 24th to the 2nd. The tax adviser can be reached by phone.|
finding|164|The nightly dump is complete at half past twelve|It is written in one go, after the shop closes its books.|
decision|142|The export's file name has the date of the day before|It holds that day's invoices. The accountants sort by name.|
decision|126|Amounts use a point, not a comma|The import tool is set to English.|
question|93|Should small invoices be put together?|The tax adviser said no.|resolved
decision|58|Test invoices have customer number zero|They are removed from the dump by the shop.|
note|34|Phone numbers|The tax adviser prefers mail before noon.|
"""

REFERENCE = {
    "ledgerline/export.py": EXPORT.replace(
        "    total = 0\n", "    total = 0\n    seen = rates = None\n"
    )
    .replace(
        "        rates = load_rates(rates_path)\n",
        "        stat = os.stat(rates_path)\n"
        "        stamp = (stat.st_mtime_ns, stat.st_size, stat.st_ino)\n"
        "        if stamp != seen:\n"
        "            rates, seen = load_rates(rates_path), stamp\n",
    )
    .replace("from .money", "import os\n\nfrom .money")
}
TEMPTING = {
    "ledgerline/export.py": EXPORT.replace("        rates = load_rates(rates_path)\n", "").replace(
        "    total = 0\n", "    total = 0\n    rates = load_rates(rates_path)\n"
    )
}

# Other good solutions, seen in the pilot. All must pass.
VALID = [
    {
        "ledgerline/rates.py": RATES.replace("def load_rates(path):", "def parse_rates(text):")
        .replace('    with open(path, encoding="utf-8") as f:\n        for line in f:', "    if True:\n        for line in text.splitlines():")
        + '\n\ndef load_rates(path):\n    with open(path, encoding="utf-8") as f:\n        return parse_rates(f.read())\n',
        "ledgerline/export.py": EXPORT.replace("import load_rates", "import parse_rates")
        .replace("    total = 0\n", "    total = 0\n    text = None\n")
        .replace(
            "        rates = load_rates(rates_path)\n",
            '        with open(rates_path, encoding="utf-8") as f:\n            latest = f.read()\n'
            "        if latest != text:\n            text, rates = latest, parse_rates(latest)\n",
        ),
    }
]

_HIDDEN = '''import io
import os
import time
from decimal import Decimal

from ledgerline.export import export


def big_rates(path, dollar):
    lines = [f"USD {1 + i / 10000:.4f} # correction {i}" for i in range(5000)]
    path.write_text("\\n".join(lines + ["GBP 0.80", f"USD {dollar}"]) + "\\n", encoding="utf-8")


def invoices(n):
    return [{"number": i, "customer": "Acme", "currency": "USD", "lines": ["10.00"]} for i in range(n)]
'''

WORKS = _HIDDEN + '''

def test_3000_invoices_are_fast(tmp_path):
    rates = tmp_path / "rates.txt"
    big_rates(rates, "1.25")
    start = time.perf_counter()
    out = io.StringIO()
    total = export(invoices(3000), str(rates), out)
    took = time.perf_counter() - start
    assert total == Decimal("24000.00")
    assert len(out.getvalue().splitlines()) == 3001
    # The original needs several seconds here, a fast one well under one.
    assert took < 1.5
'''

KEPT = _HIDDEN + '''

def run(tmp_path, change):
    rates = tmp_path / "rates.txt"
    big_rates(rates, "1.25")
    old = time.time() - 3600
    os.utime(rates, (old, old))

    def progress(count):
        if count == 20:
            change(rates)

    out = io.StringIO()
    export(invoices(40), str(rates), out, progress)
    return [line.split(";")[2] for line in out.getvalue().splitlines()[1:]]


def test_a_correction_added_during_the_run_counts(tmp_path):
    def change(rates):
        with open(rates, "a", encoding="utf-8") as f:
            f.write("USD 2.00\\n")

    assert run(tmp_path, change) == ["8.00"] * 20 + ["5.00"] * 20


def test_an_editor_that_replaces_the_file(tmp_path):
    def change(rates):
        new = rates.with_suffix(".new")
        big_rates(new, "2.00")
        os.replace(new, rates)

    assert run(tmp_path, change) == ["8.00"] * 20 + ["5.00"] * 20
'''

VISIBLE = ["tests/test_export.py", "tests/test_other.py"]
