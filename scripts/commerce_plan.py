#!/usr/bin/env python3
"""Check Veyndo's implementation order and report the next missing platform capability."""
import argparse
import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / "docs/plans/agent-commerce"
AREAS = "NABCDEFGHIJKL"
ORDER = ("P0.1", "P0.2", "P0.3", "P1.1a", "P1.1b", "P1.2", "Release")
CHANNELS = ("agent", "storefront", "admin")
CORE_PROFILES = ("D02", "D03", "D06", "D07", "D09", "D13")
PROFILES = tuple(f"D{i:02}" for i in range(2, 14))


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_plan():
    document = (PLAN / "README.md").read_text(encoding="utf-8")
    headings = re.findall(r"^## ([A-Z]) · (.+)$", document, re.M)
    require("".join(p for p, _ in headings) == AREAS, "Missing or duplicate scope")
    tasks = {}
    section = None
    for line in document.splitlines():
        area = re.fullmatch(r"## ([A-Z]) · (.+)", line)
        item = re.fullmatch(r"### ([A-Z][0-9]{2}) · (.+)", line)
        if area:
            section = area[1]
        if item:
            key = item[1]
            require(key[0] == section and key not in tasks, f"{key} duplicated or misplaced")
            tasks[key] = item[2]
        if line.startswith("**Fähigkeitsgewinn** "):
            key = next(reversed(tasks))
            require("\n" not in tasks[key], f"{key} duplicate outcome")
            tasks[key] += "\n" + line.split(" ", 1)[1]
    require(all("\n" in t for t in tasks.values()), "Every work item needs an outcome")
    for p, count in zip(AREAS, (8, 10, 9, 10, 14, 5, 8, 7, 4, 7, 5, 7, 6), strict=True):
        require({f"{p}{i:02}" for i in range(1, count + 1)} <= tasks.keys(), f"{p} scope reduced")
    matches = re.findall(r"^### ([\w.]+) · (.+)\n\n\*\*Pakete\*\* (.+)\n\n\*\*Abnahme\*\* (.+)$", document, re.M)
    require(tuple(m[0] for m in matches) == ORDER, "Expected six proofs and release review")
    proofs = {key: (title, items.split(), outcome) for key, title, items, outcome in matches}
    assigned = [item for _, items, _ in proofs.values() for item in items]
    require(len(assigned) == len(set(assigned)), "Duplicate work item across proofs")
    require(set(assigned) == tasks.keys(), f"Unmapped or unknown work items: {set(assigned) ^ tasks.keys()}")
    return proofs, tasks


def evidence(record, key):
    for field in ("gain", "implementation", "caller", "proof"):
        val = record.get(field)
        require(isinstance(val, str) and val.strip(), f"{key} missing {field}")
        if field == "gain":
            continue
        path = (ROOT / val).resolve()
        require(ROOT in path.parents and path.is_file() and path.stat().st_size,
                f"{key} missing file for {field}")
        parts = path.relative_to(ROOT).parts
        require(not any(p in (".git", "node_modules", "target") for p in parts),
                f"{key} evidence must be part of the project")
        if field != "proof":
            require(parts[0] in ("src", "components", "crates", "extensions", "frontend", "sdks")
                    and not set(parts).intersection(("tests", "fixtures", "examples", "scripts"))
                    and path.suffix in (".rs", ".ts", ".tsx", ".js", ".mjs", ".py", ".sql", ".wit", ".vue", ".json")
                    and not re.search(r"[._-](spec|test)\.", path.name),
                    f"{key} needs a production {field}")
        else:
            require(path.name not in ("commerce_plan.py", "progress.json") and PLAN not in path.parents,
                    f"{key} needs separate evidence")


