#!/usr/bin/env python3
"""Independently reproducible Gate G2 verification suite: model algebra, A1/A2, 4 compositions, and shop demotion against real PostgreSQL 17.11."""
import argparse
from decimal import Decimal
import json
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))

FORBIDDEN_MODEL_BRANCH_RE = re.compile(r'"(?:dtc|dtc-retail|rental|subscription|marketplace|checkout-mixed-offer|checkout-composite)"')
COMPONENTS_PATH = ROOT / "components.json"
TRIAGE_PATH = ROOT / "docs/evidence/architecture-v2/foreign-table-triage.json"


def run_cmd(cmd, *, env=None, capture=False, check=True):
    res = subprocess.run(
        cmd,
        cwd=ROOT,
        env=env or os.environ.copy(),
        text=True,
        capture_output=capture,
        check=check,
    )
    if capture and res.stdout:
        print(res.stdout, end="")
    return res


def strip_cfg_test_blocks(source: str) -> str:
    """Exclude trailing `#[cfg(test)]` test modules when scanning production Ring-0 code for model-name branches."""
    idx = source.find("#[cfg(test)]")
    return source if idx == -1 else source[:idx]


def verify_zero_model_names_in_core():
    violations = []
    for folder in (ROOT / "crates/kernel/src", ROOT / "crates/host/src"):
        for path in sorted(folder.rglob("*.rs")):
            prod = strip_cfg_test_blocks(path.read_text(encoding="utf-8"))
            for lineno, line in enumerate(prod.splitlines(), 1):
                if line.lstrip().startswith("//") or "include_str!" in line:
                    continue
                if FORBIDDEN_MODEL_BRANCH_RE.search(line):
                    violations.append(f"{path.relative_to(ROOT)}:{lineno}: {line.strip()}")
    assert not violations, f"Forbidden model-name literals in kernel/host production code: {violations}"
    return 0


def verify_zero_unauthorized_foreign_accesses():
    run_cmd([sys.executable, "scripts/components.py"])
    comps = json.loads(COMPONENTS_PATH.read_text(encoding="utf-8"))["components"]
    triage = json.loads(TRIAGE_PATH.read_text(encoding="utf-8"))
    foreign_writes = []
    foreign_reads = []
    for comp, row in comps.items():
        for tbl, reason in row.get("foreign_tables", {}).items():
            kind = reason.split(":", 1)[0].strip()
            if kind == "write":
                foreign_writes.append((comp, tbl))
            else:
                foreign_reads.append((comp, tbl))
    assert not foreign_writes, f"Unauthorized foreign writes remain: {foreign_writes}"
    assert triage["unclassifiedCount"] == 0, triage
    cat_ac = [e for e in triage["entries"] if e.get("category") in ("A", "C")]
    assert not cat_ac, f"Category A/C items remain in triage: {cat_ac}"
    return len(foreign_reads)


def create_temp_db(base_url):
    parsed = urllib.parse.urlsplit(base_url)
    db_name = f"veyndo_g2_{uuid.uuid4().hex[:12]}"
    admin_url = urllib.parse.urlunsplit(parsed._replace(path="/postgres"))
    scratch_url = urllib.parse.urlunsplit(parsed._replace(path=f"/{db_name}"))
    psql_bin = os.environ.get("TEST_PSQL", "psql")
    pg_version = run_cmd(
        [psql_bin, admin_url, "-X", "-qAt", "-v", "ON_ERROR_STOP=1", "-c", "SELECT version();"],
        capture=True,
    ).stdout.strip()
    assert "PostgreSQL" in pg_version and "PGlite" not in pg_version, pg_version
    run_cmd(
        [psql_bin, admin_url, "-X", "-q", "-v", "ON_ERROR_STOP=1", "-c", f'CREATE DATABASE "{db_name}";'],
        capture=True,
    )
    return db_name, scratch_url, pg_version, admin_url, psql_bin


def drop_temp_db(psql_bin, admin_url, db_name):
    run_cmd(
        [
            psql_bin,
            admin_url,
            "-X",
            "-q",
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            f"SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{db_name}' AND pid <> pg_backend_pid();",
        ],
        check=False,
        capture=True,
    )
    run_cmd(
        [psql_bin, admin_url, "-X", "-q", "-v", "ON_ERROR_STOP=1", "-c", f'DROP DATABASE IF EXISTS "{db_name}";'],
        check=False,
        capture=True,
    )


