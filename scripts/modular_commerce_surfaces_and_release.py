#!/usr/bin/env python3
"""Live PostgreSQL, HTTP, MCP, Built Frontend, Handover and CLI verification for P1.1a, P1.1b, P1.2 and Release."""
import concurrent.futures
import copy
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
BASE = os.environ.get("BASE_URL", "http://127.0.0.1:8787")
CLI_BIN = ROOT / "sdks" / "cli" / "target" / "debug" / "veyndo"
CORE_PROFILES = [
    "physical-goods",
    "digital-access",
    "rental",
    "subscription",
    "usage-billing",
    "combined-messdienst",
]
DERIVED_PROFILES = [
    "booking-capacity",
    "services",
    "membership-access",
    "b2b-contract",
    "negotiated-deal",
    "marketplace",
]
CHANNELS = ["agent", "storefront", "admin"]
checks = []


def check(name):
    checks.append(name)
    print("PASS", name, flush=True)


def req(path, body=None, headers=None, method=None, expected=200):
    data = None if body is None else json.dumps(body).encode()
    r = urllib.request.Request(
        BASE + path,
        data=data,
        headers={"Content-Type": "application/json", **(headers or {})},
        method=method or ("POST" if body is not None else "GET"),
    )
    try:
        with urllib.request.urlopen(r, timeout=100 if path == "/api/auth/register" else 30) as resp:
            status = resp.status
            payload = json.load(resp)
    except urllib.error.HTTPError as e:
        status = e.code
        try:
            payload = json.load(e)
        except Exception:
            payload = {"raw": e.read().decode("utf-8", errors="replace")}
    assert status == expected, (path, status, expected, str(payload)[:300])
    return payload


def run_cli(*args):
    assert CLI_BIN.exists(), f"Build CLI binary first: cargo build --manifest-path sdks/cli/Cargo.toml"
    out = subprocess.check_output(
        [str(CLI_BIN), *args],
        cwd=ROOT,
        text=True,
        stderr=subprocess.STDOUT,
    )
    return out


def document(path, headers):
    with urllib.request.urlopen(urllib.request.Request(BASE + path, headers=headers), timeout=15) as result:
        body = result.read()
        assert "text/html" in result.headers["content-type"]
        policy = result.headers["content-security-policy"]
        assert "sandbox allow-scripts" in policy and "allow-same-origin" not in policy
        assert "connect-src 'none'" in policy and "form-action 'none'" in policy
        assert hashlib.sha256(body).hexdigest() == result.headers["x-artifact-digest"]
        return body