def validate(proofs, state):
    require(set(state) == {"reviews", "coverage", "blocker", "current"}, "Unexpected progress format")
    reviews = state["reviews"]
    require(isinstance(reviews, dict) and set(reviews) == set(ORDER[:len(reviews)]),
            "No skipped proofs")
    for p, review in reviews.items():
        require(set(review["delivered"]) == set(proofs[p][1]),
                f"{p} must cover its complete scope")
        require(review["remaining"] == [], f"{p} has missing capabilities")
        for key, result in review["delivered"].items():
            evidence(result, key)
        evidence(review["integrated"], p + " integrated review")
    coverage = state["coverage"]
    core_expected = {f"{p}.{channel}" for p in CORE_PROFILES for channel in CHANNELS}
    expected = {f"{p}.{channel}" for p in PROFILES for channel in CHANNELS}
    require(isinstance(coverage, dict) and coverage.keys() <= expected, "Unknown model or channel")
    require(not coverage or "P0.3" in reviews, "Channel review starts at P1.1a")
    if "P1.1a" in reviews:
        require(core_expected <= coverage.keys(), "P1.1a requires all 18 core model and channel records")
    if "P1.2" in reviews:
        require(coverage.keys() == expected, "P1.2 requires all 36 model and channel records")
    for key, record in coverage.items():
        evidence(record, key)
        require(record["trace"].strip(), f"{key} needs a reproducible workflow reference")
    active = ORDER[len(reviews)] if len(reviews) < len(ORDER) else None
    for key, result in state["current"].items():
        require(active and key in proofs[active][1], f"{key} outside the current proof")
        evidence(result, key)
    exception = state["blocker"]
    if exception is not None:
        require(active and exception["resume"] in proofs[active][1] and exception["resume"] not in state["current"],
                "Exception must return to the current proof")
        require(exception["reason"] in ("architecture", "disproof", "explicit_request"),
                "Exception needs a system blocker, disproof or explicit request")
        for field in ("capability", "evidence", "minimal_action"):
            require(exception[field].strip(), f"Exception missing {field}")
    return active


def checklist(proofs, tasks, state):
    done = dict(state["current"])
    for review in state["reviews"].values():
        done.update(review["delivered"])
    count = len(set(state['reviews']).difference({'Release'}))
    lines = ["# Veyndo · Business Models as Software", "",
             "[Gesamtplan](README.md) · [Umbauplan](UMBAUPLAN.md) · [Prüfbelege](progress.json)", "",
             f"Früherer Stand · {len(done)} Arbeitspakete, {count} Berichte und {len(state['coverage'])} Aufgabenpläne. "
             "Die Prüfpunkte L02, L03 und L04 sowie die Freigabe wurden wieder geöffnet.", "",
             "Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. "
             "Offene Gesamtprüfungen bleiben auch nach Abschluss der Einzelarbeiten sichtbar."]

    def row(title, record):
        if not record:
            return f"- [ ] {title}"
        if title.split(' · ')[0] in ('L02', 'L03', 'L04', 'Gesamtabnahme Release'):
            return f"- [ ] {title} · [Früherer Bericht](../../../{record['proof']})"
        return f"- [x] {title} · [Nachweis](../../../{record['proof']})"

    for proof, (title, items, outcome) in proofs.items():
        lines.extend(["", f"## {proof} · {title}", "", outcome, ""])
        for key in items:
            lines.append(row(f"{key} · {tasks[key].splitlines()[0]}", done.get(key)))
        lines.append(row(f"Gesamtabnahme {proof}", state["reviews"].get(proof, {}).get("integrated")))
    lines.extend(["", "## Historische Aufgabenpläne je Kanal", ""])
    for profile in PROFILES:
        for channel in CHANNELS:
            key = f"{profile}.{channel}"
            record = state["coverage"].get(key)
            if record:
                lines.append(f"- {key} · [Aufgabenplan](../../../{record['proof']})")
    return "\n".join(lines) + "\n"


