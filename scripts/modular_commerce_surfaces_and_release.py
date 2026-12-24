#!/usr/bin/env python3
"""Live PostgreSQL, HTTP, MCP, Built Frontend, Handover and CLI verification of the modular commerce surfaces and their release."""
import json
import os
import pathlib
import subprocess
import sys
import urllib.error
import urllib.request
import uuid
from concurrent.futures import ThreadPoolExecutor

from testing.database import psql, target
from testing.model_plans import Offers, bundle_digest, model_digest, plan_digest, plan_reads, tool_call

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


def mcp(name, arguments, headers):
    return req("/mcp", tool_call(name, arguments), headers=headers)["result"]


def plan_digests(profile, auth, public):
    """The digest under which every route, tool and bundle names the plan of one model."""
    return {name: plan_digest(name, req(path, body, headers=auth if merchant else public))
            for name, path, body, merchant in plan_reads(profile)}


def stored(tenant, model):
    """The published rows of a model as the database holds them."""
    query = "SELECT coalesce(jsonb_agg(to_jsonb(d) ORDER BY version), '[]') FROM business_model_definitions d WHERE tenant=:'shop' AND model_id=:'model';"
    command = psql(*target(), "-qAt", "-v", "ON_ERROR_STOP=1", "-v", f"shop={tenant}", "-v", f"model={model}")
    return json.loads(subprocess.run(command, input=query, text=True, capture_output=True, check=True).stdout)


COMPILE = "/api/merchant/commerce/models/compile"
EXPORT = "/api/merchant/commerce/handover/export"
IMPORT = "/api/merchant/commerce/handover/import"


def shop(name):
    """A new shop: the headers of its owner and those of a visitor."""
    tenant = f"{name}-{uuid.uuid4().hex[:10]}"
    account = {"workspaceId": tenant, "workspaceName": name, "name": "Operator", "email": tenant + "@example.test", "password": "Synthetic-p1-password-2026!"}
    token = req("/api/auth/register", account)["token"]
    return {"x-tenant": tenant, "Authorization": "Bearer " + token}, {"x-tenant": tenant}


def model(name, version="1.0.0", capability="orders.fulfilment", part=None, values=None):
    """A definition with one capability and, where named, one nested model."""
    entries = [{"kind": "capability", "entryId": "main", "capability": capability, "version": "^1.0.0"}]
    if part:
        entries.append({"kind": "sub_model", "instanceId": "part", "modelId": part, "version": "^1.0.0", "bindings": {}})
    declared = {name: {"valueType": "object", "required": True} for name in values or {}}
    return {"id": name, "version": version, "parameters": declared, "values": values or {}, "entries": entries, "exports": []}


def publication(*definitions):
    """The request that publishes the last of these definitions with the others as its parts."""
    root = definitions[-1]
    return {"rootId": root["id"], "versionReq": "=" + root["version"], "definitions": list(definitions)}


def keep_as_earlier_release(tenant, *definitions):
    """Stores a publication as the release before exact versions did: with its ranges and the digest of the last definition on every row. Returns how many rows that release counts as written."""
    root = definitions[-1]
    rows = [{name: value for name, value in d.items() if name != "values" or value} for d in definitions]
    query = ("INSERT INTO business_model_definitions(tenant, model_id, version, compiled_digest, definition) "
             "SELECT :'shop', d->>'id', d->>'version', :'digest', d FROM jsonb_array_elements(:'rows'::jsonb) d "
             "ON CONFLICT (tenant, model_id, version) DO UPDATE SET compiled_digest=EXCLUDED.compiled_digest, definition=EXCLUDED.definition "
             "RETURNING model_id;")
    variables = {"shop": tenant, "rows": json.dumps(rows), "digest": model_digest(definitions, root["id"], root["version"])}
    command = psql(*target(), "-qAt", "-v", "ON_ERROR_STOP=1", *(part for name, value in variables.items() for part in ("-v", f"{name}={value}")))
    return len(subprocess.run(command, input=query, text=True, capture_output=True, check=True).stdout.split())