def releases(auth_a, auth_b):
    design = "/api/merchant/commerce/design/"
    public = {"x-tenant": auth_a["x-tenant"]}
    live = "/store-api/commerce/experience/combined-messdienst"
    request = {"profileId": "combined-messdienst", "brandName": "NordMess", "directionId": "editorial",
               "regionPatches": {"hero": "nordmess-hero-custom-v1"}}
    p = req(design + "preview", request, auth_a)
    assert p["metadata"]["direction"]["regionOverrides"]["hero"] == "nordmess-hero-custom-v1"
    before = document(p["previewUrl"], auth_a)
    assert hashlib.sha256(before).hexdigest() == p["artifactDigest"]
    req(p["previewUrl"], headers=auth_b, expected=404)
    req(live, headers=public, expected=404)
    req(design + "approve", dict(p, artifactDigest="0" * 64), auth_a, expected=409)
    req(design + "approve", dict(p, environment="staging"), auth_a, expected=409)
    approved = req(design + "approve", p, auth_a)
    req(design + "publish", dict(approved, approvalId="wrong"), auth_a, expected=409)
    req(design + "publish", approved, auth_b, expected=404)

    def publish(_):
        try:
            with urllib.request.urlopen(urllib.request.Request(BASE + design + "publish",
                    data=json.dumps(approved).encode(), headers={**auth_a, "Content-Type": "application/json"}),timeout=15) as result:
                return result.status
        except urllib.error.HTTPError as error:
            return error.code
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        assert sorted(pool.map(publish, range(2))) == [200, 409]
    assert document(live, public) == before
    assert document(live + "?shop=" + auth_a["x-tenant"] + "&digest=" + p["artifactDigest"], {}) == before
    req(live + "?shop=" + auth_b["x-tenant"], headers=public, expected=400)
    req(live + "?digest=wrong", headers=public, expected=409)
    req(live, headers={"x-tenant":auth_b["x-tenant"]}, expected=404)
    p2 = req(design + "preview", dict(request,brandName="Other"), auth_a)
    req(design + "publish",req(design + "approve",p2,auth_a),auth_a)
    assert document(live, public) != before
    review = req(design + "review/" + p["revision"], headers=auth_a)
    assert review["rollback"] and review["generation"] == 3
    req(design + "rollback",req(design + "approve",review,auth_a),auth_a)
    req(design + "publish", approved, auth_a, expected=409)
    assert document(live,public) == before
    check("Exact preview, opaque document, cross-tenant denial, concurrent publish CAS and rollback")

    handover = "/api/merchant/commerce/handover/"
    key = req("/api/workspace/integrations", {"name":"Synthetic bounded agent","permissions":["assistant.use","catalog.read"],
        "expiresInDays":1,"agentBudget":{"provider":"ollama","model":"fixture-agent","tokens":1000,
        "costMicros":1000,"pricePerMillionMicros":1000}}, auth_a)
    agent = dict(public, Authorization="Bearer " + key["key"])
    rpc = {"jsonrpc":"2.0","id":1,"method":"tools/list"}
    req("/mcp",rpc,agent)
    req(design + "approve", p, agent, expected=403)
    bundle = req(handover + "export", {"profileId":p["profileId"],"artifactDigest":p["artifactDigest"],
        "revokeAgentKeys":[key["id"]]},auth_a)
    assert bundle["revokedAgentKeys"] == 1 and key["key"] not in json.dumps(bundle)
    req("/mcp",rpc,agent,expected=401)
    target = req(handover+"import",bundle,auth_b)
    assert document(target["preview"]["previewUrl"],auth_b) == before
    other = {"x-tenant":auth_b["x-tenant"]}
    req(live,headers=other,expected=404)
    req(design+"publish",req(design+"approve",target["preview"],auth_b),auth_b)
    assert document(live,other) == before
    check("Revoke real planning identity, import signed artifact privately and reapprove under second operator")


def generated_handover(auth_a, auth_b):
    """Bundle actual React source, compare bytes after promotion and private import."""
    import tempfile
    design = "/api/merchant/commerce/design/"
    handover = "/api/merchant/commerce/handover/"
    profile = "combined-messdienst"
    plan = req(design + "plan", {"profileId":profile, "brandName":"NordMess"}, auth_a)
    with tempfile.TemporaryDirectory() as tmp:
        source = pathlib.Path(tmp) / "plan.json"
        output = pathlib.Path(tmp) / "artifact.json"
        source.write_text(json.dumps(plan))
        subprocess.run(["node", "frontend/scripts/experience.mjs", source, "editorial", output], check=True, cwd=ROOT)
        build = json.loads(output.read_text())
    expected = build["html"].encode()
    req(design + "preview", dict(build, html=build["html"] + "!"), auth_a, expected=400)
    preview = req(design + "preview", build, auth_a)
    assert document(preview["previewUrl"], auth_a) == expected
    approved = req(design + "approve", preview, auth_a)
    deployed = req(design + "publish", approved, auth_a)
    assert document(deployed["url"], {}) == expected
    package = req(handover + "export", {"profileId":profile, "artifactDigest":preview["artifactDigest"]}, auth_a)
    target = req(handover + "import", package, auth_b)
    assert document(target["preview"]["previewUrl"], auth_b) == expected
    assert target["preview"]["metadata"]["source"] == build["source"]
    check("React artifact, binding manifest and editable source survive signed transfer byte-for-byte")