def http_req(base, path, body=None, headers=None, method=None, expected=200):
    data = None if body is None else json.dumps(body).encode("utf-8")
    hdrs = {"Content-Type": "application/json", **(headers or {})}
    req = urllib.request.Request(
        base + path,
        data=data,
        headers=hdrs,
        method=method or ("POST" if body is not None else "GET"),
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace")
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            payload = {"raw": raw}
        assert err.code == expected, (path, err.code, expected, payload)
        return err.code, payload


def verify_dtc_strangler_over_http(scratch_url):
    from testing.runtime import serve, stop

    veyndo_bin = ROOT / "target/debug/veyndo"
    assert veyndo_bin.exists(), f"Missing compiled full binary: {veyndo_bin}"

    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    base = f"http://127.0.0.1:{port}"
    srv_env = {
        **os.environ,
        "DATABASE_URL": scratch_url,
        "BASE_URL": base,
        "BIND_ADDR": f"127.0.0.1:{port}",
        "MERCHANT_TOKEN": "quality-only-synthetic-bootstrap-credential",
        "APP_SERVICES": "{}",
        "SEED_DEMO": "true",
        "PROCESS_ROLE": "all",
        "TENANT_CONCURRENCY": "32",
        "RATE_LIMITS": "observe",
        "DB_POOL_MAX": "6",
        "DB_POOL_MIN": "0",
        "PLATFORM_SECRET_KEY": "07" * 32,
        "SHOP_DOMAIN_SUFFIX": "veyndo.ai",
        "CANONICAL_DOMAIN": "veyndo.ai",
    }

    with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False) as log_file:
        log_path = Path(log_file.name)
    try:
        with log_path.open("w") as log:
            proc = serve(srv_env, base, log)
            try:
                suffix = uuid.uuid4().hex[:8]
                _, ws = http_req(
                    base,
                    "/api/auth/register",
                    {
                        "workspaceId": f"dtc-g2-{suffix}",
                        "workspaceName": "DTC Retail Strangler Test",
                        "name": "DTC Merchant",
                        "email": f"dtc-{suffix}@example.test",
                        "password": "Synthetic-g2-password-2026!",
                    },
                )
                tenant = ws["workspace"]
                auth = {"x-tenant": tenant, "Authorization": "Bearer " + ws["token"]}
                public = {"x-tenant": tenant}

                # Confirm profiles/dtc-retail is listed declaratively alongside core profiles
                _, models = http_req(base, "/store-api/commerce/models", headers=public)
                ids = {m["id"] for m in models.get("models", [])}
                assert "dtc-retail" in ids, ids

                # Execute ordinary DTC cart -> checkout -> Ring-0 kernel projection rebuild
                pid = str(uuid.uuid4())
                http_req(
                    base,
                    "/api/merchant/products",
                    {
                        "id": pid,
                        "revision": 0,
                        "catalog": {
                            "active": True,
                            "parentId": None,
                            "productNumber": f"DTC-{pid[:8]}",
                            "options": {},
                            "categoryIds": [],
                        },
                        "commerce": {
                            "price": 19.99,
                            "taxRate": 19,
                            "stock": 10,
                            "minPurchase": 1,
                            "purchaseSteps": 1,
                            "maxPurchase": None,
                            "deliveryDays": 2,
                            "listPrice": None,
                            "advancedPrices": [],
                            "media": [],
                            "properties": {},
                        },
                        "extra": {},
                        "translations": {"en": {"name": "DTC Kernel Sensor", "description": "Reference physical SKU"}},
                    },
                    headers=auth,
                )
                _, cart = http_req(base, "/store-api/checkout/cart", {}, headers=public)
                buyer = {**public, "sw-context-token": cart["token"]}
                _, policy = http_req(base, "/store-api/legal", headers=buyer)
                http_req(
                    base,
                    "/store-api/privacy/consent",
                    {"policyVersion": policy["policyVersion"], "choices": {"analytics": False}},
                    headers=buyer,
                    method="PUT",
                )
                _, cart = http_req(
                    base,
                    "/store-api/checkout/cart/line-item",
                    {"items": [{"referencedId": pid, "quantity": 2}]},
                    headers=buyer,
                )
                addr = {
                    "name": "DTC Buyer",
                    "firstName": "DTC",
                    "lastName": "Buyer",
                    "street": "Hauptstr 1",
                    "postalCode": "10115",
                    "city": "Berlin",
                    "country": "DE",
                }
                sel = {
                    **cart["checkout"],
                    "customerEmail": f"dtc-buyer-{suffix}@example.test",
                    "address": addr,
                    "billingAddress": addr,
                }
                _, cart = http_req(
                    base,
                    "/store-api/checkout/context",
                    {"revision": cart["revision"], "checkout": sel},
                    headers=buyer,
                    method="PUT",
                )
                total_minor = str(int(Decimal(str(cart["price"]["totalPrice"])) * 100))
                _, order = http_req(
                    base,
                    "/store-api/checkout/order",
                    {},
                    headers={
                        **buyer,
                        "Idempotency-Key": f"dtc-g2-{suffix}",
                        "x-commerce-cart-revision": str(cart["revision"]),
                        "x-commerce-total-minor": total_minor,
                        "x-commerce-currency": "EUR",
                    },
                )
                order_id = order["id"]

                # Rebuild order view purely from Ring-0 kernel tables via /projection!
                _, proj = http_req(base, f"/api/merchant/orders/{order_id}/projection", headers=auth)
                assert proj["agreement"]["modelLockId"] == "dtc-retail@1.0.0", proj
                assert len(proj["obligations"]) == 5, proj["obligations"]
                assert len(proj["edges"]) == 4, proj["edges"]
                assert proj["ledgerAccounts"], "expected balanced receivable/revenue ledger accounts"

                # Run full P03 regression script against the exact same live server!
                run_cmd([sys.executable, "scripts/modular_commerce_p03.py"], env=srv_env)
                return order_id, proj["agreement"]["agreementDigest"]
            finally:
                stop(proc)
    finally:
        log_path.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json-out", help="Write structured Gate G2 summary JSON")
    parser.add_argument("--skip-http-dtc", action="store_true", help="Skip live HTTP binary DTC regression")
    args = parser.parse_args()

    base_url = os.environ.get(
        "DATABASE_URL",
        "postgres://commerce:ci-only-password@127.0.0.1:15487/commerce",
    )

    core_model_violations = verify_zero_model_names_in_core()
    print(f"PASS zero_model_names_in_core: {core_model_violations} branches in crates/kernel and crates/host")

    kept_reads = verify_zero_unauthorized_foreign_accesses()
    print(f"PASS zero_unauthorized_foreign_accesses: {kept_reads} documented Cat-B reads, 0 Cat A, 0 Cat C, 0 writes")

    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-kernel", "algebra"])
    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-host", "--features", "kernel", "composition"])
    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-host", "--features", "kernel", "profile"])
    print("PASS compile_time_unit_tests: algebra + composition + declarative profile suites")

    db_name, scratch_url, pg_version, admin_url, psql_bin = create_temp_db(base_url)
    http_dtc_info = None
    model_lock_digests = {}
    project_lock_digest = None
    try:
        pg_env = {**os.environ, "KERNEL_TEST_DATABASE_URL": scratch_url, "DATABASE_URL": scratch_url}
        alg_res = run_cmd(
            [
                "cargo",
                "test",
                "--offline",
                "-p",
                "veyndo-kernel",
                "--features",
                "server",
                "--test",
                "pg_model_algebra",
                "--",
                "--nocapture",
            ],
            env=pg_env,
            capture=True,
        )
        for m_digest in re.finditer(r"MODEL_LOCK_DIGEST ([a-zA-Z0-9_]+)=([0-9a-f]{64})", alg_res.stdout):
            model_lock_digests[m_digest.group(1)] = m_digest.group(2)
        m_proj = re.search(r"PROJECT_LOCK_DIGEST dtc_retail=([0-9a-f]{64})", alg_res.stdout)
        if m_proj:
            project_lock_digest = m_proj.group(1)
        assert len(model_lock_digests) == 4, f"Expected 4 deterministic ModelLock digests, got {model_lock_digests}"
        assert project_lock_digest is not None, "Expected deterministic ProjectLock digest"
        print("PASS pg_model_algebra: digest sensitivity, A1 double-submodel+Wasm, A2 upgrade+restart, 4 orthogonal compositions")

        if not args.skip_http_dtc:
            http_db_name, http_url, _, http_admin, _ = create_temp_db(base_url)
            try:
                order_id, agr_digest = verify_dtc_strangler_over_http(http_url)
                http_dtc_info = {"orderId": order_id, "agreementDigest": agr_digest, "p03Regression": "passed"}
                print(f"PASS http_dtc_strangler: order {order_id} bound dtc-retail@1.0.0 digest {agr_digest[:12]} + P03 passed")
            finally:
                drop_temp_db(psql_bin, http_admin, http_db_name)
    finally:
        drop_temp_db(psql_bin, admin_url, db_name)

    summary = {
        "gate": "G2",
        "postgresVersion": pg_version,
        "coreModelNameBranches": core_model_violations,
        "foreignReadsCategoryB": kept_reads,
        "foreignWrites": 0,
        "projectLockDigest": project_lock_digest,
        "modelLockDigests": model_lock_digests,
        "checks": {
            "parameter_and_unit_digest_sensitivity": "passed",
            "double_submodel_and_unknown_wasm_plugin": "passed (A1)",
            "upgrade_and_restart_preserves_running_agreements": "passed (A2)",
            "composition_1_dtc_retail": "passed (partial delivery + return reversal)",
            "composition_2_equipment_fleet": "passed (time-window + escrow + Wasm meter + 80/20 split, zero shop)",
            "composition_3_b2b_rfq": "passed (mandate threshold + negotiated offer + close-once + adjustment)",
            "composition_4_holdout_foreign_wasm": "passed (zero kernel/host patches)",
            "http_dtc_strangler_and_p03": "skipped" if args.skip_http_dtc else "passed",
        },
        "httpDtcSample": http_dtc_info,
    }
    if args.json_out:
        out = Path(args.json_out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