def earlier_releases():
    """Models stored before nested models had exact versions keep their content, can be sent again and reach another shop."""
    (owner, public), (other, visitor) = shop("earlier-a"), shop("earlier-b")
    tenant = public["x-tenant"]
    leaf, inner, outer = model("leaf", capability="pricing.metering"), model("inner", part="leaf"), model("outer", part="inner")
    keep_as_earlier_release(tenant, leaf, inner, outer)
    kept = {name: stored(tenant, name) for name in ("leaf", "inner", "outer")}
    before = plan_digests("outer", owner, public)
    assert len(set(before.values())) == 1, before
    request = publication(leaf, inner, outer)
    assert req(COMPILE, request, headers=owner)["planDigest"] == before["storefront"]
    # A part released afterwards does not enter the model that is already sold.
    req(COMPILE, publication(model("leaf", "1.1.0", capability="payments.settlement")), headers=owner)
    assert plan_digests("outer", owner, public) == before
    assert req(COMPILE, request, headers=owner)["planDigest"] == before["storefront"]
    changed = publication({**leaf, "entries": model("leaf")["entries"]}, inner, outer)
    assert "is already published" in req(COMPILE, changed, headers=owner, expected=409)["errors"][0]["detail"]
    assert {name: [row for row in stored(tenant, name) if row["version"] == "1.0.0"] for name in kept} == kept
    # While both releases serve, the earlier one writes the same table: it changes no published version and learns of it.
    assert keep_as_earlier_release(tenant, {**leaf, "entries": model("leaf")["entries"]}) == 0
    assert keep_as_earlier_release(tenant, leaf) == 1
    assert stored(tenant, "leaf")[:1] == kept["leaf"] and plan_digests("outer", owner, public) == before
    # The version of a built-in model that an earlier release gave other content stays in this shop.
    assert keep_as_earlier_release(tenant, model("rental"), model("rented", part="rental")) == 2
    bundle = req(EXPORT, {"profileId": "outer", "operatorApproved": True}, headers=owner)
    assert bundle["omittedDefinitions"] == ["rental@1.0.0", "rented@1.0.0"], bundle
    assert set(bundle["modelDigests"]) == {"leaf@1.0.0", "leaf@1.1.0", "inner@1.0.0", "outer@1.0.0"}, bundle["modelDigests"]
    assert bundle["modelDigests"]["outer@1.0.0"] == kept["outer"][0]["compiled_digest"]
    assert req(IMPORT, bundle, headers=other)["planDigest"] == before["storefront"]
    assert plan_digests("outer", other, visitor) == before
    for name in ("rental", "rented"):
        answer = req(EXPORT, {"profileId": name, "operatorApproved": True}, headers=owner, expected=409)
        assert "under a new version" in answer["errors"][0]["detail"], answer
    check("INV3 A model of an earlier release keeps its parts and its plan when a part is released, and reaches another shop without what only its own shop can hold")


def written_rule():
    """The digests of a definition and of a bundle follow the written rule for every kind of number and text, and nothing a caller states replaces them."""
    (owner, public), (other, _) = shop("rule-a"), shop("rule-b")
    values = {"numbers": {"small": [0.00001, 0.00001234, 9.99e-6, 1e-7, 5e-324, 0.1, 1.0, 1, -0.0],
                          "large": [1e15, 1e16, -1.5e16, 1.2345678901234567e19, 2**63, 2**64 - 1, 2**64, -2**63, 1e20, 1.7976931348623157e308]},
              "text": {"b": "Größe \"€\" \\ \n\t\x01\x7f 😀", "a": None, "Z": True, "é": []}}
    definition = model("numbers", values=values)
    published = req(COMPILE, publication(definition), headers=owner)
    assert published["digest"] == model_digest([definition], "numbers", "1.0.0"), published
    names = plan_digests("numbers", owner, public)
    assert set(names.values()) == {published["planDigest"]}, (names, published["planDigest"])
    bundle = req(EXPORT, {"profileId": "numbers", "operatorApproved": True}, headers=owner)
    assert bundle["digest"] == bundle_digest(bundle)
    assert req(IMPORT, bundle, headers=other)["planDigest"] == published["planDigest"]
    # The complete profile names a published model, but a changed one is no published model, whatever digest it states.
    assert req(EXPORT, {"profile": bundle["profile"], "operatorApproved": True}, headers=owner) == bundle
    dearer = json.loads(json.dumps(bundle["profile"]))
    dearer["parameters"]["numbers"]["small"][5] = 0.2
    unknown = {**bundle["profile"], "id": "unpublished"}
    for profile in (dearer, unknown):
        answer = req(EXPORT, {"profile": profile, "operatorApproved": True}, headers=owner, expected=409)
        assert "is not published in this shop" in answer["errors"][0]["detail"], answer
    # A prerelease is sold on no channel until the settings name it; a release is sold without that.
    sells = {"commitments": [{"lineId": "seat", "resourceType": "catalog_product", "commitment": "grant_access", "charge": "once", "requiresSlot": False, "timing": "advance"}]}
    beta = {**model("early", "1.0.0-beta.1", values=sells), "parameters": {"commitments": {"valueType": "array", "required": True}}}
    early = req(COMPILE, publication(beta), headers=owner)
    for channel in CHANNELS:
        answer = req(f"/api/merchant/commerce/tasks/early/{channel}", headers=owner, expected=400)
        assert "Unknown business-model profile" in answer["errors"][0]["detail"], answer
    released = req(COMPILE, publication(model("early", "0.9.0", capability="pricing.metering")), headers=owner)
    assert set(plan_digests("early", owner, public).values()) == {released["planDigest"]}
    settings = req("/api/merchant/commerce", headers=owner)
    settings["data"]["activeBusinessModels"] = [{"id": "early", "version": "1.0.0-beta.1"}]
    req("/api/merchant/commerce", settings, headers=owner, method="PUT")
    named = plan_digests("early", owner, public)
    assert set(named.values()) == {early["planDigest"]}, (named, early["planDigest"], released["planDigest"])
    # A combined offer is made from the version the shop sells, not from another one it once published.
    for version, expected in (("0.9.0", 409), ("1.0.0-beta.1", 200)):
        combined = {"rootId": "early-combined", "versionReq": "=1.0.0", "definitions": [], "composeProfiles": [{"id": "early", "version": version}], "previewOnly": True}
        req(COMPILE, combined, headers=owner, expected=expected)
    check("INV3 Every digest follows the written rule for small, large and negative numbers and for text; an export hands over published content only")


