"""Cross-check native program compilation, deterministic package locks and independent CLI verification."""
from copy import deepcopy
import hashlib
import json
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
SERVER = ROOT / "target/debug/veyndo"
CLI = ROOT / "sdks/cli/target/debug/veyndo"
CASES = ROOT / "sdks/cli/examples/commerce"


def call(*args, expected=0):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, timeout=30)
    assert result.returncode == expected, (args, result.stderr)
    return json.loads(result.stdout) if not expected else None


def digest(document):
    raw = json.dumps(document, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    return hashlib.sha256(raw.encode()).hexdigest()


def workspace(directory, document, compiled):
    manifest = compiled["manifest"]
    entities = {e["name"] for e in document["entities"]}
    assert {v["id"] for v in manifest["views"]} == entities
    assert {v["id"] for v in manifest["surfaces"]} == entities
    actions = {a["name"]: a for a in manifest["actions"]}
    assert set(actions) == set(compiled["contract"]["tools"])
    assert {name for name, a in actions.items() if a["mcp"]} == {"list_plans"}
    for entity in entities:
        assert actions[f"list_{entity}"]["permission"] == document["readPermission"]
        assert actions[f"save_{entity}"]["permission"] == document["writePermission"]
        assert compiled["contract"]["tools"][f"save_{entity}"]["risk"] == "high"

    # Independently contradict each declared lifecycle example and try an unknown grant.
    for index in range(len(document["transitions"]) + 1):
        changed = deepcopy(document)
        if index < len(document["transitions"]):
            case = changed["transitions"][index]
            case["allowed"] = not case["allowed"]
        else:
            changed["agentReads"].append("unknown_entity")
        bad = directory / "bad.json"
        bad.write_text(json.dumps(changed))
        call(SERVER, "--commerce", "package", bad, expected=2)
        bad.unlink()


def business(directory, document, compiled):
    release = compiled["business"]
    assert digest(release) == compiled["lock"]["business"]
    assert len(release["offers"]) == len(document["offers"])
    for row, offer in zip(release["offers"], document["offers"]):
        assert row["guide"]["fields"]["product_id"] == row["product"]["id"] == offer["id"]
        assert row["priceProbe"]["quantity"] == offer["minimum"]
        assert row["priceProbe"]["grossMinor"] == offer["minimum"] * offer["priceMinor"]
    expected, checks = set(), 0
    if document["publicAgentRead"]:
        expected.add("list_entries")
    for p in document["processes"]:
        n = len(p["states"])
        checks += n * (1 + n + sum(f["immutable"] for f in p["fields"]))
        if p["agentRead"]:
            expected.add("list_" + p["id"])
    assert checks == release["lifecycleChecks"]
    actions = compiled["manifest"]["actions"]
    assert {a["name"] for a in actions if a["mcp"]} == expected
    assert set(compiled["manifest"]["intelligence"]["tools"]) == expected
    for change in ("duplicate", "dangling", "unreachable", "permissions", "zero"):
        candidate = deepcopy(document)
        if change == "duplicate":
            candidate["offers"].append(dict(candidate["offers"][0], id="another_product"))
        elif change == "dangling":
            candidate["processes"][0]["fields"][0]["reference"] = "missing_entity"
        elif change == "unreachable":
            candidate["processes"][0]["states"][0]["next"] = []
        elif change == "permissions":
            candidate["permissions"] = ["service.call"]
        else:
            candidate["offers"][0]["minimum"] = 0
        bad = directory / "bad.json"
        bad.write_text(json.dumps(candidate))
        call(SERVER, "--commerce", "package", bad, expected=2)
        bad.unlink()


def package(directory, name):
    source = CASES / f"{name}.json"
    if not source.exists():
        source = CASES.parent / "business" / source.name
    document = json.loads(source.read_text())
    compiled = call(SERVER, "--commerce", "package", source)
    assert compiled == call(SERVER, "--commerce", "package", source)
    assert compiled["installed"] is False
    directory.mkdir()
    if name == "workspace":
        workspace(directory, document, compiled)
    if document.get("format") == 3:
        business(directory, document, compiled)
        trial = call(SERVER, "--commerce", "trial", source, ROOT / "fixtures/demo-settings.json")
        assert trial["report"]["passed"] and trial["storage"] == "memory"
        assert trial["restarts"] == trial["dispatched"] == 3 * len(document["offers"])
        assert len(trial["report"]["checks"]) == len(document["offers"])
        assert "token" not in json.dumps(trial) and not trial["database"]
        assert trial == call(SERVER, "--commerce", "trial", source, ROOT / "fixtures/demo-settings.json")
    lock = compiled["lock"]
    for key, value in (("source", document), ("manifest", compiled["manifest"]), ("contract", compiled["contract"])):
        assert digest(value) == lock[key], key
    for key, value in (("commerce.source", document), ("commerce.lock", lock),
                       ("manifest", compiled["manifest"]), ("contract", compiled["contract"])):
        (directory / f"{key}.json").write_text(json.dumps(value))
    receipt = call(SERVER, "--check-app", directory / "manifest.json", directory / "contract.json")
    assert receipt["manifestDigest"] == lock["manifestDigest"] and receipt["contractChecked"]
    if "business" in compiled:
        release = directory / "business.json"
        call(CLI, "commerce", "verify", directory, expected=6)
        tampered = deepcopy(compiled["business"])
        tampered["offers"][0]["product"]["commerce"]["price"] = 0.01
        release.write_text(json.dumps(tampered))
        call(CLI, "commerce", "verify", directory, expected=6)
        release.write_text(json.dumps(compiled["business"]))
    assert call(CLI, "commerce", "verify", directory) == lock
    call(CLI, "--json", "app", "validate", "--offline", directory)
    changed = compiled["manifest"]
    changed["permissions"].append("service.call")
    (directory / "manifest.json").write_text(json.dumps(changed))
    call(CLI, "commerce", "verify", directory, expected=6)
    call(CLI, "app", "validate", "--offline", directory, expected=6)


def program(directory):
    source = CASES / "operations.json"
    document = json.loads(source.read_text())
    report = call(SERVER, "--commerce", "compile", source)
    assert report["executed"] is False and not report["sandboxEligible"]
    assert [step["dependencies"] for step in report["steps"]] == [[], [], [0], [1], [], [4]]
    assert "modelCall" in report["effects"] and "orders.write" in report["permissions"]
    assert "order_one" not in json.dumps(report)
    # Both revisions are integers. The source clock cannot stand in for the order clock.
    document["steps"][2]["bindings"][1]["from"] = 1
    bad = directory / "invalid.json"
    bad.write_text(json.dumps(document))
    call(SERVER, "--commerce", "compile", bad, expected=2)
    for name in ("quote", "offer"):
        plan, results = CASES / f"{name}.json", CASES / f"{name}_results.json"
        report = call(SERVER, "--commerce", "replay", plan, results)
        rows = json.loads(results.read_text())
        assert report["syntheticResultsChecked"] == len(rows) and report["sandboxEligible"]
        assert rows[0]["token"] not in json.dumps(report)
        rows[1]["id"] = "different_cart"
        bad.write_text(json.dumps(rows))
        call(SERVER, "--commerce", "replay", plan, bad, expected=2)



def synthesis(directory):
    """Ask the live registry for every operation without prescribing any steps or business data."""
    registry = {row["name"]: row for row in call(SERVER, "--operation-contracts")["operations"]}
    intent, program = directory / "intent.json", directory / "derived.json"
    planned = chained = 0
    for name in sorted(registry):
        doc = {"format": 6, "scope": "test", "calls": [name], "maxCalls": 8}
        intent.write_text(json.dumps(doc))
        result = call(SERVER, "--commerce", "derive", intent)
        assert not result["executed"] and not result["diagnostics"]["truncated"], name
        if result["selected"] is None:
            d = result["diagnostics"]
            assert result["lock"] is None
            assert len(result["choices"]) > 1 or d["missing"] or d["cycles"] or d["overBudget"] or d["rejected"], name
            continue
        planned += 1
        choice = result["choices"][result["selected"]]
        proof = choice["proof"]
        assert proof["digest"] == digest([1, "test", choice["stamps"], proof["outputs"]])
        assert proof["outputs"] == [{"need": {"call": name}, "from": name}]
        program.write_text(json.dumps(choice["program"]))
        compiled = call(SERVER, "--commerce", "compile", program)
        assert not compiled["unresolved"] and compiled["digest"] == choice["report"]["digest"]
        prior = set()
        for step in choice["program"]["steps"]:
            contract = registry[step["name"]]
            assert contract["readOnly"] and not contract["facts"]["writes"]
            assert set(contract["facts"]["requires"]) <= prior and step["name"] not in prior
            prior.add(step["name"])
        chained += len(prior) > 1
    assert planned > 0
    print(f"PASS {len(registry)} registry goals, {planned} compiled from empty arguments and read access only, {chained} composite")


def invocation_changes(directory):
    """Compare every forward graph on four ordered calls with a separate reachability calculation."""
    path = directory / "instances.json"
    names = ["@west", "@east", "@north", "@south"]  # Deliberately different from lexical order.
    possible = [(parent, child) for index, child in enumerate(names) for parent in names[:index]]

    def plan(program):
        path.write_text(json.dumps(program))
        result = call(SERVER, "--commerce", "derive", path)
        assert result["selected"] == 0 and not result["executed"], result.get("diagnostics")
        return result["choices"][0]

    for mask in range(1 << len(possible)):
        edges = [edge for bit, edge in enumerate(possible) if mask & (1 << bit)]
        nodes = {key: {"operation": "knowledge.source.detail", "revision": 1,
                       "after": [start for start, end in edges if end == key]} for key in names}
        original = {"format": 6, "scope": "test", "maxCalls": 4, "calls": names,
                    "instances": nodes, "arguments": {key: {"id": key[1:]} for key in names}}
        base = plan(original)
        assert set(base["stamps"]) == set(names)
        steps = base["report"]["steps"]
        for step in steps:
            dependencies = {steps[i]["instance"] for i in step["dependencies"]}
            assert dependencies == set(nodes[step["instance"]]["after"])
        for pivot in names:
            affected = {pivot}
            for start, end in edges:
                if start in affected:
                    affected.add(end)
            changed = deepcopy(original)
            changed["previous"] = base["stamps"]
            changed["instances"][pivot]["revision"] += 1
            new = plan(changed)
            assert set(new["changed"]) == affected, (mask, pivot, new["changed"], affected)
            assert {k for k in names if base["stamps"][k] != new["stamps"][k]} == affected
    print("PASS 64 ordered invocation graphs, 256 changes matched independent downstream reachability")


def inferred_dependencies(directory):
    """Discover the typed output vocabulary from the export. Every write stays offline."""
    registry = call(SERVER, "--operation-contracts")["operations"]
    writes = sorted(o["name"] for o in registry if not o["readOnly"] or o["facts"]["writes"])
    goals = []
    for op in registry:
        if op["facts"]["requires"] or op["ports"]["inputs"]:
            goals.append({"calls": [op["name"]]})
        groups = {}
        for path, semantic in op["ports"]["outputs"].items():
            node = op.get("outputSchema", {})
            for segment in path[1:].split("/"):
                if segment not in node.get("required", []):
                    break
                node = node["properties"][segment]
            else:
                if node.get("type") in ("integer", "string"):
                    groups.setdefault(semantic.split(".")[0], {})[semantic] = node["type"]
        for bundle in groups.values():
            if {"resources": [bundle]} not in goals:
                goals.append({"resources": [bundle]})
    path = directory / "obligations.json"
    def derive(doc):
        path.write_text(json.dumps(doc))
        return call(SERVER, "--commerce", "derive", path)
    composite = resource = 0
    for target in goals:
        doc = dict(target, format=6, scope="test", maxCalls=8, allowWrites=writes)
        report = derive(doc)
        assert not report["executed"]
        if report["selected"] is None:
            continue
        choice = report["choices"][report["selected"]]
        steps = choice["program"]["steps"]
        resource += "resources" in target
        if not any(step["bindings"] for step in steps):
            continue
        composite += 1
        assert derive(dict(doc, maxCalls=len(steps)-1))["selected"] is None
        again = derive(dict(doc, previous=choice["stamps"]))
        assert again["lock"] == report["lock"] and not again["choices"][again["selected"]]["changed"]
        other = derive(dict(doc, previous=choice["stamps"], scope="other"))
        assert set(other["choices"][other["selected"]]["changed"]) == set(choice["stamps"])
        path.write_text(json.dumps(choice["program"]))
        assert call(SERVER, "--commerce", "compile", path)["digest"] == choice["report"]["digest"]
    assert composite and resource
    print(f"PASS {len(goals)} dependency and resource queries with offline write planning, {composite} with typed dataflow, {resource} by result type")


def extensions(directory):
    """Use a disposable public test key and independently rebuild a whole mirror."""
    import base64
    source = CASES / "extension.json"
    document = json.loads(source.read_text())
    draft = call(SERVER, "--commerce", "resolve", source)
    assert draft == call(SERVER, "--commerce", "resolve", source)
    assert draft["ready"] and not draft["installed"] and not draft["published"]
    proof = draft["lock"]["derivation"]["proof"]
    assert [node["id"] for node in proof["nodes"]] == draft["lock"]["order"]
    assert proof["nodes"][1]["inputs"][0]["from"] == proof["nodes"][0]["id"]
    assert draft["lock"]["acceptance"] == digest(document["checks"])
    assert draft["lock"]["order"] == ["collective_quality", "collective_dispatch"]
    metadata, module, keys, request = (directory / (name + ".json") for name in ("metadata", "module", "keys", "request"))
    metadata.write_text(json.dumps({"publisher": "collective", "keyId": "first", "license": "MIT",
                                   "host": ">=0.1.0, <2", "upgradeNotes": "Initial version"}))
    document["mirror"] = []
    for item in document["modules"]:
        module.write_text(json.dumps(item))
        signed = json.loads(subprocess.check_output([SERVER, "--commerce", "sign", module, metadata],
                            input=base64.b64encode(bytes(range(32))), timeout=30))
        keys.write_text(json.dumps(signed["publisherKeys"]))
        document["mirror"].append(signed["bundle"])
    request.write_text(json.dumps(document))
    report = call(SERVER, "--commerce", "resolve", request, keys)
    assert report["ready"] and report["lock"]["bindings"] == draft["lock"]["bindings"]
    assert report["lock"]["source"] == digest(document)
    for proposal, entry in zip(report["modules"], document["mirror"]):
        assert proposal["origin"]["kind"] == "registry"
        assert entry["lock"]["workspace"] == digest(proposal["workspace"])
    call(SERVER, "--commerce", "resolve", request, expected=2)
    for key in ("signature", "contractSignature", "manifestSignature"):
        changed = deepcopy(document)
        changed["mirror"][0][key] = "AAAA"
        request.write_text(json.dumps(changed))
        call(SERVER, "--commerce", "resolve", request, keys, expected=2)
    changed = deepcopy(document)
    changed["mirror"][1]["source"]["agentRead"] = False
    request.write_text(json.dumps(changed))
    call(SERVER, "--commerce", "resolve", request, keys, expected=2)
    print("PASS 2 signed modules, replayed locks, denied revoked key and 4 tampered bundles")



def comparisons(directory):
    """Check original TRANSCEND output using the native host without needing upstream at test time."""
    for name in ('shopware', 'woocommerce', 'magento'):
        fixture = ROOT / 'evaluations/portability' / name
        origin, plan, manifest, cases = [fixture / (key+'.json') for key in ('origin', 'plan', 'manifest', 'cases')]
        report = call(SERVER, '--commerce', 'compare', origin, plan, manifest, cases)
        assert report['casesMatch'] and report['nativeManifestValidated']
        assert not report['sourceRuntimeExecuted'] and not report['installationAllowed']
        assert report['equivalence'] == 'unverified' and report['unresolved']
        assert report == call(SERVER, '--commerce', 'compare', origin, plan, manifest, cases)
        control = directory / 'comparison.json'
        suite = json.loads(cases.read_text())
        suite['cases'][0]['expected'] = {'accepted': False}
        control.write_text(json.dumps(suite))
        mismatch = call(SERVER, '--commerce', 'compare', origin, plan, manifest, control)
        assert not mismatch['casesMatch'] and mismatch['lock'] != report['lock']
        suite = json.loads(cases.read_text())
        suite['permissions'].append('service.call')
        control.write_text(json.dumps(suite))
        blocked = call(SERVER, '--commerce', 'compare', origin, plan, manifest, control)
        assert any(row['reason'] == 'permissionDifference' for row in blocked['unresolved'])
        suite['sourceTree'] = '0' * 64
        control.write_text(json.dumps(suite))
        call(SERVER, '--commerce', 'compare', origin, plan, manifest, control, expected=2)
        translation = json.loads(plan.read_text())
        translation['steps'].append(translation['steps'][0])
        translation['summary']['auto'] += 1
        control.write_text(json.dumps(translation))
        call(SERVER, '--commerce', 'compare', origin, control, manifest, cases, expected=2)
    print("PASS 3 TRANSCEND projections, semantic differences, changed permissions, source and duplicate nodes")


if __name__ == "__main__":
    with TemporaryDirectory() as folder:
        root = Path(folder)
        for capability in ("workspace", "furniture", "wholesale", "subscription",
                           "studio_oak", "trade_roast", "camera_exchange"):
            package(root / capability, capability)
        program(root)
        synthesis(root)
        invocation_changes(root)
        inferred_dependencies(root)
        extensions(root)
        comparisons(root)
    subprocess.run([sys.executable, ROOT / "scripts/testing/commerce_missions.py"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/mission_demo.py", "--check"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/extension_exchange.py"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/world_test.py"], cwd=ROOT, check=True)
    print("PASS 7 native packages including 3 businesses, independent digests, lock tampering, 6-step DAG, 2 synthetic replays and negative controls")
