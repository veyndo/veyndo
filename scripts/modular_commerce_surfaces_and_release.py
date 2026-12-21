#!/usr/bin/env python3
"""Live PostgreSQL, HTTP, MCP, Built Frontend, Handover and CLI verification for P1.1a, P1.1b, P1.2 and Release."""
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
        with urllib.request.urlopen(r, timeout=30) as resp:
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

    pub = req(
        "/api/merchant/commerce/design/publish",
        {
            "profileId": "combined-messdienst",
            "brandName": "NordMess",
            "directionId": "editorial",
            "regionPatches": {"hero": "nordmess-hero-custom-v1"},
        },
        headers=auth_a,
    )
    assert pub["published"]["requiresRuntimeLlm"] is False
    assert pub["published"]["visuallyEditable"] is True
    assert pub["direction"]["regionOverrides"]["hero"] == "nordmess-hero-custom-v1"
    check("P1.1b Three visual directions, WCAG audit, scoped region patch and zero-LLM publish verified")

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

    # 5. P1.2: Live Portable Handover between Tenant A and clean Tenant B (secrets stripped + PG persisted)
    profile_payload = {
        "id": "combined-messdienst",
        "version": "1.0.0",
        "title": "Combined Messdienst",
        "capabilities": [
            {"id": "catalog.resources", "version": "^1.0.0"},
            {"id": "pricing.quote", "version": "^1.0.0"},
            {"id": "checkout.purchase", "version": "^1.2.0"},
            {"id": "orders.fulfilment", "version": "^1.0.0"},
            {"id": "payments.settlement", "version": "^1.0.0"},
        ],
    }
    # Compile two recursive models in Tenant A BEFORE handover export
    req(
        "/api/merchant/commerce/models/compile",
        {
            "rootId": "handover-custom-bundle",
            "versionReq": "^1.0.0",
            "definitions": [
                {
                    "id": "handover-sub-usage",
                    "version": "1.0.0",
                    "parameters": {},
                    "entries": [
                        {"kind": "capability", "entryId": "meter", "capability": "pricing.metering", "version": "^1.0.0"}
                    ],
                    "exports": ["meter"],
                },
                {
                    "id": "handover-custom-bundle",
                    "version": "1.0.0",
                    "parameters": {},
                    "entries": [
                        {"kind": "capability", "entryId": "fulfil", "capability": "orders.fulfilment", "version": "^1.0.0"},
                        {"kind": "sub_model", "instanceId": "u", "modelId": "handover-sub-usage", "version": "^1.0.0", "bindings": {}},
                    ],
                    "exports": ["fulfil", "u::meter"],
                },
            ],
        },
        headers=auth_a,
    )
    # Tenant A can execute TaskSpec & Storefront surface immediately on its newly compiled custom model
    custom_sf = req("/store-api/commerce/tasks/handover-custom-bundle", headers=public_a)
    assert custom_sf["profileId"] == "handover-custom-bundle" and len(custom_sf["blocks"]) >= 1, custom_sf

    req(
        "/api/merchant/commerce/handover/export",
        {"profile": profile_payload, "operatorApproved": False},
        headers=auth_a,
        expected=400,
    )

    exported = req(
        "/api/merchant/commerce/handover/export",
        {"profileId": "handover-custom-bundle", "operatorApproved": True},
        headers=auth_a,
    )
    assert exported["containsSecrets"] is False and exported["syntheticDataStripped"] is True and exported["temporaryTokensRevoked"] is True
    assert len(exported["definitions"]) >= 2, exported["definitions"]

    # Reject bundle claiming unstripped secrets
    req(
        "/api/merchant/commerce/handover/import",
        {"profile": exported["profile"], "definitions": [], "containsSecrets": True},
        headers=auth_b,
        expected=400,
    )
    # Import the EXACT exported bundle unchanged into clean Tenant B
    imported = req(
        "/api/merchant/commerce/handover/import",
        exported,
        headers=auth_b,
    )
    assert imported["importedTenant"] == tenant_b and imported["containsSecrets"] is False
    assert imported["importedDefinitions"] == len(exported["definitions"])
    custom_sf_b = req("/store-api/commerce/tasks/handover-custom-bundle", headers={"x-tenant": tenant_b})
    assert custom_sf_b["profileId"] == "handover-custom-bundle" and len(custom_sf_b["blocks"]) >= 1
    check("P1.2 Live portable handover export/import across clean PostgreSQL tenants verified")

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
        rel_proc = subprocess.run(
            [str(CLI_BIN), "--server", BASE, "--shop", tenant_a, "--json", "model", "release-status"],
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
        )
        if rel_proc.returncode == 0:
            rel_json = json.loads(rel_proc.stdout)
        else:
            # An honestly pinned stale release-ledger returns HTTP 409 Blocked (CLI exit 7).
            assert rel_proc.returncode == 7, (rel_proc.returncode, rel_proc.stdout, rel_proc.stderr)
            rel_json = req("/api/merchant/commerce/release/status", headers=auth_a, expected=409)
            assert rel_json["release"]["status"] == "Blocked", rel_json
        assert rel_json["operationsCount"] >= 246 and rel_json["modulesCount"] >= 22 and rel_json["templatesCount"] == 8, rel_json
    check("P1.2 & Release Live veyndo-cli Rust SDK commands (login, model plan, discover, release-status) verified")

    print(f"ALL {len(checks)} P1.1a/P1.1b/P1.2/RELEASE E2E CHECKS PASSED", flush=True)


if __name__ == "__main__":
    main()
