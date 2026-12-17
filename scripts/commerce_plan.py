#!/usr/bin/env python3
"""Check Veyndo's implementation order and report the next missing platform capability."""
import argparse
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
    total_proofs = len(ORDER) - 1
    lines = ["# Veyndo · Business Models as Software", "",
             "[Gesamtplan](README.md) · [Umbauplan](UMBAUPLAN.md) · [Prüfbelege](progress.json)", "",
             f"**{len(done)} von {len(tasks)} Paketen** · {count} von {total_proofs} Architekturbeweisen abgenommen"
             f" · {len(state['coverage'])} von {len(PROFILES) * len(CHANNELS)} Bedienwegen geprüft"
             f" · Freigabe {'belegt' if 'Release' in state['reviews'] else 'offen'}", "",
             "Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. "
             "Offene Gesamtprüfungen bleiben auch nach Abschluss der Einzelarbeiten sichtbar."]

    def row(title, record):
        if not record:
            return f"- [ ] {title}"
        return f"- [x] {title} · [Nachweis](../../../{record['proof']})"

    for proof, (title, items, outcome) in proofs.items():
        lines.extend(["", f"## {proof} · {title}", "", outcome, ""])
        for key in items:
            lines.append(row(f"{key} · {tasks[key].splitlines()[0]}", done.get(key)))
        lines.append(row(f"Gesamtabnahme {proof}", state["reviews"].get(proof, {}).get("integrated")))
    lines.extend(["", "## Nachweise für die Bedienwege", ""])
    for profile in PROFILES:
        for channel in CHANNELS:
            key = f"{profile}.{channel}"
            lines.append(row(key, state["coverage"].get(key)))
    return "\n".join(lines) + "\n"


def report(args):
    proofs, tasks = read_plan()
    state = json.loads((PLAN / "progress.json").read_text(encoding="utf-8"))
    active = validate(proofs, state)
    if args.command == "focus":
        require(active and args.item in proofs[active][1], "Outside the current architecture proof")
        if args.edge and active != "Release":
            require(state["blocker"] and state["blocker"]["resume"] == args.item,
                    "Document why this case blocks the architecture proof")
    else:
        require(not args.item and not args.edge, "Use focus ITEM [--edge]")
    path = PLAN / "CHECKLIST.md"
    rendered = checklist(proofs, tasks, state)
    if args.command == "checklist":
        path.write_text(rendered, encoding="utf-8")
        print(rendered.splitlines()[4])
        return
    if args.command == "check":
        require(path.is_file() and path.read_text(encoding="utf-8") == rendered,
                "Update CHECKLIST.md with python3 scripts/commerce_plan.py checklist")
        print("PASS commerce plan structure.", rendered.splitlines()[4])
        return
    if not active:
        print("Alle sechs Architekturbeweise und die Gesamtabnahme sind dokumentiert.")
        return
    title, items, outcome = proofs[active]
    print("Ziel · Ausführbare und frei kombinierbare Geschäftsmodelle für jede Anwendung")
    print("Aktiv ·", active, title)
    print("Abnahme ·", outcome)
    print("Offen ·", " → ".join(p + " " + proofs[p][0] for p in ORDER if p not in state["reviews"]))
    if state["current"]:
        print("Bereits dokumentiert ·", ", ".join(sorted(state["current"])))
    if state["blocker"]:
        print("Begrenzte Ausnahme ·", state["blocker"])
    for key in items:
        if args.item == key or (not args.item and key not in state["current"]):
            print(key, tasks[key].replace("\n", "\n    "))
    print("Die Gesamtabnahme erfordert einen eigenen integrierten Nachweis.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", nargs="?", choices=("next", "check", "focus", "checklist"), default="next")
    parser.add_argument("item", nargs="?")
    parser.add_argument("--edge", action="store_true")
    try:
        report(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, AttributeError, StopIteration) as error:
        parser.exit(1, f"Commerce plan: {error}\n")
