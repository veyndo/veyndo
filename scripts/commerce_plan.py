#!/usr/bin/env python3
"""Check Veyndo's implementation order and report the next missing platform capability."""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / "docs/plans/agent-commerce"
ORDER = "ABCDEFGHIJKL"
CHANNELS = ("agent", "storefront", "admin")
PROFILES = tuple(f"D{i:02}" for i in range(2, 14))


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_plan():
    document = (PLAN / "README.md").read_text(encoding="utf-8")
    headings = re.findall(r"^## ([A-Z]) · (.+)$", document, re.M)
    require("".join(p for p, _ in headings) == ORDER, "Expected phases A through L in order")
    tasks = {}
    section = None
    for line in document.splitlines():
        phase = re.fullmatch(r"## ([A-Z]) · (.+)", line)
        item = re.fullmatch(r"### ([A-Z][0-9]{2}) · (.+)", line)
        if phase:
            section = phase[1]
        if item:
            key = item[1]
            require(key[0] == section and key not in tasks, f"{key} duplicated or misplaced")
            tasks[key] = item[2]
        if line.startswith("**Fähigkeitsgewinn** "):
            key = next(reversed(tasks))
            require("\n" not in tasks[key], f"{key} duplicate outcome")
            tasks[key] += "\n" + line.split(" ", 1)[1]
    require(all("\n" in t for t in tasks.values()), "Every work item needs an outcome")
    for p, count in zip(ORDER, (10, 9, 10, 14, 5, 8, 7, 4, 7, 5, 7, 6)):
        require({f"{p}{i:02}" for i in range(1, count + 1)} <= tasks.keys(), f"{p} scope reduced")
    require(set(PROFILES) <= tasks.keys(), "Missing required business model")
    return dict(headings), tasks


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


def validate(tasks, state):
    require(set(state) == {"reviews", "coverage", "blocker", "current"}, "Unexpected progress format")
    reviews = state["reviews"]
    require(isinstance(reviews, dict) and set(reviews) == set(ORDER[:len(reviews)]),
            "No skipped phases")
    for p, review in reviews.items():
        require(set(review["delivered"]) == {k for k in tasks if k[0] == p},
                f"{p} must cover its complete scope")
        require(review["remaining"] == [], f"{p} has missing capabilities")
        for key, result in review["delivered"].items():
            evidence(result, key)
        evidence(review["integrated"], p + " integrated review")
    coverage = state["coverage"]
    expected = {f"{p}.{channel}" for p in PROFILES for channel in CHANNELS}
    require(isinstance(coverage, dict) and coverage.keys() <= expected, "Unknown model or channel")
    require(not coverage or "J" in reviews, "Integration review starts after J")
    if "K" in reviews:
        require(coverage.keys() == expected, "K requires all 36 model and channel records")
    for key, record in coverage.items():
        evidence(record, key)
        require(record["trace"].strip(), f"{key} needs a reproducible workflow reference")
    active = ORDER[len(reviews):len(reviews) + 1]
    for key, result in state["current"].items():
        require(key in tasks and key[0] == active, f"{key} outside the current phase")
        evidence(result, key)
    exception = state["blocker"]
    if exception is not None:
        require(active and exception["resume"] in tasks and exception["resume"][0] == active,
                "Exception must return to the current phase")
        require(exception["reason"] in ("architecture", "disproof", "explicit_request"),
                "Exception needs a system blocker, disproof or explicit request")
        for field in ("capability", "evidence", "minimal_action"):
            require(exception[field].strip(), f"Exception missing {field}")
    return active


def checklist(titles, tasks, state):
    done = dict(state["current"])
    for review in state["reviews"].values():
        done.update(review["delivered"])
    lines = ["# Umsetzung der modularen Plattform", "",
             "[Gesamtplan](README.md) · [Umbauplan](UMBAUPLAN.md) · [Prüfbelege](progress.json)", "",
             f"**{len(done)} von {len(tasks)} Paketen** · {len(state['reviews'])} von {len(titles)} Phasen abgenommen"
             f" · {len(state['coverage'])} von {len(PROFILES) * len(CHANNELS)} Bedienwegen geprüft", "",
             "Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. "
             "Offene Gesamtprüfungen bleiben auch nach Abschluss der Einzelarbeiten sichtbar."]

    def row(title, record):
        if not record:
            return f"- [ ] {title}"
        return f"- [x] {title} · [Nachweis](../../../{record['proof']})"

    for phase, title in titles.items():
        lines.extend(["", f"## {phase} · {title}", ""])
        for key, desc in tasks.items():
            if key[0] == phase:
                lines.append(row(f"{key} · {desc.splitlines()[0]}", done.get(key)))
        lines.append(row(f"Gesamtabnahme {phase}", state["reviews"].get(phase, {}).get("integrated")))
    lines.extend(["", "## Nachweise für die Bedienwege", ""])
    for profile in PROFILES:
        for channel in CHANNELS:
            key = f"{profile}.{channel}"
            lines.append(row(key, state["coverage"].get(key)))
    return "\n".join(lines) + "\n"


def report(args):
    titles, tasks = read_plan()
    state = json.loads((PLAN / "progress.json").read_text(encoding="utf-8"))
    active = validate(tasks, state)
    if args.command == "focus":
        require(args.item in tasks and args.item[0] == active, "Outside the current phase")
        if args.edge and active != "L":
            require(state["blocker"] and state["blocker"]["resume"] == args.item,
                    "Defer specific work until L or document the blocking assumption")
    else:
        require(not args.item and not args.edge, "Use focus ITEM [--edge]")
    path = PLAN / "CHECKLIST.md"
    rendered = checklist(titles, tasks, state)
    if args.command == "checklist":
        path.write_text(rendered, encoding="utf-8")
        print(rendered.splitlines()[4])
        return
    if args.command == "check":
        require(path.is_file() and path.read_text(encoding="utf-8") == rendered,
                "Update CHECKLIST.md with python3 scripts/commerce_plan.py checklist")
        print(f"PASS commerce plan structure. Reviewed phases: {len(state['reviews'])}/{len(ORDER)}.")
        return
    if not active:
        print("Alle Phasen haben einen dokumentierten Gesamtnachweis.")
        return
    print("Ziel · Modulare Commerce Plattform für beliebige Anwendungen, Menschen und Agenten")
    print("Aktiv ·", active, titles[active])
    section = (PLAN / "README.md").read_text(encoding="utf-8").split(f"## {active} · ", 1)[1]
    print(section.split("\n\n")[1])
    print(section.split("\n\n")[2].replace("**", ""))
    print("Offen ·", " → ".join(p + " " + titles[p] for p in ORDER if p not in state["reviews"]))
    if state["current"]:
        print("Bereits dokumentiert ·", ", ".join(sorted(state["current"])))
    if state["blocker"]:
        print("Begrenzte Ausnahme ·", state["blocker"])
    print("Welche neue allgemeine Fähigkeit entsteht oder welche tragende Annahme wird geprüft?")
    for key, desc in tasks.items():
        if key[0] == active and (args.item == key or (not args.item and key not in state["current"])):
            print(key, desc.replace("\n", "\n    "))
    print("Die Phase bleibt bis zur integrierten Prüfung offen.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", nargs="?", choices=("next", "check", "focus", "checklist"), default="next")
    parser.add_argument("item", nargs="?")
    parser.add_argument("--edge", action="store_true")
    try:
        report(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, AttributeError, StopIteration) as error:
        parser.exit(1, f"Commerce plan: {error}\n")
