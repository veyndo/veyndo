#!/usr/bin/env python3
"""Check Veyndo Unified Masterplan V5 phase order, anti-shortcut proof fields, and archived V2/V3/V4 integrity."""
import argparse
import hashlib
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PLAN = ROOT / "docs/plans/agent-commerce"
ORDER = ("P0", "P1", "P2", "P3", "P4", "P5", "P6")
GATES = ("V5_G0", "V5_G1", "V5_G2", "V5_G3", "V5_G4", "V5_G5", "V5_G6")
PHASE_GATES = dict(zip(ORDER, GATES, strict=True))
REQUIRED_RECORD_FIELDS = (
    "gain",
    "existingOwner",
    "productionCaller",
    "implementation",
    "proof",
    "realVerification",
    "negativeControl",
    "honestScope",
)
VALID_ROOTS = (
    "src",
    "components",
    "crates",
    "extensions",
    "frontend",
    "sdks",
    "docs",
    "scripts",
    "migrations",
    "profiles",
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_plan():
    document = (PLAN / "MASTERPLAN.md").read_text(encoding="utf-8")
    pattern = re.compile(
        r"^### (P[0-6]) · (.+?)\n\n\*\*Gate\*\* (V5_G[0-6])\n\n\*\*Arbeitspakete\*\* (.+?)\n\n\*\*Abnahme\*\* (.+)$",
        re.M,
    )
    matches = pattern.findall(document)
    require(tuple(m[0] for m in matches) == ORDER, "Expected V5 phases P0..P6")
    phases = {}
    all_items = []
    for phase_id, title, gate, items_raw, acceptance in matches:
        require(PHASE_GATES[phase_id] == gate, f"{phase_id} gate mismatch {gate}")
        items = items_raw.split()
        require(items, f"{phase_id} has no work items")
        phases[phase_id] = {
            "title": title,
            "gate": gate,
            "items": items,
            "acceptance": acceptance,
        }
        all_items.extend(items)
    require(len(all_items) == len(set(all_items)), "Duplicate work item across phases")
    return phases


def _check_repo_file(val, key, field):
    path = (ROOT / val).resolve()
    require(
        ROOT in path.parents and path.is_file() and path.stat().st_size > 0,
        f"{key} missing file for {field}: {val}",
    )
    parts = path.relative_to(ROOT).parts
    require(
        not any(p in (".git", "node_modules", "target") for p in parts),
        f"{key} evidence must belong to source repository",
    )
    return path, parts


def _reject_test_caller(val, parts, key):
    name = parts[-1].lower()
    is_test = (
        "tests" in parts
        or name.endswith("_test.rs")
        or name.endswith("_tests.rs")
        or ".test." in name
        or ".spec." in name
    )
    require(
        not is_test,
        f"{key} productionCaller cannot be a test file: {val}",
    )


def evidence_record(record, key):
    require(isinstance(record, dict), f"{key} must be an object")
    for field in REQUIRED_RECORD_FIELDS:
        val = record.get(field)
        require(isinstance(val, str) and val.strip(), f"{key} missing {field}")
        if field in ("gain", "realVerification", "negativeControl", "honestScope"):
            continue
        path, parts = _check_repo_file(val, key, field)
        if field == "proof":
            require(
                path.name not in ("commerce_plan.py", "progress.json") and PLAN not in path.parents,
                f"{key} needs separate evidence file",
            )
        else:
            require(parts[0] in VALID_ROOTS, f"{key} invalid {field} root: {val}")
            if field == "productionCaller":
                _reject_test_caller(val, parts, key)


def gate_evidence_record(record, phase_id, gate):
    evidence_record(record, f"{phase_id}/{gate}")
    commit = record.get("commit", "")
    pg_ver = record.get("postgresVersion", "")
    sha = record.get("proofSha256", "")
    require(bool(re.fullmatch(r"[0-9a-f]{40}", commit)), f"{gate} requires 40-char git commit hash")
    require(isinstance(pg_ver, str) and pg_ver.strip(), f"{gate} requires postgresVersion")
    proof_path = (ROOT / record["proof"]).resolve()
    actual_sha = hashlib.sha256(proof_path.read_bytes()).hexdigest()
    require(sha == actual_sha, f"{gate} proofSha256 mismatch for {record['proof']}")


def validate(phases, state):
    expected_keys = {
        "version",
        "baselineCommit",
        "v2HistoricalWithdrawn",
        "v3FrozenArchive",
        "v4FrozenArchive",
        "gates",
        "current",
        "blocker",
    }
    require(set(state) == expected_keys, f"Unexpected V5 progress format: {sorted(state)}")
    require(state["version"] == 5, "Expected Masterplan V5 progress version=5")
    require(state["v2HistoricalWithdrawn"] is True, "V2 100% claim must remain explicitly withdrawn")
    require(bool(re.fullmatch(r"[0-9a-f]{40}", state["baselineCommit"])), "Invalid baselineCommit")
    for archive_key in ("v3FrozenArchive", "v4FrozenArchive"):
        archive = (ROOT / state[archive_key]).resolve()
        require(ROOT in archive.parents and archive.is_file(), f"Missing archive snapshot: {state[archive_key]}")

    gates = state["gates"]
    require(isinstance(gates, dict) and set(gates) <= set(ORDER), "Unknown phase in gates")
    require(set(gates) == set(ORDER[: len(gates)]), "No skipped phases allowed")

    for phase_id, gate_data in gates.items():
        gate_code = phases[phase_id]["gate"]
        require(gate_data.get("gate") == gate_code, f"{phase_id} expected gate {gate_code}")
        require(set(gate_data["delivered"]) == set(phases[phase_id]["items"]), f"{phase_id} must cover all work items")
        require(gate_data.get("remaining") == [], f"{phase_id} has remaining items")
        for key, rec in gate_data["delivered"].items():
            evidence_record(rec, key)
        gate_evidence_record(gate_data["integrated"], phase_id, gate_code)

    active = ORDER[len(gates)] if len(gates) < len(ORDER) else None
    for key, rec in state["current"].items():
        require(active and key in phases[active]["items"], f"{key} outside active phase {active}")
        evidence_record(rec, key)

    blocker = state["blocker"]
    if blocker is not None:
        require(active and blocker.get("resume") in phases[active]["items"], "Blocker must point to active phase item")
        require(blocker.get("reason") in ("architecture", "disproof", "explicit_request"), "Invalid blocker reason")
        for field in ("capability", "evidence", "minimal_action"):
            require(isinstance(blocker.get(field), str) and blocker[field].strip(), f"Blocker missing {field}")
    return active


def checklist(phases, state):
    done = dict(state["current"])
    for gate_data in state["gates"].values():
        done.update(gate_data["delivered"])
    accepted = len(state["gates"])
    total_items = sum(len(p["items"]) for p in phases.values())
    status_label = "Verified" if accepted == len(ORDER) else "InProgress" if done else "Planned"
    lines = [
        "# Veyndo · Unified Masterplan V5 Checkliste",
        "",
        "[Masterplan V5](MASTERPLAN.md) · [README](README.md) · [Prüfbelege](progress.json) · [V4-Archiv](../../evidence/architecture-v4/README.md) · [V3-Archiv](../../evidence/architecture-v3/README.md) · [V2-Archiv](../../evidence/architecture-v2/README.md)",
        "",
        f"**{accepted} von {len(ORDER)} Phasen abgenommen** · **{len(done)} von {total_items} Arbeitspaketen** · Status: {status_label}",
        "",
        "Aus `progress.json` mit `python3 scripts/commerce_plan.py checklist` erzeugt. Jedes abgehakte Arbeitspaket erfordert alle 8 Anti-Halbgar-Nachweisfelder (`existingOwner`, `productionCaller`, `implementation`, `proof`, `realVerification`, `negativeControl`, `honestScope`, `gain`). V2 bleibt zurückgezogen; V3 (`v3-progress.json`) und V4 (`v4-progress.json`) bleiben archiviert.",
    ]

    def row(title, record):
        if not record:
            return f"- [ ] {title}"
        return f"- [x] {title} · Eigentümer `{record['existingOwner']}` · [Nachweis](../../../{record['proof']})"

    for phase_id in ORDER:
        p = phases[phase_id]
        lines.extend(["", f"## {phase_id} · {p['title']} (Gate {p['gate']})", "", p["acceptance"], ""])
        for item in p["items"]:
            lines.append(row(item, done.get(item)))
        lines.append(row(f"Gate {p['gate']} Gesamtabnahme", state["gates"].get(phase_id, {}).get("integrated")))

    return "\n".join(lines) + "\n"


def report(args):
    phases = read_plan()
    state = json.loads((PLAN / "progress.json").read_text(encoding="utf-8"))
    active = validate(phases, state)
    if args.command == "focus":
        require(active and args.item in phases[active]["items"], "Outside active V5 phase")
        if args.edge:
            require(state["blocker"] and state["blocker"]["resume"] == args.item, "Document blocker first")
    else:
        require(not args.item and not args.edge, "Use focus ITEM [--edge]")
    path = PLAN / "CHECKLIST.md"
    rendered = checklist(phases, state)
    if args.command == "checklist":
        path.write_text(rendered, encoding="utf-8")
        print(rendered.splitlines()[4])
        return
    if args.command == "check":
        require(
            path.is_file() and path.read_text(encoding="utf-8") == rendered,
            "Update CHECKLIST.md with python3 scripts/commerce_plan.py checklist",
        )
        print("PASS commerce plan V5 structure.", rendered.splitlines()[4])
        return
    if not active:
        print("Alle 7 V5-Phasen (V5_G0–V5_G6) sind abgenommen.")
        return
    p = phases[active]
    print("Ziel · Ein Veyndo auf dem ökonomischen Microkernel (Unified Masterplan V5)")
    print("Aktiv ·", active, p["title"], f"(Gate {p['gate']})")
    print("Abnahme ·", p["acceptance"])
    print("Offen ·", " -> ".join(f"{pid} ({phases[pid]['gate']})" for pid in ORDER if pid not in state["gates"]))
    if state["current"]:
        print("Bereits dokumentiert ·", ", ".join(sorted(state["current"])))
    if state["blocker"]:
        print("Blocker ·", state["blocker"])
    for item in p["items"]:
        if args.item == item or (not args.item and item not in state["current"]):
            print(" ", item)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", nargs="?", choices=("next", "check", "focus", "checklist"), default="next")
    parser.add_argument("item", nargs="?")
    parser.add_argument("--edge", action="store_true")
    try:
        report(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, AttributeError, StopIteration) as error:
        raise SystemExit(f"FAIL commerce plan V5: {error}") from error