def publications_at_once():
    """Publications that share parts wait for each other, in whatever order each names them; one version has one content."""
    owner, public = shop("together")
    for turn in range(4):
        parts = [model(f"part-{turn}-{number}") for number in range(25)]
        offers = [publication(*(parts if number % 2 else parts[::-1]), model(f"offer-{turn}-{number}")) for number in range(4)]
        with ThreadPoolExecutor(4) as pool:
            list(pool.map(lambda offer: req(COMPILE, offer, headers=owner), offers))
        contents = [publication(model(f"one-{turn}", values={"price": {"amountMinor": number}})) for number in range(4)]
        with ThreadPoolExecutor(4) as pool:
            answers = list(pool.map(lambda content: attempt(content, owner), contents))
        assert sorted(answers) == [200, 409, 409, 409], answers
        row = stored(public["x-tenant"], f"one-{turn}")[0]
        assert row["definition"]["values"] == contents[answers.index(200)]["definitions"][0]["values"], (answers, row)
    check("INV3 Publications at the same time all succeed when they share parts, and exactly one content wins a version")


def attempt(request, headers):
    """The status of a publication that may be refused."""
    try:
        req(COMPILE, request, headers=headers)
        return 200
    except AssertionError as refused:
        return refused.args[0][1]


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

    offers = Offers()
    # 2. P1.1a: All 18 core traces (6 core profiles x 3 channels) + zero-AI storefront bundles + MCP
    core_traces = 0
    for prof in CORE_PROFILES:
        for ch in CHANNELS:
            tp = req(f"/api/merchant/commerce/tasks/{prof}/{ch}", headers=auth_a)
            offers.check(tp, prof, ch)
            mcp_tp = mcp("commerce.tasks.plan", {"profileId": prof, "channel": ch}, auth_a)
            assert not mcp_tp.get("isError") and mcp_tp["structuredContent"] == tp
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
            offers.check(tp, prof, ch)
            derived_traces += 1
        sf = req(f"/store-api/commerce/tasks/{prof}", headers=public_a)
        assert sf["requiresAiSession"] is False and sf["preservesHostChrome"] is True
    assert core_traces + derived_traces == 36
    check("P1.2 All 18 derived traces (36/36 total traces across all 12 models x 3 channels) verified")
    for prof in CORE_PROFILES + DERIVED_PROFILES:
        names = plan_digests(prof, auth_a, public_a)
        assert len(set(names.values())) == 1, (prof, names)
        # Two shops with the same modules and no app get the same plan.
        assert req(f"/api/merchant/commerce/tasks/{prof}/agent", headers=auth_b)["planDigest"] == names["storefront"]
    check(f"INV2 Each of 12 models has one plan digest on {len(names)} routes, tools and bundles, equal in a second shop")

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
    money = {"valueType": "money", "unit": "EUR", "required": True}
    definitions = [
        {
            "id": "handover-sub-usage",
            "version": "1.0.0",
            "parameters": {"included": {"valueType": "integer", "required": False, "default": 100}},
            "entries": [
                {"kind": "capability", "entryId": "meter", "capability": "pricing.metering", "version": "^1.0.0"}
            ],
            "exports": ["meter"],
        },
        {
            "id": "handover-custom-bundle",
            "version": "1.0.0",
            "parameters": {"monthly": money},
            "values": {"monthly": {"amountMinor": 1900, "unit": "EUR"}},
            "entries": [
                {"kind": "capability", "entryId": "fulfil", "capability": "orders.fulfilment", "version": "^1.0.0"},
                {"kind": "sub_model", "instanceId": "u", "modelId": "handover-sub-usage", "version": "^1.0.0", "bindings": {}},
            ],
            "exports": ["fulfil", "u::meter"],
        },
    ]
    compile_path = "/api/merchant/commerce/models/compile"
    request = {"rootId": "handover-custom-bundle", "versionReq": "^1.0.0", "definitions": definitions}
    published = req(compile_path, request, headers=auth_a)
    assert published["digest"] == model_digest(definitions, "handover-custom-bundle", "1.0.0"), published
    rows = stored(tenant_a, "handover-custom-bundle")
    assert [row["compiled_digest"] for row in rows] == [published["digest"]], rows
    # A part is bound to the version it was compiled with, so its next release leaves the sold model alone.
    assert rows[0]["definition"]["entries"][1]["version"] == "=1.0.0", rows
    part = {**definitions[0], "version": "1.1.0", "entries": [{**definitions[0]["entries"][0], "entryId": "other"}], "exports": []}
    req(compile_path, {"rootId": "handover-sub-usage", "versionReq": "=1.1.0", "definitions": [part]}, headers=auth_a)
    # The same content may be sent again; other content under a published version is refused over HTTP and MCP.
    assert req(compile_path, request, headers=auth_a)["digest"] == published["digest"]
    dearer = json.loads(json.dumps(request))
    dearer["definitions"][1]["values"]["monthly"]["amountMinor"] = 2900
    refused = req(compile_path, dearer, headers=auth_a, expected=409)
    assert "already published" in refused["errors"][0]["detail"], refused
    again = mcp("commerce.models.compile", dearer, auth_a)
    assert again["isError"] and again["structuredContent"]["errors"][0]["status"] == 409, again
    assert stored(tenant_a, "handover-custom-bundle") == rows
    # A new model cannot bring other content for a part that is already published.
    parts = [{**definitions[0], "parameters": {"included": {**definitions[0]["parameters"]["included"], "default": 500}}},
             {**definitions[1], "version": "1.2.0"}]
    published_parts = stored(tenant_a, "handover-sub-usage")
    refused = req(compile_path, {**request, "versionReq": "=1.2.0", "definitions": parts}, headers=auth_a, expected=409)
    assert "handover-sub-usage@1.0.0 is already published" in refused["errors"][0]["detail"], refused
    assert stored(tenant_a, "handover-custom-bundle") == rows and stored(tenant_a, "handover-sub-usage") == published_parts
    # The version of a built-in model is published too: a shop cannot give it other content, only a version of its own.
    own = lambda version: {**dearer, "rootId": "rental", "versionReq": f"={version}",
                           "definitions": [definitions[0], {**definitions[1], "id": "rental", "version": version}]}
    rental = plan_digests("rental", auth_a, public_a)
    refused = req(compile_path, own("1.0.0"), headers=auth_a, expected=409)
    assert "rental@1.0.0 is already published" in refused["errors"][0]["detail"], refused
    assert stored(tenant_a, "rental") == [] and plan_digests("rental", auth_a, public_a) == rental
    check("INV3 A published version, also a built-in one, keeps its row, its parts and its digest; changed content is refused over HTTP and MCP")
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

    # A bundle that itself says it contains secrets is refused; the import does not search the values.
    refused = req(
        "/api/merchant/commerce/handover/import",
        {"profile": exported["profile"], "definitions": [], "containsSecrets": True},
        headers=auth_b,
        expected=400,
    )
    assert "nobody looks at its values" in refused["errors"][0]["detail"], refused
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
    # Shop B computed every digest itself and resolved the same plan; the same bundle may be sent again.
    digests = {f"{d['id']}@{d['version']}": model_digest(exported["definitions"], d["id"], d["version"]) for d in exported["definitions"]}
    assert exported["modelDigests"] == digests and exported["digest"] == bundle_digest(exported), exported
    names = plan_digests("handover-custom-bundle", auth_a, public_a)
    names |= {f"shop b {name}": value for name, value in plan_digests("handover-custom-bundle", auth_b, {"x-tenant": tenant_b}).items()}
    assert set(names.values()) == {exported["planDigest"], published["planDigest"], imported["planDigest"]}, names
    assert len(set(names.values())) == 1, names
    kept = stored(tenant_b, "handover-custom-bundle")
    assert [(row["compiled_digest"], row["definition"]) for row in kept] == [(row["compiled_digest"], row["definition"]) for row in rows]
    req("/api/merchant/commerce/handover/import", exported, headers=auth_b)
    assert stored(tenant_b, "handover-custom-bundle") == kept

    def sealed(bundle):
        """A bundle whose digests are correct for whatever it contains."""
        bundle["modelDigests"] = {f"{d['id']}@{d['version']}": model_digest(bundle["definitions"], d["id"], d["version"])
                                  for d in bundle["definitions"]}
        bundle["digest"] = bundle_digest(bundle)
        return bundle

    changed = json.loads(json.dumps(exported))
    root = next(d for d in changed["definitions"] if d["id"] == "handover-custom-bundle")
    root["values"]["monthly"]["amountMinor"] = 2900
    # One changed value: the bundle digest, then the model digest, then the profile name the difference.
    for reseal, reason in [(lambda b: b, "digest of the bundle"), (lambda b: {**b, "digest": bundle_digest(b)}, "handover-custom-bundle@1.0.0")]:
        answer = req("/api/merchant/commerce/handover/import", reseal(changed), headers=auth_b, expected=409)
        assert reason in answer["errors"][0]["detail"], answer
    # The digest a bundle states for a part is compared as well.
    misnamed = json.loads(json.dumps(exported))
    misnamed["modelDigests"]["handover-sub-usage@1.0.0"] = "0" * 64
    answer = req("/api/merchant/commerce/handover/import", {**misnamed, "digest": bundle_digest(misnamed)}, headers=auth_b, expected=409)
    assert "handover-sub-usage@1.0.0" in answer["errors"][0]["detail"], answer
    # With every digest computed by the written rule it is a well-formed bundle of an existing version.
    changed["profile"]["parameters"]["monthly"] = root["values"]["monthly"]
    changed["profile"]["parameters"]["bindings"][""]["monthly"] = root["values"]["monthly"]
    changed["profile"]["parameters"]["compiledDigest"] = model_digest(changed["definitions"], root["id"], root["version"])
    answer = req("/api/merchant/commerce/handover/import", sealed(changed), headers=auth_b, expected=409)
    assert "already published" in answer["errors"][0]["detail"], answer
    assert stored(tenant_b, "handover-custom-bundle") == kept, "a refused import changed the published version"
    # Nor does a bundle bring other content for a version every shop already has.
    shadow = json.loads(json.dumps(exported))
    shadow["definitions"].append({**shadow["definitions"][0], "id": "rental", "version": "1.0.0"})
    answer = req("/api/merchant/commerce/handover/import", sealed(shadow), headers=auth_b, expected=409)
    assert "rental@1.0.0 is already published" in answer["errors"][0]["detail"], answer
    assert stored(tenant_b, "rental") == []
    # The same content under a new version is a new model.
    root["version"] = changed["profile"]["version"] = "1.1.0"
    changed["profile"]["parameters"]["compiledDigest"] = model_digest(changed["definitions"], root["id"], root["version"])
    req("/api/merchant/commerce/handover/import", sealed(changed), headers=auth_b)
    assert [row["definition"]["version"] for row in stored(tenant_b, "handover-custom-bundle")] == ["1.0.0", "1.1.0"]
    assert stored(tenant_b, "handover-custom-bundle")[0] == kept[0]
    # A profile without its definition is no model of this shop.
    stray = sealed({**exported, "definitions": []})
    answer = req("/api/merchant/commerce/handover/import", stray, headers=auth_b, expected=409)
    assert "does not contain the model" in answer["errors"][0]["detail"], answer
    check("INV3 Shop B recomputes each digest by the written rule; a changed parameter under a published version gives 409 and leaves the row unchanged")
    check("P1.2 Live portable handover export/import across clean PostgreSQL tenants verified")
    earlier_releases()
    written_rule()
    publications_at_once()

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
        offers.check(plan_json, "combined-messdienst", "storefront")
        assert plan_json == req("/api/merchant/commerce/tasks/combined-messdienst/storefront", headers=auth_a)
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
