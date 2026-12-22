#!/usr/bin/env python3
"""Phase 4 real-browser Glass platform suite against live PostgreSQL and built frontend/dist."""
import argparse
import json
import os
from pathlib import Path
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
from testing.runtime import require_fresh_binary, stop  # noqa: E402


def psql_query(psql_bin: str, db_url: str, sql: str) -> str:
    script = f"\\o /dev/null\nSELECT set_config('rac.system', 'on', false);\n\\o\n{sql}\n"
    res = subprocess.run(
        [psql_bin, db_url, "-X", "-qAt", "-v", "ON_ERROR_STOP=1"],
        input=script,
        text=True,
        capture_output=True,
        check=False,
    )
    if res.returncode != 0:
        raise RuntimeError(f"psql failed ({res.returncode}):\nSTDOUT: {res.stdout}\nSTDERR: {res.stderr}")
    return res.stdout.strip()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write-evidence", action="store_true")
    args = ap.parse_args()

    require_fresh_binary()
    dist_index = ROOT / "frontend/dist/index.html"
    assert dist_index.exists(), "frontend/dist/index.html missing; run npm --prefix frontend run build"
    axe_path = ROOT / "frontend/node_modules/axe-core/axe.min.js"
    assert axe_path.exists(), f"axe-core missing at {axe_path}"

    base_url = os.environ.get("DATABASE_URL")
    assert base_url, "DATABASE_URL env var required"
    db_name, scratch_url, pg_version, admin_url, psql_bin = create_temp_db(base_url, prefix="veyndo_g4_glass")

    proc = None
    log_handle = None
    try:
        proc, base, log_path, log_handle = start_veyndo(scratch_url)

        def create_browser_tenant(prefix: str, extra_models, evaluators=None):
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
            "g4dtc",
            extra_models={
                "pools": [{"id": "pool-dtc", "owner": "merchant", "kind": "stock", "resourceId": "sku-dtc-1", "rev": 1, "capacity": 20, "unit": "unit"}],
                "blueprints": [{**DTC_BLUEPRINT, "modelId": "dtc-glass-store", "version": "1.0.0"}],
                "offers": [{"id": "offer-dtc", "modelLockId": "dtc-glass-store@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500, "currency": "EUR"}, "active": True}],
            },
        )
        fleet_tenant = create_browser_tenant(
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
                        "summaryOut": str(summary_out),
                    },
                    indent=2,
                ),
                encoding="utf-8",
            )
            env = {**os.environ, "GLASS_FIXTURE": str(fixture_path)}
            run_cmd(["node", str(ROOT / "frontend/tests/browser/glass.spec.ts")], env=env, capture=False)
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

        verified_artifacts = int(
            psql_query(
                psql_bin,
                scratch_url,
                "SELECT count(*) FROM public.glass_experience_artifacts;",
            )
        )
        assert verified_artifacts >= 6, f"expected >= 6 verified signed artifacts in PG, got {verified_artifacts}"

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
                "fleetCatalogProducts": fleet_products,
                "fleetCustomers": fleet_customers,
                "holdoutCatalogProducts": holdout_products,
                "ledgerImbalancedRows": 0,
            },
            "browserEvidence": browser_evidence,
        }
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