def transfer(auth_a, auth_b):
    root = "handover-custom-bundle"
    child = {"id":"handover-sub-usage","version":"1.0.0",
             "parameters":{"period":{"valueType":"string","unit":"calendar_period","required":True,"default":"month"}},
             "entries":[{"kind":"capability","entryId":"meter","capability":"pricing.quote","version":"^1.0.0"}],
             "exports":["meter"]}
    parent = {"id":root,"version":"1.0.0","entries":[
        {"kind":"capability","entryId":"fulfil","capability":"orders.fulfilment","version":"^1.0.0"},
        {"kind":"sub_model","instanceId":"u","modelId":child["id"],"version":"^1.0.0","bindings":{"period":"month"}}],
        "exports":["fulfil","u::meter"]}
    compile_url = "/api/merchant/commerce/models/compile"
    req(compile_url,{"rootId":root,"definitions":[parent,child]},auth_a)
    unrelated = dict(child,id="unrelated")
    req(compile_url,{"rootId":unrelated["id"],"definitions":[unrelated]},auth_a)
    handover = "/api/merchant/commerce/handover/"
    exported = req(handover+"export",{"profileId":root},auth_a)
    assert {d["id"] for d in exported["definitions"]} == {root,child["id"]}
    changed = copy.deepcopy(exported)
    next(d for d in changed["definitions"] if d["id"] == root)["entries"][1]["bindings"]["period"] = "year"
    req(handover+"import",changed,auth_b,expected=400)
    req(handover+"import",dict(exported, digest="0"*64),auth_b,expected=400)
    req(handover+"import",dict(exported, signature="invalid"),auth_b,expected=400)
    req(handover+"import",{"profile":exported["profile"],"definitions":[],"containsSecrets":False},auth_b,expected=400)
    imported = req(handover+"import",exported,auth_b)
    assert imported["importedTenant"] == auth_b["x-tenant"] and imported["importedDefinitions"] == 2
    assert imported["digest"] == exported["digest"]
    assert req(handover+"export",{"profileId":root},auth_b)["digest"] == exported["digest"]
    changed_defs = changed["definitions"]
    req(compile_url,{"rootId":root,"definitions":changed_defs},auth_b,expected=409)
    assert req(handover+"export",{"profileId":root},auth_b)["digest"] == exported["digest"]
    custom = req("/store-api/commerce/tasks/"+root,headers={"x-tenant":auth_b["x-tenant"]})
    assert custom["profileId"] == root and custom["blocks"]
    check("Transitive handover only, reject changed period under old digest, reproduce lock and reject mutation")

    design = "/api/merchant/commerce/design/"
    preview = req(design + "preview", {"profileId":root, "brandName":"NordMess", "directionId":"editorial"}, auth_b)
    approved = req(design + "approve", preview, auth_b)
    url = req(design + "publish", approved, auth_b)["url"]
    document(url, {})
    task, action = next((t, a) for t in custom["surface"]["tasks"] for a in t["actions"]
                        if a["operation"] == "commerce.offers.list")
    call = {"profileId":root, "channel":"storefront", "taskId":task["id"], "state":action["fromStates"][0],
            "actionId":action["id"], "arguments":{"profileId":root}}
    public = {"x-tenant":auth_b["x-tenant"]}
    invoke = "/store-api/commerce/tasks/invoke"
    req(invoke, call, public)
    req(compile_url, {"rootId":root, "definitions":[dict(parent,version="1.0.1"),child]}, auth_b)
    req(url, expected=409)
    req(invoke, call, public, expected=409)
    check("A new model cannot silently rebind a published document or a running storefront")


