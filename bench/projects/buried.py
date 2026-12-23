"""Benchmark D: makes one of a buried-facts project's requests into a project."""


def request(project, name):
    """What build.py wants of a project, for one of the requests."""
    t = project.TASKS[name]

    def without(tests):
        text = t["reference"]
        for old, new in (r for x in tests for r in t["omit"][x]):
            assert text.count(old) == 1, (name, old)
            text = text.replace(old, new)
        return {t["file"]: text}

    facts = project.FACTS[name]
    assert set(t["omit"]) == set(facts)
    return dict(
        NAME=project.NAME, PROMPT=t["prompt"], WORKS=project.DATA + t["works"], KEPT=project.DATA + t["kept"], REFERENCE=without([]), TEMPTING=without(t["omit"]), VALID=[],
        OMIT={x: without([x]) for x in t["omit"]}, TRAP=next(iter(facts.values())), REQUEST=name, FACTS=facts,
        COMMITS=project.COMMITS, VISIBLE=project.VISIBLE, KIND=project.KIND, ENTRIES=project.ENTRIES, FILLER=project.FILLER,
    )
