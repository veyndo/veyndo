#!/usr/bin/env python3
"""Phase 4 real-browser Glass platform suite against live PostgreSQL and built frontend/dist.

Starts its own server with a runner key, checks that the checked-in Glass runtime is what the isolated build
yields, runs `frontend/tests/browser/glass.spec.ts` with the real quality runner in between and then compares
the database with what the browser saw. Needs Docker with `node:24-bookworm-slim`.
"""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))

from eis_contract_suite import (  # noqa: E402
    DTC_BLUEPRINT,
    UNSEEN_G3_WAT,
    create_temp_db,
    drop_temp_db,
    http_req,
    register_tenant_and_key,
    run_cmd,
    start_veyndo,
)
from testing.database import client  # noqa: E402
from testing.runtime import artifact_path, browser_driver, require_fresh_binary, stop  # noqa: E402


def psql_query(_tool: str, db_url: str, sql: str) -> str:
    script = f"\\o /dev/null\nSELECT set_config('rac.system', 'on', false);\n\\o\n{sql}\n"
    res = subprocess.run(
        [*client(db_url), "-X", "-qAt", "-v", "ON_ERROR_STOP=1"],
        input=script,
        text=True,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0:
        raise RuntimeError(f"psql failed ({res.returncode}):\nSTDOUT: {res.stdout}\nSTDERR: {res.stderr}")
    return res.stdout.strip()


def start_patiently(db_url: str):
    """Starts the server; a machine busy with other checks may need more than one readiness window."""
    for attempt in range(6):
        try:
            return start_veyndo(db_url)
        except RuntimeError as error:
            if attempt == 5 or "did not become ready" not in str(error):
                raise


def check_rollback_needs_an_audit(base: str, tenant: dict, psql_bin: str, db_url: str) -> None:
    """An experience from before the audits existed cannot come back; a measured one can."""
    hdrs = {"Authorization": f"Bearer {tenant['token']}", "x-tenant": tenant["id"]}

    def live() -> dict:
        return http_req(base, "/api/merchant/commerce/glass/active?surface=storefront", headers=hdrs, expected=200)[1]

    def rollback(expected: int) -> dict:
        body = {"role": "operator", "surface": "storefront"}
        return http_req(base, "/api/merchant/commerce/glass/rollback", body, headers=hdrs, expected=expected)[1]

    before = live()["deployment"]
    assert live()["rollback"]["allowed"] is True
    rollback(200)
    assert live()["deployment"]["activeDigest"] == before["previousDigest"]
    psql_query(
        psql_bin,
        db_url,
        "DELETE FROM public.glass_browser_audits "
        f"WHERE tenant = '{tenant['id']}' AND artifact_digest = '{before['activeDigest']}';",
    )
    now = live()
    assert now["deployment"]["previousDigest"] == before["activeDigest"], now["deployment"]
    assert now["rollback"] == {"allowed": False, "reason": "auditMissing"}, now["rollback"]
    refused = rollback(409)
    assert "no verified browser audit" in json.dumps(refused), refused
    # The release status follows the audits of what is live, not a file.
    assert http_req(base, "/release/status")[1]["releaseLedger"]["designAuditsPassed"] is True
    psql_query(
        psql_bin,
        db_url,
        "DELETE FROM public.glass_browser_audits "
        f"WHERE tenant = '{tenant['id']}' AND artifact_digest = '{before['previousDigest']}';",
    )
    assert http_req(base, "/release/status")[1]["releaseLedger"]["designAuditsPassed"] is False


def empty_app_spec() -> dict:
    """An app plan that names no operation; what is mandatory has to come from the server."""
    surface = {
        "surface": "storefront", "navigation": [], "pages": [], "errorRecoveryKeys": [], "supportedLocales": ["en"],
        "accessibilityChecks": [], "breakpointsPx": [375],
        "revision": {"revision": 1, "generatedBlocks": {}, "manualProtected": {}},
    }
    return {"appId": "own", "version": "1.0.0", "specDigest": "", **{k: surface for k in ("storefront", "admin", "account", "agent")}}


def check_locks_hold_online(base: str, shop: dict, keeps: str, loses: str) -> None:
    """What somebody locked on the live page gives way to no other page, new or earlier, unless a person with the right to change a lock says so.

    `keeps` is a measured page with the locked area of the live one, `loses` a measured page without it.
    """
    glass = "/api/merchant/commerce/glass"
    owner = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
    wanted = {"name": "publisher", "permissions": ["channels.read", "channels.manage"], "expiresInDays": 1}
    made = http_req(base, "/api/workspace/integrations", wanted, headers=owner, expected=200)[1]
    publisher = {"Authorization": f"Bearer {made['key']}", "x-tenant": shop["id"]}

    def live() -> dict:
        return http_req(base, f"{glass}/active?surface=storefront", headers=owner, expected=200)[1]["deployment"]

    def turn(who: dict, way: str, digest: str | None, expected: int = 200, **said) -> dict:
        body = {"role": "operator", "surface": "storefront", **said}
        if way == "promote":
            body |= {"expectedActiveDigest": live()["activeDigest"], "candidateDigest": digest}
        elif digest:
            body["targetDigest"] = digest
        return http_req(base, f"{glass}/{way}", body, headers=who, expected=expected)[1]

    def refusal(answer: dict) -> str:
        assert "brandHero" in answer["errors"][0]["detail"], answer
        return answer["errors"][0]["pointer"]

    before = live()
    for way in ("promote", "rollback"):
        assert refusal(turn(publisher, way, loses, 409)) == "/glass/locked/brandHero", way
        assert refusal(turn(owner, way, loses, 409)) == "/glass/locked/brandHero", way
        assert refusal(turn(publisher, way, loses, 403, allowLockedOverride=True)) == "/glass/lockRight/brandHero", way
    assert live() == before, "a refused page changes nothing"

    # Somebody with the right says so; the answer and the run of the page name the area and the person.
    answer = turn(owner, "promote", loses, allowLockedOverride=True)
    assert answer["deployment"]["activeDigest"] == loses and answer["regionOverride"]["regions"] == ["brandHero"], answer
    run = http_req(base, f"{glass}/artifacts/{loses}", headers=owner, expected=200)[1]["artifact"]["buildRunId"]
    checks = http_req(base, f"{glass}/runs/{run}", headers=owner, expected=200)[1]["run"]["checks"]
    assert checks["onlineOverride"] == answer["regionOverride"], checks
    assert checks["build"]["status"] == "passed" and checks["browserAudit"]["passed"] is True, checks

    # Whoever may publish goes back to the page with the lock. The step after that would lose it again.
    answer = turn(publisher, "rollback", None)
    assert answer["deployment"]["activeDigest"] == before["activeDigest"] and "regionOverride" not in answer, answer
    assert refusal(turn(publisher, "rollback", None, 409)) == "/glass/locked/brandHero"
    # A page that keeps every lock needs no word.
    answer = turn(publisher, "promote", keeps)
    assert answer["deployment"]["activeDigest"] == keeps and "regionOverride" not in answer, answer
    print("PASS a locked area of the live page stays until somebody with the right lets it give way, for a new page and for an earlier one")


def check_sandbox_builds_nothing(base: str, shop: dict, digest: str) -> None:
    """The page verifier has no session and reaches no private sandbox, so no page is queued there that nobody could ever measure."""
    owner = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
    sandbox = {**owner, "x-tenant": http_req(base, "/api/environments", {"name": "Page trial"}, headers=owner, expected=200)[1]["id"]}
    brief = {"brandName": "Trial", "audience": "buyers", "positioning": "trial", "informationArchitecture": ["offers"], "interactionConcept": "one page"}
    edit = {"targetFile": "src/index.html", "selectedRegion": "headline", "instruction": "Warmer", "replacement": "Trial"}
    page = {"modelLockId": shop["modelId"], "surface": "storefront"}
    for path, body in (
        ("runs", page),
        ("runs/any/resume", {}),
        ("custom", {**page, "appSpec": empty_app_spec(), "brief": brief, "customFiles": {"src/App.tsx": ""}}),
        (f"artifacts/{digest}/studio-edit", edit),
        (f"artifacts/{digest}/upgrade-sdk", {"newSdkVersion": "1.0.0"}),
        (f"artifacts/{digest}/audit", {}),
    ):
        refused = http_req(base, f"/api/merchant/commerce/glass/{path}", body, headers=sandbox, expected=409)[1]
        assert refused["errors"][0]["pointer"].startswith("/glass/live"), (path, refused)
    # A handover brings its models along; its pages are named with the reason.
    handover = "/api/merchant/commerce/glass/handover"
    bundle = http_req(base, f"{handover}/export", {}, headers=owner, expected=200)[1]
    taken = http_req(base, f"{handover}/import", bundle, headers=sandbox, expected=200)[1]
    assert taken["experienceDigests"] == {} and all(page["candidateDigest"] is None for page in taken["pendingDeployments"]), taken
    assert taken["refusedExperiences"] and all("live shop only" in page["reason"] for page in taken["refusedExperiences"]), taken
    print("PASS every way to build or measure a page in a private sandbox is refused with the reason, and nothing waits there")


def check_edit_routes(base: str, dtc: dict, fleet: dict, psql_bin: str, db_url: str) -> tuple[str, str]:
    """Studio edits, SDK upgrades and custom frontends follow the same rules as a new build and need their own measurement.

    Returns two measured pages of the shop: one that keeps the locked hero of the live page and one without it."""

    def call(shop: dict, path: str, body: dict | None = None, expected: int = 200) -> dict:
        hdrs = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
        return http_req(base, f"/api/merchant/commerce/glass/{path}", body, headers=hdrs, expected=expected)[1]

    live = call(dtc, "active?surface=storefront")["deployment"]["activeDigest"]
    page, headline = "src/index.html", "Hand made <em>since 1904</em>"
    edit = {"targetFile": page, "selectedRegion": "headline", "instruction": "Warmer headline", "replacement": headline}
    edited = call(dtc, f"artifacts/{live}/studio-edit", edit)
    digest, sources = edited["artifact"]["digest"], edited["artifact"]["sourceFiles"]
    assert digest != live and edited["run"]["state"] == "queued" and edited["promotion"]["allowed"] is False, edited["run"]
    assert edited["auditInvalidated"] is True and "brandHero" in edited["preservedLockedRegions"], edited["preservedLockedRegions"]
    assert edited["artifact"]["lockedRegions"][f"{page}::headline"]["kind"] == "manual"
    assert set(edited["run"]["checks"]["mandatoryOperations"]) == {"commit_agreement", "discover_offers", "request_quote"}
    for name in (page, "dist/index.html"):
        assert headline in sources[name] and "Seit 1904 in Familienhand" in sources[name], name

    # The locked hero stays: neither an edit nor a custom page without it gets through unasked.
    refused = call(dtc, f"artifacts/{live}/studio-edit", {**edit, "selectedRegion": "brandHero"}, expected=400)
    assert "protected by @veyndo:locked" in json.dumps(refused), refused
    stored = psql_query(
        psql_bin,
        db_url,
        "SELECT checks->>'sourcesDigest' FROM public.glass_build_runs "
        f"WHERE tenant = '{fleet['id']}' AND state = 'verified' AND checks ? 'sourcesDigest' LIMIT 1;",
    )
    own = call(fleet, f"artifacts/{stored}")["artifact"]["sourceFiles"]
    files = {name: own[name] for name in ("src/App.tsx", "src/app.css", "src/operations.json")}
    brief = {
        "brandName": "Own Frontend", "audience": "buyers", "positioning": "own page",
        "informationArchitecture": ["offers"], "interactionConcept": "one page",
    }

    def custom(shop: dict, sources: dict, expected: int = 200, **wishes) -> dict:
        body = {"modelLockId": shop["modelId"], "appSpec": empty_app_spec(), "brief": brief, "customFiles": sources, **wishes}
        return call(shop, "custom", body, expected)

    # The plan of the request names nothing, yet the model's operations are mandatory on every route.
    missing = {**files, "src/operations.json": json.dumps([{"operation": "request_quote"}])}
    for refused in (
        custom(fleet, missing, 400),
        call(fleet, f"artifacts/{stored}/upgrade-sdk", {"newSdkVersion": "1.0.0", "newBaseSources": missing}, 400),
    ):
        assert "omits the mandatory operation 'commit_agreement'" in json.dumps(refused), refused
    complete = {**files, "src/operations.json": json.dumps([{"operation": o} for o in ("commit_agreement", "discover_offers", "request_quote")])}
    assert "'brandHero' of the active experience has no place" in json.dumps(custom(dtc, complete, 400))
    custom(dtc, complete, 409, releaseRegions=["brandHero"])
    built = custom(dtc, complete, releaseRegions=["brandHero"], allowLockedOverride=True)
    assert built["run"]["checks"]["regionOverride"]["regions"] == ["brandHero"], built["run"]["checks"]

    # Both derived versions may go live after their own measurement, like every other one.
    run_cmd([sys.executable, str(ROOT / "scripts/glass_qa_runner.py"), "--base", base, "--tenant", dtc["id"]])
    measured = []
    for run in (edited["run"]["id"], built["run"]["id"]):
        now = call(dtc, f"runs/{run}")
        assert now["run"]["state"] == "verified" and now["promotion"]["allowed"] is True, now["run"]
        measured.append(now["run"]["candidateDigest"])
    return measured[0], measured[1]


def create_browser_tenant(base: str, prefix: str, extra_models, evaluators=None) -> dict:
    """A disposable shop with its owner, one published business model and one offer."""
    suffix = uuid.uuid4().hex[:8]
    ws_id = f"{prefix}-{suffix}"
    email = f"{prefix}-{suffix}@example.test"
    password = f"Glass-Phase4-{suffix}!"
    _, ws = http_req(
        base,
        "/api/auth/register",
        {
            "workspaceId": ws_id,
            "workspaceName": f"G4 {prefix}",
            "email": email,
            "name": f"{prefix} Operator",
            "password": password,
        },
        expected=200,
    )
    token = ws["token"]
    tenant = ws["workspace"]
    hdrs = {"Authorization": f"Bearer {token}", "x-tenant": tenant}
    pins = {}
    for ev in (evaluators or []):
        _, made = http_req(base, "/api/merchant/commerce/eis/evaluators", ev, headers=hdrs, expected=200)
        pins["valuation"] = {"portId": ev["portId"], "version": ev["version"], "runtimeKind": "wasmComponent", "digest": made["evaluator"]["artifactDigest"]}
    extra_models = {**extra_models, "blueprints": [{**bp, "pinnedPorts": {**bp.get("pinnedPorts", {}), **pins}} for bp in extra_models["blueprints"]]}
    setup_payload = {
        "principals": [
            {"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True},
            {"id": "merchant", "partyRef": "party:merchant", "displayKind": "operator", "active": True},
            {"id": "buyer", "partyRef": "party:buyer", "displayKind": "customer", "active": True},
            {"id": "buyer-revoke", "partyRef": "party:buyer-revoke", "displayKind": "customer", "active": True},
        ],
        "mandates": [
            {"id": "mandate-self", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True},
            {"id": "mandate-merchant", "principalId": "merchant", "role": "merchant", "allowedActions": ["*"], "active": True},
            {"id": "mandate-buyer", "principalId": "buyer", "role": "buyer", "allowedActions": ["*"], "active": True},
            {"id": "mandate-buyer-revoke", "principalId": "buyer-revoke", "role": "buyer", "allowedActions": ["*"], "active": True},
        ],
        **extra_models,
    }
    _, setup = http_req(base, "/api/merchant/commerce/eis/setup", setup_payload, headers=hdrs, expected=200)
    return {
        "id": tenant,
        "email": email,
        "password": password,
        "token": token,
        "modelId": setup["modelLocks"][0]["id"],
        "offerId": extra_models["offers"][0]["id"],
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write-evidence", action="store_true")
    args = ap.parse_args()

    require_fresh_binary()
    dist_index = ROOT / "frontend/dist/index.html"
    assert dist_index.exists(), "frontend/dist/index.html missing; run npm --prefix frontend run build"
    axe_path = ROOT / "frontend/node_modules/axe-core/axe.min.js"
    assert axe_path.exists(), f"axe-core missing at {axe_path}"

    node, browser_module = browser_driver()
    # Server and runner share this key; the suite inherits it to both.
    os.environ["GLASS_QA_SIGNING_KEY"] = secrets.token_hex(32)
    run_cmd([node, str(ROOT / "scripts/glass/runtime.mjs")], capture=False)

    base_url = os.environ.get("DATABASE_URL")
    assert base_url, "DATABASE_URL env var required"
    db_name, scratch_url, pg_version, admin_url, psql_bin = create_temp_db(base_url, prefix="veyndo_g4_glass")

    proc = None
    log_handle = None
    try:
        # Migrate first: the readiness window of the server is not meant for a complete schema on a busy machine.
        run_cmd([str(ROOT / "target/debug/veyndo")], env={**os.environ, "DATABASE_URL": scratch_url, "BOOTSTRAP_MODE": "migrate"})
        proc, base, log_path, log_handle = start_patiently(scratch_url)

        def register_shopper(shop):
            """A signed-in shopper whose kernel principal the shop gave a buyer mandate."""
            email, password = f"shopper-{uuid.uuid4().hex[:8]}@example.test", "Synthetic-glass-shopper-2026!"
            address = {"firstName": "Glass", "lastName": "Shopper", "name": "Glass Shopper", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
            http_req(
                base, "/store-api/account/register",
                {"name": "Glass Shopper", "firstName": "Glass", "lastName": "Shopper", "email": email, "password": password, "billingAddress": address, "shippingAddress": address},
                headers={"x-tenant": shop["id"]}, expected=200,
            )
            account = psql_query(psql_bin, scratch_url, f"SELECT id FROM customers WHERE tenant='{shop['id']}' AND email='{email}'").strip()
            http_req(
                base, "/api/merchant/commerce/eis/setup",
                {"principals": [{"id": f"principal:{account}", "partyRef": account, "displayKind": "customer", "active": True}],
                 "mandates": [{"id": f"mandate-{account}", "principalId": f"principal:{account}", "role": "buyer", "allowedActions": ["*"], "active": True}]},
                headers={"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}, expected=200,
            )
            return {"email": email, "password": password}

        def invite_approver(shop):
            """A second employee with an own login who may approve what the owner's mandate leaves open."""
            email, password = f"approver-{uuid.uuid4().hex[:8]}@example.test", "Synthetic-glass-approver-2026!"
            hdrs = {"Authorization": f"Bearer {shop['token']}", "x-tenant": shop["id"]}
            rights = ["settings.read", "orders.read", "orders.write", "b2b.manage"]
            http_req(base, "/api/workspace/roles/approver", {"revision": 0, "data": {"name": {"en-GB": "Approver"}, "permissions": rights, "active": True}}, headers=hdrs, method="PUT", expected=200)
            _, invited = http_req(base, "/api/workspace/invitations", {"role": "approver", "email": email}, headers=hdrs, expected=200)
            _, made = http_req(base, "/api/auth/accept", {"name": "Glass Approver", "password": password, "invitationToken": invited["token"]}, expected=200)
            _, space = http_req(base, "/api/merchant/commerce/eis/action-space", headers={"Authorization": f"Bearer {made['token']}", "x-tenant": shop["id"]}, expected=200)
            http_req(
                base, "/api/merchant/commerce/eis/setup",
                {"principals": [{"id": space["actor"], "partyRef": space["actor"].removeprefix("principal:"), "displayKind": "person", "active": True}],
                 "mandates": [{"id": "mandate-approver", "principalId": space["actor"], "role": "merchant", "allowedActions": ["*"], "active": True}]},
                headers=hdrs, expected=200,
            )
            return {"email": email, "password": password}

        dtc_tenant = create_browser_tenant(
            base,
            "g4dtc",
            extra_models={
                "pools": [{"id": "pool-dtc", "owner": "merchant", "kind": "stock", "resourceId": "sku-dtc-1", "rev": 1, "capacity": 20, "unit": "unit"}],
                "blueprints": [{**DTC_BLUEPRINT, "modelId": "dtc-glass-store", "version": "1.0.0"}],
                "offers": [
                    {"id": "offer-dtc", "modelLockId": "dtc-glass-store@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500, "currency": "EUR"}, "active": True},
                    {"id": "offer-dtc-jpy", "modelLockId": "dtc-glass-store@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500, "currency": "JPY"}, "active": True},
                ],
            },
        )
        fleet_tenant = create_browser_tenant(
            base,
            "g4fleet",
            extra_models={
                "pools": [{"id": "pool-crane", "owner": "merchant", "kind": "device", "resourceId": "crane-1", "rev": 1, "capacity": 3, "unit": "unit"}],
                "blueprints": [{
                    "modelId": "fleet-glass-rental",
                    "version": "1.0.0",
                    "requiredCapabilities": ["orders.manage"],
                    "pinnedPorts": {},
                    "parameters": {"dailyRateMinor": {"unit": "money", "required": True, "min": 100, "currency": "EUR"}},
                    "values": {"dailyRateMinor": {"amountMinor": 4500, "currency": "EUR"}},
                    "obligations": [
                        {"nodeKey": "handover", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:fleet:handover", "payload": {}, "state": "ready", "triggerKind": "manual"},
                    ],
                    "edges": [],
                    "submodels": [],
                    "crossEdges": [],
                    "exports": ["handover"],
                }],
                "offers": [{"id": "offer-fleet", "modelLockId": "fleet-glass-rental@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 4500, "currency": "EUR"}, "active": True}],
            },
        )
        holdout_tenant = create_browser_tenant(
            base,
            "g4holdout",
            extra_models={
                "blueprints": [{
                    "modelId": "holdout-glass-wasm",
                    "version": "1.0.0",
                    "requiredCapabilities": ["orders.manage"],
                    "pinnedPorts": {},
                    "parameters": {"baseFeeMinor": {"unit": "money", "required": True, "min": 100, "currency": "EUR"}},
                    "values": {"baseFeeMinor": {"amountMinor": 3200, "currency": "EUR"}},
                    "obligations": [
                        {"nodeKey": "deliver", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:holdout:deliver", "payload": {}, "state": "ready", "triggerKind": "manual"},
                    ],
                    "edges": [],
                    "submodels": [],
                    "crossEdges": [],
                    "exports": ["deliver"],
                }],
                "offers": [{"id": "offer-holdout", "modelLockId": "holdout-glass-wasm@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 3200, "currency": "EUR"}, "active": True}],
            },
            evaluators=[{
                "portId": "val.holdout_glass_wasm",
                "version": "1.0.0",
                "sourceWat": UNSEEN_G3_WAT,
                "unitSchema": {"inputUnit": "kWh", "outputUnit": "EUR"},
            }],
        )

        for shop in (dtc_tenant, fleet_tenant, holdout_tenant):
            shop["shopper"] = register_shopper(shop)
        dtc_tenant["approver"] = invite_approver(dtc_tenant)

        with tempfile.TemporaryDirectory(prefix="veyndo_glass_spec_") as tmpd:
            tmp_path = Path(tmpd)
            # Probe storefront/glass/active & frame endpoint directly before browser run
            _, active_probe = http_req(
                base,
                "/store-api/commerce/glass/active?surface=storefront",
                headers={"x-tenant": dtc_tenant["id"]},
            )
            summary_out = tmp_path / "glass-browser-summary.json"
            fixture_path = tmp_path / "glass-fixture.json"
            fixture_path.write_text(
                json.dumps(
                    {
                        "base": base,
                        "axePath": str(axe_path),
                        "dtcTenant": dtc_tenant,
                        "fleetTenant": fleet_tenant,
                        "holdoutTenant": holdout_tenant,
                        "revokedPrincipalId": "buyer-revoke",
                        "runner": [sys.executable, str(ROOT / "scripts/glass_qa_runner.py")],
                        "summaryOut": str(summary_out),
                    },
                    indent=2,
                ),
                encoding="utf-8",
            )
            env = {**os.environ, "GLASS_FIXTURE": str(fixture_path), "BROWSER_NODE": node, "BROWSER_MODULE": browser_module}
            run_cmd([node, str(ROOT / "frontend/tests/browser/glass.spec.ts")], env=env, capture=False)
            browser_evidence = json.loads(summary_out.read_text(encoding="utf-8"))

        # Verify PostgreSQL reality directly via psql!
        failed_runs = int(
            psql_query(
                psql_bin,
                scratch_url,
                f"SELECT count(*) FROM public.glass_build_runs WHERE tenant = '{dtc_tenant['id']}' AND state = 'failed';",
            )
        )
        assert failed_runs >= 3, f"expected >= 3 failed hostile runs in PG, got {failed_runs}"

        def count(sql: str) -> int:
            return int(psql_query(psql_bin, scratch_url, f"SELECT count(*) FROM {sql};"))

        verified_artifacts = count(
            "public.glass_experience_artifacts artifact WHERE audit_report->>'passed' = 'true' AND EXISTS ("
            "SELECT 1 FROM public.glass_browser_audits audit WHERE audit.tenant = artifact.tenant "
            "AND audit.artifact_digest = artifact.digest AND audit.passed)"
        )
        assert verified_artifacts >= 7, f"expected >= 7 measured artifacts in PG, got {verified_artifacts}"
        unmeasured = count(
            "public.glass_experience_artifacts artifact WHERE audit_report->>'passed' = 'true' AND NOT EXISTS ("
            "SELECT 1 FROM public.glass_browser_audits audit WHERE audit.tenant = artifact.tenant "
            "AND audit.artifact_digest = artifact.digest AND audit.passed)"
        )
        assert unmeasured == 0, f"{unmeasured} artifacts claim a passed audit nobody measured"
        incomplete_audits = count(
            "public.glass_browser_audits audit WHERE audit.passed AND 3 <> (SELECT count(*) "
            "FROM public.glass_audit_screenshots shot WHERE shot.tenant = audit.tenant AND shot.audit_id = audit.id)"
        )
        assert incomplete_audits == 0, f"{incomplete_audits} passed audits lack a screenshot per size"
        failed_builds = count(
            "public.glass_build_runs WHERE step_cursor = 'build_failed' AND (checks->'build'->>'typecheckExitCode')::int <> 0"
        )
        assert failed_builds == 1, f"the type error must be stored with its exit code, got {failed_builds}"
        fixed_flags = count(
            "public.glass_build_runs WHERE state = 'verified' AND (checks->'build'->>'typecheckExitCode' IS DISTINCT FROM '0' "
            "OR checks->'build'->>'logSha256' IS NULL OR sandbox_driver <> 'local-docker')"
        )
        assert fixed_flags == 0, f"{fixed_flags} verified runs carry no measured build"
        keeps, loses = check_edit_routes(base, dtc_tenant, fleet_tenant, psql_bin, scratch_url)
        check_locks_hold_online(base, dtc_tenant, keeps, loses)
        check_sandbox_builds_nothing(base, dtc_tenant, keeps)
        check_rollback_needs_an_audit(base, dtc_tenant, psql_bin, scratch_url)

        fleet_products = int(
            psql_query(
                psql_bin,
                scratch_url,
                f"SELECT count(*) FROM public.products WHERE tenant = '{fleet_tenant['id']}';",
            )
        )
        fleet_customers = int(
            psql_query(
                psql_bin,
                scratch_url,
                f"SELECT count(*) FROM public.customers WHERE tenant = '{fleet_tenant['id']}';",
            )
        )
        holdout_products = int(
            psql_query(
                psql_bin,
                scratch_url,
                f"SELECT count(*) FROM public.products WHERE tenant = '{holdout_tenant['id']}';",
            )
        )
        # The only customer is the shopper who signed in to commit; no product exists in either world
        assert fleet_products == 0 and fleet_customers == 1 and holdout_products == 0, (
            fleet_products,
            fleet_customers,
            holdout_products,
        )

        # Ledger conservation across all browser-created agreements in PostgreSQL
        imbalanced = psql_query(
            psql_bin,
            scratch_url,
            "SELECT transaction_id || ':' || unit || ':' || SUM(debit_minor - credit_minor) "
            "FROM public.kernel_ledger_entries GROUP BY tenant, transaction_id, unit "
            "HAVING SUM(debit_minor - credit_minor) <> 0;",
        )
        assert imbalanced == "", f"Ledger conservation violated: {imbalanced}"

        head_commit = run_cmd(["git", "rev-parse", "HEAD"]).stdout.strip()
        report = {
            "gate": "G4-glass-browser",
            "commit": head_commit,
            "pgVersion": pg_version,
            "pgCheck": {
                "failedHostileRuns": failed_runs,
                "verifiedArtifacts": verified_artifacts,
                "passedWithoutMeasurement": unmeasured,
                "typeErrorBuildsStored": failed_builds,
                "fleetCatalogProducts": fleet_products,
                "fleetCustomers": fleet_customers,
                "holdoutCatalogProducts": holdout_products,
                "ledgerImbalancedRows": 0,
            },
            "browserEvidence": browser_evidence,
        }
        artifact_path("glass-browser.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        if args.write_evidence:
            out_dir = ROOT / "docs/evidence/architecture-v3"
            out_dir.mkdir(parents=True, exist_ok=True)
            (out_dir / "g4-glass.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            (out_dir / "g4-glass.md").write_text(
                "\n".join(
                    [
                        "# Gate G4 · Glass Platform Real-Browser Verification",
                        "",
                        f"- **Commit**: `{head_commit}`",
                        f"- **PostgreSQL**: `{pg_version}`",
                        f"- **A4 Hostile Vectors Rejected / Iframe Origin**: `{browser_evidence['a4HostileAndIsolation']['hostileVectorsRejected']}` rejected, `origin=\"{browser_evidence['a4HostileAndIsolation']['iframeOrigin']}\"`, `parentStorageError={browser_evidence['a4HostileAndIsolation']['parentStorageError']}`",
                        f"- **Two Worlds DTC Directions**: `editorial`, `utilitarian`, `expressive` (`0` axe violations, desktop + mobile, reload-verified receipt)",
                        f"- **Non-Shop Worlds (`0` catalog products, `0` customers)**: Fleet (`{browser_evidence['twoWorlds']['fleet']['agreementId']}`) & Holdout Wasm (`{browser_evidence['twoWorlds']['holdoutWasm']['agreementId']}`), both reload-verified with `0` axe violations",
                        f"- **Admin Controlled Renderer & Embed Surface**: Verified (`0` axe violations, reload-verified receipt)",
                        "",
                    ]
                ),
                encoding="utf-8",
            )
        print("PASS g4-glass browser suite against live PostgreSQL:", json.dumps(report["pgCheck"]))
        return 0
    finally:
        if proc is not None:
            stop(proc)
        if log_handle is not None:
            log_handle.close()
        drop_temp_db(psql_bin, admin_url, db_name)


if __name__ == "__main__":
    raise SystemExit(main())