def main():
    suffix = uuid.uuid4().hex[:10]
    ws_a = req(
        "/api/auth/register",
        {
            "workspaceId": f"p1a-{suffix}",
            "workspaceName": "P1.x Tenant A",
            "name": "Operator A",
            "email": f"op-a-{suffix}@example.test",
            "password": "Synthetic-p1-password-2026!",
        },
    )
    tenant_a = ws_a["workspace"]
    auth_a = {"x-tenant": tenant_a, "Authorization": "Bearer " + ws_a["token"]}
    public_a = {"x-tenant": tenant_a}

    ws_b = req(
        "/api/auth/register",
        {
            "workspaceId": f"p1b-{suffix}",
            "workspaceName": "P1.x Tenant B",
            "name": "Operator B",
            "email": f"op-b-{suffix}@example.test",
            "password": "Synthetic-p1-password-2026!",
        },
    )
    tenant_b = ws_b["workspace"]
    auth_b = {"x-tenant": tenant_b, "Authorization": "Bearer " + ws_b["token"]}

    releases(auth_a,auth_b)
    transfer(auth_a,auth_b)
    status = req("/api/merchant/commerce/release/status", headers=auth_a)["release"]
    assert status["status"] == "Unverified" and status["reasons"], status
    check("Release remains unverified without evidence")
    if "--generated" in sys.argv:
        generated_handover(auth_a, auth_b)
    if "--releases-only" in sys.argv:
        return

    # 1. P1.1a: Frontend catalog parity + built embeddable web components + Admin/Storefront bundles
    kit_cat = (ROOT / "frontend" / "src" / "kit" / "catalog" / "catalog.json").read_text()
    rust_cat = (ROOT / "crates" / "ui-catalog" / "catalog.json").read_text()
    assert kit_cat == rust_cat, "crates/ui-catalog/catalog.json must be byte-identical to kit catalog"
    parsed_cat = json.loads(kit_cat)
    pattern_names = {e["name"] for e in parsed_cat["entries"]}
    for p in ["OfferBundle", "CapacitySlot", "EntitlementList", "UsageMeter"]:
        assert p in pattern_names, f"Missing UI catalog pattern {p}"

    elements_bundle = ROOT / "frontend" / "dist" / "assets" / "elements.js"
    assert elements_bundle.exists(), "Build frontend first: npm --prefix frontend run build"
    with urllib.request.urlopen(BASE + "/assets/elements.js", timeout=15) as resp:
        assert resp.status == 200 and len(resp.read()) > 1000
    el_src = "\n".join(p.read_text(errors="replace") for p in (ROOT / "frontend" / "dist" / "assets").glob("*.js"))
    for tag in ["offer-bundle", "capacity-slot", "entitlement-list", "usage-meter", "veyndo-commerce-flow"]:
        assert tag in el_src, f"Built bundle missing web component {tag}"
    check("P1.1a Catalog parity and built embeddable Web Components verified")

    # 2. P1.1a: All 18 core traces (6 core profiles x 3 channels) + zero-AI storefront bundles + MCP
    core_traces = 0
    for prof in CORE_PROFILES:
        for ch in CHANNELS:
            tp = req(f"/api/merchant/commerce/tasks/{prof}/{ch}", headers=auth_a)
            assert tp["profileId"] == prof and len(tp["tasks"]) >= 3, tp
            mcp_tp = req(
                "/mcp",
                {"jsonrpc": "2.0", "id": core_traces + 1, "method": "tools/call", "params": {"name": "commerce.tasks.plan", "arguments": {"profileId": prof, "channel": ch}}},
                headers=auth_a,
            )["result"]
            assert not mcp_tp.get("isError") and len(mcp_tp["structuredContent"]["tasks"]) == len(tp["tasks"])
            core_traces += 1
        sf = req(f"/store-api/commerce/tasks/{prof}", headers=public_a)
        assert sf["requiresAiSession"] is False and sf["preservesHostChrome"] is True
        # Anonymous cannot call admin TaskSpec generator
        req(f"/api/merchant/commerce/tasks/{prof}/admin", headers=public_a, expected=401)
    assert core_traces == 18
    check("P1.1a All 18 core traces (6 profiles x agent/storefront/admin) + zero-AI Storefront + MCP verified")

    # 3. P1.1b: Three distinct BrandTheme/Design directions, WCAG AA audit, scoped region patching, static publish
    dp = req(
        "/api/merchant/commerce/design/plan",
        {"profileId": "combined-messdienst", "brandName": "NordMess"},
        headers=auth_a,
    )
    assert len(dp["directions"]) == 3
    fonts = {d["tokens"]["displayFont"] for d in dp["directions"]}
    rhythms = {d["rhythm"] for d in dp["directions"]}
    assert len(fonts) == 3 and len(rhythms) == 3
    assert all(a["passed"] is True for a in dp["audits"])
    assert all(d["tokens"]["contrastRatioBody"] >= 4.5 for d in dp["directions"])

    # 4. P1.2: All 18 derived traces (6 derived profiles x 3 channels) -> 36/36 total without host branches
    derived_traces = 0
    for prof in DERIVED_PROFILES:
        for ch in CHANNELS:
            tp = req(f"/api/merchant/commerce/tasks/{prof}/{ch}", headers=auth_a)
            assert tp["profileId"] == prof and len(tp["tasks"]) >= 3, tp
            derived_traces += 1
        sf = req(f"/store-api/commerce/tasks/{prof}", headers=public_a)
        assert sf["requiresAiSession"] is False and sf["preservesHostChrome"] is True
    assert core_traces + derived_traces == 36
    check("P1.2 All 18 derived traces (36/36 total traces across all 12 models x 3 channels) verified")

    # 6. P1.2: Real veyndo-cli binary against running server using generated Rust SDK
    import tempfile
    with tempfile.TemporaryDirectory() as cli_home:
        env = {**os.environ, "HOME": cli_home, "VEYNDO_SERVER": BASE, "VEYNDO_SHOP": tenant_a}
        subprocess.run(
            [str(CLI_BIN), "--server", BASE, "--shop", tenant_a, "login", "--email", f"op-a-{suffix}@example.test", "--password-stdin"],
            cwd=ROOT,
            input="Synthetic-p1-password-2026!\n",
            text=True,
            check=True,
            capture_output=True,
            env=env,
        )
        plan_json = json.loads(
            subprocess.check_output(
                [str(CLI_BIN), "--server", BASE, "--shop", tenant_a, "--json", "model", "plan", "combined-messdienst", "storefront"],
                cwd=ROOT,
                text=True,
                stderr=subprocess.STDOUT,
                env=env,
            )
        )
        assert plan_json["profileId"] == "combined-messdienst" and len(plan_json["tasks"]) >= 3
        disc_json = json.loads(
            subprocess.check_output(
                [str(CLI_BIN), "--server", BASE, "--shop", tenant_a, "--json", "model", "discover", "entitlement"],
                cwd=ROOT,
                text=True,
                stderr=subprocess.STDOUT,
                env=env,
            )
        )
        assert any("entitlement" in t["name"] for t in disc_json["tools"])
        rel_json = json.loads(
            subprocess.check_output(
                [str(CLI_BIN), "--server", BASE, "--shop", tenant_a, "--json", "model", "release-status"],
                cwd=ROOT,
                text=True,
                stderr=subprocess.STDOUT,
                env=env,
            )
        )
        assert rel_json["release"]["status"] == "Unverified" and rel_json["release"]["reasons"], rel_json
    check("P1.2 & Release Live veyndo-cli Rust SDK commands (login, model plan, discover, release-status) verified")

    print(f"ALL {len(checks)} P1.1a/P1.1b/P1.2/RELEASE E2E CHECKS PASSED", flush=True)


if __name__ == "__main__":
    main()