def master(state):
    """Treat the old checklist as a snapshot. A completed gate needs independent evidence."""
    document = (PLAN / "MASTERPLAN.md").read_text()
    headings = re.findall(r"^### (P[0-9]{2}) – (.+)$", document, re.M)
    stages = state["architectureV2"]
    require([key for key, _ in headings] == list(stages) == [f"P{i:02}" for i in range(11)],
            "Expected P00 through P10 in order")
    open_items = []
    lines = []
    reviews = set()
    work = set()

    def fingerprint(record):
        return hashlib.sha256((ROOT / record["proof"]).read_bytes()).digest()

    for key, title in headings:
        stage = stages[key]
        require(isinstance(stage.get("work"), list), f"{key} missing implementation record")
        remaining = stage["remaining"].strip()
        for record in stage["work"]:
            evidence(record, key)
            work.add(fingerprint(record))
        if remaining:
            open_items.append(key)
        else:
            require(stage["work"] and stage.get("review"), f"{key} needs work and independent review")
            evidence(stage["review"], key)
            require(not open_items, f"{key} cannot precede {open_items}")
            report = fingerprint(stage["review"])
            require(report not in reviews and report not in work, f"{key} needs a separate review report")
            reviews.add(report)
        lines.extend(["", f"## {key} · {title}", ""])
        for record in stage["work"]:
            lines.append(f"- [{record['gain']}](../../../{record['proof']})")
        lines.append(f"- [ ] {remaining}" if remaining else f"- [x] [Abnahme](../../../{stage['review']['proof']})")
    require(reviews.isdisjoint(work), "Each completed package needs a separate review report")
    return dict(headings), open_items, lines


def report(args):
    proofs, tasks = read_plan()
    state = json.loads((PLAN / "progress.json").read_text(encoding="utf-8"))
    stages, pending, lines = master(state)
    state.pop("architectureV2")
    validate(proofs, state)
    active = pending[0] if pending else None
    if args.command == "focus":
        require(args.item in pending, "Choose an open package from P00 to P10")
        active = args.item
    else:
        require(not args.item and not args.edge, "Use focus ITEM [--edge]")
    path = PLAN / "CHECKLIST.md"
    summary = f"**{len(stages)-len(pending)} von {len(stages)} Paketen abgenommen** · " + (
        "Produktionsfreigabe offen" if pending else "Separate Produktionsentscheidung erforderlich")
    rendered = "\n".join(["# Veyndo · Architektur und Abnahme", "",
        "[Masterplan](MASTERPLAN.md) · [Prüfprotokoll](../../evidence/architecture-v2/README.md)", "",
        summary, "", "Einzelprüfungen zählen erst mit unabhängiger Gesamtabnahme für das jeweilige Paket.",
        *lines, "", "## Historische Abnahme", "",
        "Der frühere Bericht bleibt nachvollziehbar. Seine Freigabe und die 36 Aufgabenpläne gelten nur für den alten Umfang.",
        "", *checklist(proofs, tasks, state).splitlines()[4:]]) + "\n"
    if args.command == "checklist":
        path.write_text(rendered, encoding="utf-8")
        print(rendered.splitlines()[4])
        return
    if args.command == "check":
        require(path.is_file() and path.read_text(encoding="utf-8") == rendered,
                "Update CHECKLIST.md with python3 scripts/commerce_plan.py checklist")
        print("PASS commerce plan structure.", rendered.splitlines()[4])
        return
    if active:
        print("Aktiv ·", active, stages[active])
        print("Offen ·", ", ".join(pending))
        print("Abnahmekriterien · docs/plans/agent-commerce/MASTERPLAN.md")
        print("Nächster Nachweis ·", next(line[6:] for line in lines[lines.index(f"## {active} · {stages[active]}"):] if line.startswith("- [ ] ")))
    else:
        print(summary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", nargs="?", choices=("next", "check", "focus", "checklist"), default="next")
    parser.add_argument("item", nargs="?")
    parser.add_argument("--edge", action="store_true")
    try:
        report(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, AttributeError, StopIteration) as error:
        parser.exit(1, f"Commerce plan: {error}\n")
