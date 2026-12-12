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



def extensions(directory):
    """Use a disposable public test key and independently rebuild a whole mirror."""
    import base64
    source = CASES / "extension.json"
    document = json.loads(source.read_text())
    draft = call(SERVER, "--commerce", "resolve", source)
    assert draft == call(SERVER, "--commerce", "resolve", source)
    assert draft["ready"] and not draft["installed"] and not draft["published"]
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
        extensions(root)
        comparisons(root)
    subprocess.run([sys.executable, ROOT / "scripts/testing/commerce_missions.py"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/mission_demo.py", "--check"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/extension_exchange.py"], cwd=ROOT, check=True)
    subprocess.run([sys.executable, ROOT / "scripts/testing/world_test.py"], cwd=ROOT, check=True)
    print("PASS 7 native packages including 3 businesses, independent digests, lock tampering, 6-step DAG, 2 synthetic replays and negative controls")
