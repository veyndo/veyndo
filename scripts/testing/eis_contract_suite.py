#!/usr/bin/env python3
"""Phase 3 / Gate G3 Economic Instruction Set (EIS v1) & ActionSpace end-to-end verification suite against real PostgreSQL."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import urllib.parse
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))
sys.path.insert(0, str(ROOT / "sdks/python"))

from testing import eis_access_checks  # noqa: E402
from testing.database import client, create_temp_db, drop_temp_db  # noqa: E402,F401
from testing.runtime import artifact_path, require_fresh_binary, serve, stop  # noqa: E402
from veyndo_sdk import Auth, VeyndoClient, VeyndoError  # noqa: E402

CLI_BIN = ROOT / "sdks/cli/target/debug/veyndo"
KERNEL_BIN = ROOT / "target/debug/veyndo-kernel"
APP_BIN = ROOT / "target/debug/veyndo"
BOOTSTRAP = "quality-only-synthetic-bootstrap-credential"
DTC_BLUEPRINT = json.loads((ROOT / "profiles/dtc-retail/blueprint.json").read_text(encoding="utf-8"))

def make_wit_component_wat(net_expr_wat: str) -> str:
    return f"""
(component
  (core module $m
    (memory (export "memory") 1 4)
    (global $bump (mut i32) (i32.const 4096))
    (data (i32.const 64) "ok")

    (func (export "cabi_realloc") (param $orig i32) (param $old_size i32) (param $align i32) (param $new_size i32) (result i32)
      (local $ptr i32)
      (local $mask i32)
      (local.set $mask (i32.sub (local.get $align) (i32.const 1)))
      (local.set $ptr (i32.and (i32.add (global.get $bump) (local.get $mask)) (i32.xor (local.get $mask) (i32.const -1))))
      (global.set $bump (i32.add (local.get $ptr) (local.get $new_size)))
      (local.get $ptr)
    )

    (func (export "evaluate-line")
      (param $sel_ptr i32) (param $sel_len i32)
      (param $unit_minor i64) (param $qty i64) (param $usage i64)
      (param $tax_bps i32) (param $cur_ptr i32) (param $cur_len i32)
      (result i32)
      (local $total_units i64)
      (local $net_minor i64)
      (local $tax_minor i64)
      (local $total_minor i64)
      (local $line_ptr i32)
      (local $res_ptr i32)

      (local.set $total_units (i64.add (local.get $qty) (local.get $usage)))
      (local.set $net_minor {net_expr_wat})
      (local.set $tax_minor (i64.div_s (i64.mul (local.get $net_minor) (i64.extend_i32_u (local.get $tax_bps))) (i64.const 10000)))
      (local.set $total_minor (i64.add (local.get $net_minor) (local.get $tax_minor)))

      (local.set $line_ptr (i32.const 1024))
      (i32.store (local.get $line_ptr) (local.get $sel_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 4)) (local.get $sel_len))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 8)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 12)) (local.get $cur_len))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 16)) (local.get $unit_minor))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 24)) (local.get $total_units))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 32)) (local.get $total_minor))
      (i32.store (i32.add (local.get $line_ptr) (i32.const 40)) (local.get $tax_bps))
      (i64.store (i32.add (local.get $line_ptr) (i32.const 48)) (local.get $tax_minor))

      (local.set $res_ptr (i32.const 1280))
      (i32.store8 (local.get $res_ptr) (i32.const 1))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 4)) (i32.const 64))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 8)) (i32.const 2))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 12)) (local.get $line_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 16)) (i32.const 1))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 20)) (local.get $cur_ptr))
      (i32.store (i32.add (local.get $res_ptr) (i32.const 24)) (local.get $cur_len))
      (i64.store (i32.add (local.get $res_ptr) (i32.const 32)) (local.get $total_minor))
      (i64.store (i32.add (local.get $res_ptr) (i32.const 40)) (local.get $tax_minor))
      (local.get $res_ptr)
    )
  )
  (core instance $mi (instantiate $m))
  (alias core export $mi "memory" (core memory $mem))
  (alias core export $mi "cabi_realloc" (core func $realloc))

  (type $priced-line (record
    (field "line-id" string)
    (field "unit" string)
    (field "unit-minor" s64)
    (field "quantity" u64)
    (field "total-minor" s64)
    (field "tax-bps" u32)
    (field "tax-minor" s64)
  ))
  (type $eval-result (record
    (field "accepted" bool)
    (field "reason-code" string)
    (field "lines" (list $priced-line))
    (field "currency" string)
    (field "total-minor" s64)
    (field "tax-minor" s64)
  ))
  (func $evaluate-line
    (param "selection-key" string)
    (param "unit-minor" s64)
    (param "quantity" u64)
    (param "usage-units" u64)
    (param "tax-bps" u32)
    (param "currency" string)
    (result $eval-result)
    (canon lift (core func $mi "evaluate-line") (memory $mem) (realloc $realloc))
  )
  (instance $evaluator
    (export "priced-line" (type $priced-line))
    (export "evaluation-result" (type $eval-result))
    (export "evaluate-line" (func $evaluate-line))
  )
  (export "veyndo:kernel/evaluator@1.0.0" (instance $evaluator))
)
""".strip()


# Brand-new unseen Wasm evaluator: total = (unit_minor + 250) * qty + usage_units * 75
UNSEEN_G3_WAT = make_wit_component_wat(
    "(i64.add (i64.mul (i64.add (local.get $unit_minor) (i64.const 250)) (local.get $qty)) (i64.mul (local.get $usage) (i64.const 75)))"
)

# Second unseen foreign Wasm evaluator for Holdout marketplace/escrow composition: total = unit_minor * qty + usage * 120 + 500
HOLDOUT_WASM_WAT = make_wit_component_wat(
    "(i64.add (i64.add (i64.mul (local.get $unit_minor) (local.get $qty)) (i64.mul (local.get $usage) (i64.const 120))) (i64.const 500))"
)

# Evaluator pinned by an offer in the access checks: total = unit_minor * qty + 500
FLAT_FEE_WAT = make_wit_component_wat(
    "(i64.add (i64.mul (local.get $unit_minor) (local.get $qty)) (i64.const 500))"
)


def run_cmd(cmd, env=None, capture=True, check=True, cwd=ROOT):
    res = subprocess.run(cmd, cwd=cwd, env=env, text=True, capture_output=capture, check=False)
    if check and res.returncode != 0:
        raise RuntimeError(f"Command {cmd} failed ({res.returncode}):\nSTDOUT: {res.stdout}\nSTDERR: {res.stderr}")
    return res


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def http_req(base, path, body=None, headers=None, method=None, expected=None):
    data = None if body is None else json.dumps(body).encode("utf-8")
    hdrs = {"Content-Type": "application/json", **(headers or {})}
    req = urllib.request.Request(base + path, data=data, headers=hdrs, method=method or ("POST" if body is not None else "GET"))
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            payload = json.loads(resp.read().decode("utf-8"))
            if expected is not None:
                assert resp.status == expected, (path, resp.status, expected, payload)
            return resp.status, payload
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace")
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            payload = {"raw": raw}
        if expected is not None:
            assert err.code == expected, (path, err.code, expected, payload)
        return err.code, payload


def start_veyndo(scratch_url):
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = {
        **os.environ,
        "DATABASE_URL": scratch_url,
        "BASE_URL": base,
        "BIND_ADDR": f"127.0.0.1:{port}",
        "MERCHANT_TOKEN": BOOTSTRAP,
        "APP_SERVICES": "{}",
        "SEED_DEMO": "false",
        "PROCESS_ROLE": "all",
        "TENANT_CONCURRENCY": "32",
        "RATE_LIMITS": "observe",
        "DB_POOL_MAX": "8",
        "DB_POOL_MIN": "0",
        "PLATFORM_SECRET_KEY": "07" * 32,
        "SHOP_DOMAIN_SUFFIX": "veyndo.ai",
        "CANONICAL_DOMAIN": "veyndo.ai",
    }
    with tempfile.NamedTemporaryFile("w", suffix=".log", delete=False) as tf:
        log_path = Path(tf.name)
    log_handle = log_path.open("w")
    try:
        proc = serve(env, base, log_handle)
        return proc, base, log_path, log_handle
    except Exception as exc:
        log_handle.flush()
        logs = log_path.read_text(encoding="utf-8", errors="replace")
        raise RuntimeError(f"veyndo failed startup ({exc}):\n{logs[-2000:]}") from exc


def kernel_tables():
    """The tables the kernel's own migrations create, with their ledger."""
    scripts = [path.read_text() for path in sorted((ROOT / "migrations/kernel").glob("*.sql"))]
    return {"kernel_migrations", *(name for script in scripts for name in re.findall(r"CREATE TABLE (?:IF NOT EXISTS )?(?:public\.)?(\w+)", script))}


def start_kernel_binary(scratch_url):
    assert KERNEL_BIN.exists(), f"Missing {KERNEL_BIN}; build workspace bins first"
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = {
        **os.environ,
        "DATABASE_URL": scratch_url,
        "KERNEL_BIND_ADDR": f"127.0.0.1:{port}",
    }
    with tempfile.NamedTemporaryFile("w", suffix=".kernel.log", delete=False) as tf:
        log_path = Path(tf.name)
    log_handle = log_path.open("w")
    proc = subprocess.Popen([str(KERNEL_BIN)], cwd=ROOT, env=env, stdout=log_handle, stderr=log_handle)
    last_err = None
    for _ in range(100):
        if proc.poll() is not None:
            raise RuntimeError(f"veyndo-kernel exited early: {log_path.read_text()[:400]}")
        try:
            st, body = http_req(base, "/health")
            last_err = (st, body)
            if st == 200 and body.get("mode") == "ring0-empty-host":
                assert set(body["tables"]) == kernel_tables() and body["tableCount"] == len(body["tables"]), body
                return proc, base, log_path, log_handle
        except AssertionError:
            stop(proc)
            raise
        except Exception as exc:
            last_err = repr(exc)
            time.sleep(0.1)
    stop(proc)
    log_handle.flush()
    raise RuntimeError(f"veyndo-kernel failed readiness check (last={last_err}):\n{log_path.read_text(encoding='utf-8', errors='replace')[-2000:]}")


def register_tenant_and_key(base, name_prefix, permissions=None):
    clean_prefix = name_prefix.replace("_", "-")
    suffix = uuid.uuid4().hex[:8]
    ws_id = f"{clean_prefix}-{suffix}"
    st, ws = http_req(
        base,
        "/api/auth/register",
        {
            "workspaceId": ws_id,
            "workspaceName": f"G3 {clean_prefix}",
            "email": f"{clean_prefix}-{suffix}@example.test",
            "name": "G3 Operator",
            "password": "Synthetic-g3-password-2026!",
        },
        expected=200,
    )
    assert st == 200
    token = ws["token"]
    tenant = ws["workspace"]
    perms = permissions or [
        "settings.read",
        "settings.write",
        "orders.read",
        "orders.write",
        "payments.manage",
        "b2b.manage",
        "apps.read",
    ]
    _, key_res = http_req(
        base,
        "/api/workspace/integrations",
        {"name": f"g3-{name_prefix}", "permissions": perms, "expiresInDays": 1},
        headers={"Authorization": f"Bearer {token}", "x-tenant": tenant},
        expected=200,
    )
    api_key = key_res["key"]
    hdrs = {"Authorization": f"Bearer {api_key}", "x-tenant": tenant}
    return tenant, token, api_key, hdrs


def owner(tenant, token):
    """The headers of the person who runs the shop. Only they give their own access, and the keys that act as them, a mandate."""
    return {"Authorization": f"Bearer {token}", "x-tenant": tenant}


def register_buyer(base, tenant, admin):
    """A signed-in customer with a buyer mandate: their session headers and kernel principal."""
    address = {"firstName": "Contract", "lastName": "Buyer", "name": "Contract Buyer", "street": "Hauptstr 1", "postalCode": "10115", "city": "Berlin", "country": "DE"}
    _, made = http_req(
        base,
        "/store-api/account/register",
        {"name": "Contract Buyer", "firstName": "Contract", "lastName": "Buyer", "email": f"buyer-{uuid.uuid4().hex[:8]}@example.test",
         "password": "Synthetic-g3-buyer-2026!", "billingAddress": address, "shippingAddress": address},
        headers={"x-tenant": tenant},
        expected=200,
    )
    headers = {"x-tenant": tenant, "x-customer-token": made["customerToken"]}
    _, space = http_req(base, "/store-api/commerce/eis/action-space", headers=headers, expected=200)
    principal = space["actor"]
    http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {"principals": [{"id": principal, "partyRef": principal.removeprefix("principal:"), "displayKind": "customer", "active": True}],
         "mandates": [{"id": f"m-{principal}", "principalId": principal, "role": "buyer", "allowedActions": ["accept_amendment"], "active": True}]},
        headers=admin,
        expected=200,
    )
    return headers, principal


def accept_as_buyer(base, buyer, proposal, idem):
    """The customer accepts the seller's stored proposal by its digest."""
    args = {"agreementId": proposal["agreementId"], "amendmentId": proposal["id"], "proposalDigest": proposal["digest"]}
    _, out = http_req(base, "/store-api/commerce/eis/execute", {"verb": "accept_amendment", "args": args}, headers={**buyer, "Idempotency-Key": idem}, expected=200)
    return out


def normalize_receipt(rec):
    return {
        "operation": rec["operation"],
        "revision": rec["revision"],
        "hasActor": bool(rec.get("actor")),
        "events": rec["events"],
        "externalStatus": rec.get("externalStatus"),
        "nextActions": [re.sub(r":[0-9a-f-]{36}", ":<uuid>", a) for a in rec.get("nextActions", [])],
        "affectedCount": len(rec.get("affectedIds", [])),
    }


def check_zero_catchall_and_100pct_resolution(base, kernel_base):
    # 1. Verify empty-host veyndo-kernel exposes EIS endpoints and MCP cleanly
    _, k_verbs = http_req(kernel_base, "/api/v1/kernel/eis/verbs", expected=200)
    assert len(k_verbs["verbs"]) == 14
    _, k_mcp = http_req(
        kernel_base,
        "/mcp",
        {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"tenant": "empty-probe", "principalId": "op"}},
        expected=200,
    )
    assert len(k_mcp["result"]["tools"]) >= 14

    # 2. Tenant setup + restricted key test
    tenant, token, api_key, hdrs = register_tenant_and_key(base, "g3zero")
    _, _, _, ro_cat_hdrs = register_tenant_and_key(base, "g3ro", permissions=["catalog.read"])
    ro_cat_hdrs = {**ro_cat_hdrs, "x-tenant": tenant}

    _, verbs_doc = http_req(base, "/api/merchant/commerce/eis/verbs", headers=hdrs, expected=200)
    verb_names = [v["verb"] for v in verbs_doc["verbs"]]
    assert len(verb_names) == 14, verb_names

    # Provision principal, limited mandate, pool, and multi-edge DAG model (step1 -> step2)
    bp = {
        "modelId": "g3-dag-check",
        "version": "1.0.0",
        "requiredCapabilities": ["orders.manage"],
        "pinnedPorts": {},
        "parameters": {"baseMinor": {"unit": "money", "required": True, "min": 0, "currency": "USD"}},
        "values": {"baseMinor": {"amountMinor": 1500, "currency": "USD"}},
        "obligations": [
            {
                "nodeKey": "step_one",
                "debtorParty": "merchant",
                "creditorParty": "buyer",
                "typeUri": "veyndo:g3:step_one",
                "payload": {},
                "state": "ready",
                "triggerKind": "manual",
            },
            {
                "nodeKey": "step_two",
                "debtorParty": "merchant",
                "creditorParty": "buyer",
                "typeUri": "veyndo:g3:step_two",
                "payload": {},
                "state": "ready",
                "triggerKind": "manual",
            },
        ],
        "edges": [{"fromNode": "step_one", "toNode": "step_two"}],
        "submodels": [],
        "crossEdges": [],
        "exports": ["step_two"],
    }
    setup_body = {
        "principals": [
            {"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True},
            {"id": "buyer-g3", "partyRef": "party:buyer-g3", "displayKind": "customer", "active": True},
        ],
        "mandates": [
            {
                "id": "m-op",
                "principalId": "@self",
                "role": "merchant",
                "allowedActions": ["*"],
                "active": True,
            },
            {
                "id": "m-buyer",
                "principalId": "buyer-g3",
                "role": "buyer",
                "allowedActions": ["reserve_allocation", "request_quote", "commit_agreement", "submit_attestation"],
                "budgetCeilingMinor": 500000,
                "budgetUnit": "USD",
                "active": True,
            },
        ],
        "pools": [
            {"id": "pool-g3", "owner": "g3", "kind": "unit", "resourceId": "res-1", "rev": 1, "capacity": 5, "unit": "unit"}
        ],
        "blueprints": [bp],
        "offers": [
            {"id": "offer-g3", "modelLockId": "g3-dag-check@1.0.0", "offerVersion": 1, "parameters": {"baseMinor": 1500}, "active": True}
        ],
    }
    http_req(base, "/api/merchant/commerce/eis/setup", setup_body, headers=owner(tenant, token), expected=200)

    # RBAC check: catalog-only key rejected before any DB write
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "reserve_allocation", "args": {"poolId": "pool-g3", "quantity": 1, "ttlSeconds": 60}}, headers={**ro_cat_hdrs, "Idempotency-Key": "ro-deny"}, expected=403)

    # Storefront buyer scope check: merchant verb blocked on storefront endpoint
    http_req(base, "/store-api/commerce/eis/execute", {"verb": "close_billing_period", "principalId": "buyer-g3", "args": {"agreementId": "none", "periodKey": "p"}}, headers={"x-tenant": tenant, "Idempotency-Key": "sf-deny"}, expected=403)

    # A merchant server holds capacity for its buyer on the storefront endpoint
    sf_res_st, sf_res = http_req(
        base,
        "/store-api/commerce/eis/execute",
        {"verb": "reserve_allocation", "principalId": "buyer-g3", "args": {"poolId": "pool-g3", "quantity": 1, "ttlSeconds": 60}},
        headers={**hdrs, "Idempotency-Key": "sf-hold-1"},
        expected=200,
    )
    assert sf_res_st == 200

    # Negative controls BEFORE DB writes:
    # A) unknown verb
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "unknown_magic_verb", "args": {}}, headers={**hdrs, "Idempotency-Key": "neg-unk"}, expected=400)
    # B) bad schema (unknown field + missing required)
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "request_quote", "args": {"offerId": "offer-g3", "offerVersion": 1, "bogusClientPrice": 1}}, headers={**hdrs, "Idempotency-Key": "neg-schema"}, expected=400)
    # C) missing valuation port binding
    http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "request_quote",
            "args": {
                "offerId": "offer-g3",
                "offerVersion": 1,
                "valuationPortId": "unregistered.wasm@9.9.9",
                "valuationInput": {"selectionKey": "s", "unitMinor": 1500, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000},
            },
        },
        headers={**hdrs, "Idempotency-Key": "neg-port"},
        expected=400,
    )

    # Quote + commit cleanly, then verify DAG precondition enforcement
    _, q_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "request_quote",
            "args": {
                "offerId": "offer-g3",
                "offerVersion": 1,
                "valuationInput": {"selectionKey": "s", "unitMinor": 1500, "quantity": 2, "usageUnits": 0, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000},
            },
        },
        headers={**hdrs, "Idempotency-Key": "g3-quote-1"},
        expected=200,
    )
    quote_id = q_rec["result"]["quote"]["id"]
    _, agr_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "commit_agreement", "args": {"quoteId": quote_id, "allocationIds": [sf_res["result"]["allocation"]["id"]]}},
        headers={**hdrs, "Idempotency-Key": "g3-commit-1"},
        expected=200,
    )
    agr_id = agr_rec["result"]["agreement"]["id"]

    # Check ActionSpace before step_one: step_two MUST be blocked!
    _, space_before = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr_id}", headers=hdrs, expected=200)
    action_node_keys = {a.get("obligationNodeKey") for a in space_before["actions"] if a["verb"] == "submit_attestation"}
    blocked_node_keys = {a.get("obligationNodeKey") for a in space_before["blockedActions"] if a["verb"] == "submit_attestation"}
    assert "step_one" in action_node_keys, space_before["actions"]
    assert "step_two" in blocked_node_keys, space_before["blockedActions"]

    # Trying to execute blocked step_two fails fail-closed BEFORE any write
    ob_two_id = next(a["defaults"]["obligationId"] for a in space_before["blockedActions"] if a.get("obligationNodeKey") == "step_two")
    http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "submit_attestation", "args": {"agreementId": agr_id, "obligationId": ob_two_id, "attestationType": "manual", "proofDigest": hashlib.sha256(b"p2").hexdigest()}},
        headers={**hdrs, "Idempotency-Key": "neg-precond"},
        expected=409,
    )

    # Every executable action advertised in ActionSpace executes 100% cleanly!
    ob_one_entry = next(a for a in space_before["actions"] if a.get("obligationNodeKey") == "step_one")
    _, att1 = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": ob_one_entry["verb"], "args": {**ob_one_entry["defaults"], "proofDigest": hashlib.sha256(b"p1").hexdigest()}},
        headers={**hdrs, "Idempotency-Key": "g3-att-1"},
        expected=200,
    )
    assert f"submit_attestation:{ob_two_id}" in att1["nextActions"], att1["nextActions"]

    # Now step_two unblocked -> attest step_two
    _, att2 = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "submit_attestation", "args": {"agreementId": agr_id, "obligationId": ob_two_id, "attestationType": "manual", "proofDigest": hashlib.sha256(b"p2").hexdigest()}},
        headers={**hdrs, "Idempotency-Key": "g3-att-2"},
        expected=200,
    )
    assert att2["operation"] == "submit_attestation"

    # Revoked mandate fails BEFORE any DB write!
    http_req(base, "/api/merchant/commerce/eis/setup", {"revokeMandates": ["m-op"]}, headers=hdrs, expected=200)
    http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "reserve_allocation", "args": {"poolId": "pool-g3", "quantity": 1, "ttlSeconds": 60}},
        headers={**hdrs, "Idempotency-Key": "neg-revoked"},
        expected=403,
    )
    _, space_revoked = http_req(base, "/api/merchant/commerce/eis/action-space", headers=hdrs, expected=200)
    assert not any(a["verb"] == "reserve_allocation" for a in space_revoked["actions"]), space_revoked["actions"]
    res_entry = next(a for a in space_revoked["blockedActions"] if a["verb"] == "reserve_allocation")
    assert res_entry["permitted"] is False and res_entry.get("denialReason")

    return {"passed": True, "verbsCount": len(verb_names), "emptyHostVerbsCount": len(k_verbs["verbs"])}


def check_cross_channel_receipt_equivalence(base):
    bp = {
        "modelId": "eq-model",
        "version": "1.0.0",
        "requiredCapabilities": ["orders.manage"],
        "pinnedPorts": {},
        "parameters": {"unitMinor": {"unit": "money", "required": True, "min": 0, "currency": "USD"}},
        "values": {"unitMinor": {"amountMinor": 2500, "currency": "USD"}},
        "obligations": [
            {
                "nodeKey": "deliver",
                "debtorParty": "merchant",
                "creditorParty": "buyer",
                "typeUri": "veyndo:eq:deliver",
                "payload": {},
                "state": "ready",
                "triggerKind": "manual",
            }
        ],
        "edges": [],
        "submodels": [],
        "crossEdges": [],
        "exports": ["deliver"],
    }
    setup_payload = {
        "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}],
        "mandates": [{"id": "m-op", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}],
        "pools": [{"id": "pool-eq", "owner": "eq", "kind": "unit", "resourceId": "eq-1", "rev": 1, "capacity": 10, "unit": "unit"}],
        "blueprints": [bp],
        "offers": [{"id": "offer-eq", "modelLockId": "eq-model@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500}, "active": True}],
    }

    channels = {}
    for idx, ch_name in enumerate(["http", "ts_sdk", "cli", "mcp", "python_sdk"]):
        tenant, token, api_key, hdrs = register_tenant_and_key(base, f"eq{ch_name}")
        http_req(base, "/api/merchant/commerce/eis/setup", setup_payload, headers=owner(tenant, token), expected=200)
        channels[ch_name] = {"tenant": tenant, "api_key": api_key, "hdrs": hdrs}

    proof = hashlib.sha256(b"eq-proof").hexdigest()
    quote_input = {"selectionKey": "eq-sku", "unitMinor": 2500, "quantity": 2, "usageUnits": 0, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000}

    # 1. HTTP channel
    h = channels["http"]["hdrs"]
    receipts_http = []
    _, r1 = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "reserve_allocation", "args": {"poolId": "pool-eq", "quantity": 1, "ttlSeconds": 120}}, headers={**h, "Idempotency-Key": "eq-1"}, expected=200)
    receipts_http.append(normalize_receipt(r1))
    _, r2 = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "request_quote", "args": {"offerId": "offer-eq", "offerVersion": 1, "valuationInput": quote_input}}, headers={**h, "Idempotency-Key": "eq-2"}, expected=200)
    receipts_http.append(normalize_receipt(r2))
    _, r3 = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "commit_agreement", "args": {"quoteId": r2["result"]["quote"]["id"], "allocationIds": [r1["result"]["allocation"]["id"]]}}, headers={**h, "Idempotency-Key": "eq-3"}, expected=200)
    receipts_http.append(normalize_receipt(r3))
    agr_id = r3["result"]["agreement"]["id"]
    _, sp_http = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr_id}", headers=h, expected=200)
    ob_id = next(a["defaults"]["obligationId"] for a in sp_http["actions"] if a["verb"] == "submit_attestation")
    _, r4 = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "submit_attestation", "args": {"agreementId": agr_id, "obligationId": ob_id, "attestationType": "manual", "proofDigest": proof}}, headers={**h, "Idempotency-Key": "eq-4"}, expected=200)
    receipts_http.append(normalize_receipt(r4))
    _, r5 = http_req(base, "/api/merchant/commerce/eis/query", {"verb": "read_ledger_statement", "args": {"agreementId": agr_id}}, headers=h, expected=200)
    receipts_http.append(normalize_receipt(r5))

    # 2. TypeScript SDK channel (Node 22 direct TypeScript execution!)
    ts_info = channels["ts_sdk"]
    ts_script = f"""
import {{ Auth, VeyndoClient }} from "{(ROOT / 'sdks/typescript/src/index.ts').as_posix()}";
const client = new VeyndoClient({{
  baseUrl: {json.dumps(base)},
  tenant: {json.dumps(ts_info['tenant'])},
  auth: Auth.integrationKey({json.dumps(ts_info['api_key'])}),
}});
const quoteInput = {json.dumps(quote_input)};
const r1 = await client.eis.reserveAllocation({{ poolId: "pool-eq", quantity: 1, ttlSeconds: 120 }}, {{ idempotencyKey: "eq-1" }});
const allocId = (r1.result as {{ allocation: {{ id: string }} }}).allocation.id;
const r2 = await client.eis.requestQuote({{ offerId: "offer-eq", offerVersion: 1, valuationInput: quoteInput }}, {{ idempotencyKey: "eq-2" }});
const quoteId = (r2.result as {{ quote: {{ id: string }} }}).quote.id;
const r3 = await client.eis.commitAgreement({{ quoteId, allocationIds: [allocId] }}, {{ idempotencyKey: "eq-3" }});
const agrId = (r3.result as {{ agreement: {{ id: string }} }}).agreement.id;
const sp = await client.eis.inspectActionSpace({{ agreementId: agrId }});
const obEntry = sp.actions.find((a) => a.verb === "submit_attestation")!;
const obId = (obEntry.defaults as {{ obligationId: string }}).obligationId;
const r4 = await client.eis.submitAttestation({{ agreementId: agrId, obligationId: obId, attestationType: "manual", proofDigest: {json.dumps(proof)} }}, {{ idempotencyKey: "eq-4" }});
const r5 = await client.eis.readLedgerStatement({{ agreementId: agrId }});
console.log(JSON.stringify([r1, r2, r3, r4, r5]));
"""
    with tempfile.NamedTemporaryFile("w", suffix=".ts", delete=False) as tf:
        tf.write(ts_script)
        ts_path = tf.name
    try:
        ts_out = run_cmd(["node", ts_path]).stdout
    finally:
        Path(ts_path).unlink(missing_ok=True)
    receipts_ts = [normalize_receipt(r) for r in json.loads(ts_out)]

    # 3. `veyndo` CLI channel
    assert CLI_BIN.exists(), f"Missing CLI binary at {CLI_BIN}"
    c_info = channels["cli"]
    cli_env = {**os.environ, "VEYNDO_API_KEY": c_info["api_key"], "VEYNDO_CONFIG_DIR": tempfile.mkdtemp(prefix="veyndo_cli_")}
    def cli_eis(args_list):
        out = run_cmd([
            str(CLI_BIN),
            "--server", base,
            "--shop", c_info["tenant"],
            "--json",
            "eis",
            *args_list,
        ], env=cli_env).stdout
        return json.loads(out)

    c1 = cli_eis(["exec", "reserve_allocation", "--args-json", json.dumps({"poolId": "pool-eq", "quantity": 1, "ttlSeconds": 120}), "--idempotency-key", "eq-1"])
    c2 = cli_eis(["exec", "request_quote", "--args-json", json.dumps({"offerId": "offer-eq", "offerVersion": 1, "valuationInput": quote_input}), "--idempotency-key", "eq-2"])
    c3 = cli_eis(["exec", "commit_agreement", "--args-json", json.dumps({"quoteId": c2["result"]["quote"]["id"], "allocationIds": [c1["result"]["allocation"]["id"]]}), "--idempotency-key", "eq-3"])
    c_agr = c3["result"]["agreement"]["id"]
    c_sp = cli_eis(["action-space", "--agreement-id", c_agr])
    c_ob = next(a["defaults"]["obligationId"] for a in c_sp["actions"] if a["verb"] == "submit_attestation")
    c4 = cli_eis(["exec", "submit_attestation", "--args-json", json.dumps({"agreementId": c_agr, "obligationId": c_ob, "attestationType": "manual", "proofDigest": proof}), "--idempotency-key", "eq-4"])
    c5 = cli_eis(["exec", "--query-only", "read_ledger_statement", "--args-json", json.dumps({"agreementId": c_agr})])
    receipts_cli = [normalize_receipt(r) for r in [c1, c2, c3, c4, c5]]

    # 4. MCP `/mcp` channel
    m_hdrs = channels["mcp"]["hdrs"]
    def mcp_call(tool_name, arguments, idem=None):
        req_hdrs = {**m_hdrs, **({"Idempotency-Key": idem} if idem else {})}
        _, res = http_req(base, "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool_name, "arguments": arguments}}, headers=req_hdrs, expected=200)
        assert not res["result"].get("isError"), res
        return res["result"]["structuredContent"]

    m1 = mcp_call("eis.reserve_allocation", {"poolId": "pool-eq", "quantity": 1, "ttlSeconds": 120}, "eq-1")
    m2 = mcp_call("eis.request_quote", {"offerId": "offer-eq", "offerVersion": 1, "valuationInput": quote_input}, "eq-2")
    m3 = mcp_call("eis.commit_agreement", {"quoteId": m2["result"]["quote"]["id"], "allocationIds": [m1["result"]["allocation"]["id"]]}, "eq-3")
    m_agr = m3["result"]["agreement"]["id"]
    m_sp = mcp_call("eis.inspect_action_space", {"agreementId": m_agr})["result"]
    m_ob = next(a["defaults"]["obligationId"] for a in m_sp["actions"] if a["verb"] == "submit_attestation")
    m4 = mcp_call("eis.submit_attestation", {"agreementId": m_agr, "obligationId": m_ob, "attestationType": "manual", "proofDigest": proof}, "eq-4")
    m5 = mcp_call("eis.read_ledger_statement", {"agreementId": m_agr})
    receipts_mcp = [normalize_receipt(r) for r in [m1, m2, m3, m4, m5]]

    # 5. Python SDK channel
    p_info = channels["python_sdk"]
    py_client = VeyndoClient(base, tenant=p_info["tenant"], auth=Auth.integration_key(p_info["api_key"]))
    p1 = py_client.eis.reserve_allocation({"poolId": "pool-eq", "quantity": 1, "ttlSeconds": 120}, idempotency_key="eq-1")
    p2 = py_client.eis.request_quote({"offerId": "offer-eq", "offerVersion": 1, "valuationInput": quote_input}, idempotency_key="eq-2")
    p3 = py_client.eis.commit_agreement({"quoteId": p2["result"]["quote"]["id"], "allocationIds": [p1["result"]["allocation"]["id"]]}, idempotency_key="eq-3")
    p_agr = p3["result"]["agreement"]["id"]
    p_sp = py_client.eis.inspect_action_space(agreement_id=p_agr)
    p_ob = next(a["defaults"]["obligationId"] for a in p_sp["actions"] if a["verb"] == "submit_attestation")
    p4 = py_client.eis.submit_attestation({"agreementId": p_agr, "obligationId": p_ob, "attestationType": "manual", "proofDigest": proof}, idempotency_key="eq-4")
    p5 = py_client.eis.read_ledger_statement({"agreementId": p_agr})
    receipts_py = [normalize_receipt(r) for r in [p1, p2, p3, p4, p5]]

    assert len({r["actor"] for r in [r1, r2, r3, r4, r5]}) == 1
    assert len({r["actor"] for r in [p1, p2, p3, p4, p5]}) == 1
    assert receipts_http == receipts_ts == receipts_cli == receipts_mcp == receipts_py, {
        "http": receipts_http,
        "ts": receipts_ts,
        "cli": receipts_cli,
        "mcp": receipts_mcp,
        "python": receipts_py,
    }
    return {"passed": True, "channels": ["http", "typescript_sdk", "cli", "mcp", "python_sdk"], "stepsVerified": 5}


def check_unknown_wasm_auto_discoverable(base, kernel_base):
    tenant, token, api_key, hdrs = register_tenant_and_key(base, "wasmplug")
    bp = {
        "modelId": "unseen-wasm-host-check",
        "version": "1.0.0",
        "requiredCapabilities": ["holdout.custom"],
        "pinnedPorts": {},
        "parameters": {"unitMinor": {"unit": "money", "required": True, "min": 0, "currency": "USD"}},
        "values": {"unitMinor": {"amountMinor": 2000, "currency": "USD"}},
        "obligations": [],
        "edges": [],
        "submodels": [],
        "crossEdges": [],
        "exports": [],
    }
    http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}],
            "mandates": [{"id": "m-op", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}],
            "blueprints": [bp],
            "offers": [{"id": "offer-wasm", "modelLockId": "unseen-wasm-host-check@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2000}, "active": True}],
        },
        headers=owner(tenant, token),
        expected=200,
    )

    # Register brand-new unseen Wasm plugin dynamically (zero host edits, zero restart!)
    _, reg = http_req(
        base,
        "/api/merchant/commerce/eis/evaluators",
        {
            "portId": "holdout.g3.wasm",
            "version": "1.0.0",
            "sourceWat": UNSEEN_G3_WAT,
            "unitSchema": {"formula": "(unit + 250) * qty + usage * 75"},
        },
        headers=hdrs,
        expected=200,
    )
    tool_name = reg["evaluator"]["mcpToolName"]
    assert tool_name == "eis.port.holdout_g3_wasm_1_0_0", reg

    # 1. Auto-discovered in inspect_action_space & /mcp tools/list
    _, space = http_req(base, "/api/merchant/commerce/eis/action-space", headers=hdrs, expected=200)
    assert any(t["name"] == tool_name for t in space["mcpTools"]), space["mcpTools"]
    _, mcp_list = http_req(base, "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}, headers=hdrs, expected=200)
    assert any(t["name"] == tool_name for t in mcp_list["result"]["tools"])

    # 2. Expected total = (2000 + 250)*3 + 4*75 = 7050 (tax 0)
    val_in = {"selectionKey": "w1", "unitMinor": 2000, "quantity": 3, "usageUnits": 4, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000}

    # 3. Execute via TypeScript SDK discoverAndExecute
    ts_script = f"""
import {{ Auth, VeyndoClient }} from "{(ROOT / 'sdks/typescript/src/index.ts').as_posix()}";
const c = new VeyndoClient({{ baseUrl: {json.dumps(base)}, tenant: {json.dumps(tenant)}, auth: Auth.integrationKey({json.dumps(api_key)}) }});
const rec = await c.eis.discoverAndExecute({json.dumps(tool_name)}, {{ offerId: "offer-wasm", offerVersion: 1, valuationInput: {json.dumps(val_in)} }}, {{ idempotencyKey: "w-ts" }});
console.log(JSON.stringify(rec));
"""
    with tempfile.NamedTemporaryFile("w", suffix=".ts", delete=False) as tf:
        tf.write(ts_script)
        tp = tf.name
    try:
        r_ts = json.loads(run_cmd(["node", tp]).stdout)
    finally:
        Path(tp).unlink(missing_ok=True)
    assert r_ts["result"]["quote"]["totalMinor"] == 7050, r_ts

    # 4. Execute via Python SDK discover_and_execute
    py_c = VeyndoClient(base, tenant=tenant, auth=Auth.integration_key(api_key))
    r_py = py_c.eis.discover_and_execute(tool_name, {"offerId": "offer-wasm", "offerVersion": 1, "valuationInput": val_in}, idempotency_key="w-py")
    assert r_py["result"]["quote"]["totalMinor"] == 7050, r_py

    # 5. Execute via CLI discover-exec
    wasm_cli_env = {**os.environ, "VEYNDO_API_KEY": api_key, "VEYNDO_CONFIG_DIR": tempfile.mkdtemp(prefix="veyndo_cli_")}
    r_cli = json.loads(run_cmd([
        str(CLI_BIN), "--server", base, "--shop", tenant, "--json",
        "eis", "discover-exec", tool_name, "--args-json", json.dumps({"offerId": "offer-wasm", "offerVersion": 1, "valuationInput": val_in}), "--idempotency-key", "w-cli",
    ], env=wasm_cli_env).stdout)
    assert r_cli["result"]["quote"]["totalMinor"] == 7050, r_cli

    # 6. Execute via MCP tools/call
    _, mcp_res = http_req(
        base,
        "/mcp",
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": tool_name, "arguments": {"offerId": "offer-wasm", "offerVersion": 1, "valuationInput": val_in}}},
        headers={**hdrs, "Idempotency-Key": "w-mcp"},
        expected=200,
    )
    r_mcp = mcp_res["result"]["structuredContent"]
    assert r_mcp["result"]["quote"]["totalMinor"] == 7050, r_mcp

    # 7. Also verify empty-host `veyndo-kernel` /mcp dynamically discovers & executes unseen Wasm plugin
    http_req(kernel_base, "/api/v1/kernel/eis/evaluators", {"tenant": "empty-w", "portId": "holdout.k.wasm", "version": "1.0.0", "sourceWat": UNSEEN_G3_WAT, "unitSchema": {}}, expected=200)
    http_req(kernel_base, "/api/v1/kernel/eis/verbs", expected=200)
    _, k_tools = http_req(kernel_base, "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"tenant": "empty-w", "principalId": "op"}}, expected=200)
    assert any(t["name"] == "eis.port.holdout_k_wasm_1_0_0" for t in k_tools["result"]["tools"])

    return {"passed": True, "discoveredToolName": tool_name, "computedTotalMinor": 7050}


def check_composed_checkout(base):
    from decimal import Decimal
    tenant, token, _, _ = register_tenant_and_key(base, "composed-checkout")
    suffix = uuid.uuid4().hex[:8]
    auth = {"x-tenant": tenant, "Authorization": "Bearer " + token}
    public = {"x-tenant": tenant}
    products = []
    for _ in range(2):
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
        products.append(pid)
    url = "/api/merchant/commerce/models/compile"
    body = {"rootId": "device-plan", "definitions": [], "versionReq": "=1.0.0",
            "composeProfiles": [{"id": "physical-goods", "version": "1.0.0"},
                                {"id": "digital-access", "version": "1.0.0"}]}
    body["composeProfiles"][0]["products"] = {"goods-delivery": products[1]}
    body["composeProfiles"][1]["products"] = {"digital-unlock": products[0]}
    _, preview = http_req(base, url, {**body, "previewOnly": True}, headers=auth, expected=200)
    _, published = http_req(base, url, {**body, "reviewedDigest": preview["reviewedDigest"]}, headers=auth, expected=200)
    items = []
    for index, line in enumerate(preview["offerPlan"]["lines"]):
        physical = line["commitment"] == "deliver"
        items.append({"referencedId": products[index], "quantity": 1, "offer": {
            "lineId": line["lineId"], "offerId": "offer:device-plan@1.0.0", "offerVersion": 1,
            "subject": {"tenant": tenant, "source": "catalog" if physical else "orders",
                        "resourceType": "product" if physical else "entitlement",
                        "id": products[index] if physical else "ent-device-plan-digital-access:digital-unlock", "version": "1"},
            "commitment": {"kind": line["commitment"]}, "charge": {"kind": line["charge"]}}})
    def checkout(items, attempt):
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
        status, cart = http_req(
            base,
            "/store-api/checkout/cart/line-item",
            {"items": items},
            headers=buyer,
        )
        if status != 200:
            return status, cart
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
        return http_req(
            base,
            "/store-api/checkout/order",
            {},
            headers={
                **buyer,
                "Idempotency-Key": f"composed-{suffix}-{attempt}",
                "x-commerce-cart-revision": str(cart["revision"]),
                "x-commerce-total-minor": total_minor,
                "x-commerce-currency": "EUR",
            },
        )
    # Even after a new offer goes live the existing cart must use its original lock.
    body["versionReq"] = "=2.0.0"
    _, updated = http_req(base, url, {**body, "previewOnly": True}, headers=auth, expected=200)
    http_req(base, url, {**body, "reviewedDigest": updated["reviewedDigest"]}, headers=auth, expected=200)
    status, rejected = checkout(items[:1], "partial")
    assert status == 409, (status, rejected)
    status, rejected = checkout([{**items[0], "referencedId": products[1]}, items[1]], "price-change")
    assert status == 409, (status, rejected)
    status, order = checkout(items, "complete")
    assert status == 200, (status, order)
    assert "id" in order, order
    order_id = order["id"]

    # Rebuild order view purely from Ring-0 kernel tables via /projection!
    _, proj = http_req(base, f"/api/merchant/orders/{order_id}/projection", headers=auth)
    assert proj["agreement"]["modelLockId"] == "device-plan@1.0.0", proj["agreement"]["modelLockId"]
    assert proj["agreement"]["modelLockDigest"] == published["digest"]
    assert len(proj["obligations"]) == 2
    _, bound = http_req(base, "/api/merchant/commerce/agreements/agr_" + order_id, headers=auth, expected=200)
    assert bound["parity"]["matches"], bound["parity"]
    return {"model": proj["agreement"]["modelLockId"], "lines": len(proj["obligations"])}


def check_versioned_composition(base):
    _, _, _, headers = register_tenant_and_key(base, "compose")
    catalog = "/store-api/commerce/models"
    compile_url = "/api/merchant/commerce/models/compile"

    def models(h):
        _, data = http_req(base, catalog, headers=h, expected=200)
        return {m["id"]: m for m in data["models"]}

    original = models(headers)
    ids = ["rental", "usage-billing", "booking-capacity", "digital-access"]
    refs = [{"id": i, "version": original[i]["version"]} for i in ids]
    refs[0]["resources"] = [{"lineId": "asset-loan", "resourceKey": "vehicle-pool"}]
    root = "fleet-contract"
    request = {"rootId": root, "versionReq": "=1.0.0", "definitions": [], "composeProfiles": refs}
    _, preview = http_req(base, compile_url, {**request, "previewOnly": True}, headers=headers, expected=200)
    assert len(preview["surfaces"]) == 4 and root not in models(headers)
    http_req(base, compile_url, {**request, "reviewedDigest": "stale"}, headers=headers, expected=409)
    assert root not in models(headers)
    _, first = http_req(base, compile_url, {**request, "reviewedDigest": preview["reviewedDigest"]}, headers=headers, expected=200)
    assert first["digest"] == preview["digest"]
    request["reviewedDigest"] = preview["reviewedDigest"]
    refs.reverse()
    _, replay = http_req(base, compile_url, request, headers=headers, expected=200)
    assert first["digest"] == replay["digest"]
    saved = models(headers)[root]
    assert saved["digest"] == first["digest"]
    keys = {line["lineId"]: line.get("resourceKey") for line in saved["offerPlan"]["lines"]}
    assert keys["rental:asset-loan"] == "vehicle-pool" and keys["booking-capacity:capacity-slot"] == "booking-capacity"
    expected_lines = {i + ":" + line["lineId"] for i in ids for line in original[i]["offerPlan"]["lines"]}
    assert {line["lineId"] for line in saved["offerPlan"]["lines"]} == expected_lines
    for channel in ("storefront", "agent", "admin", "embed"):
        _, plan = http_req(base, f"/api/merchant/commerce/tasks/{root}/{channel}", headers=headers, expected=200)
        assert plan["profileId"] == root and plan["profileVersion"] == "1.0.0" and plan["tasks"], plan
    agreements = "/api/merchant/commerce/agreements"
    binding = {"agreementId": "fleet-1", "modelId": root, "modelVersion": "1.0.0",
               "compiledDigest": first["digest"], "openObligations": len(expected_lines)}
    http_req(base, agreements, {**binding, "openObligations": 0}, headers=headers, expected=409)
    _, agreement = http_req(base, agreements, binding, headers=headers, expected=200)
    assert agreement["kernelOpenObligations"] == len(expected_lines)
    assert set(agreement["obligations"]) == expected_lines

    def review():
        _, current = http_req(base, compile_url, {**request, "previewOnly": True}, headers=headers, expected=200)
        request["reviewedDigest"] = current["reviewedDigest"]

    refs.pop()
    review()
    http_req(base, compile_url, request, headers=headers, expected=409)
    assert models(headers)[root] == saved
    request["versionReq"] = "=2.0.0"
    review()
    _, second = http_req(base, compile_url, request, headers=headers, expected=200)
    active = models(headers)[root]
    assert active["digest"] == second["digest"] != first["digest"] and active["version"] == "2.0.0"
    for remaining in reversed(range(len(expected_lines))):
        _, agreement = http_req(base, agreements + "/settle", {
            "agreementId": "fleet-1", "revision": agreement["revision"]}, headers=headers, expected=200)
        assert agreement["kernelOpenObligations"] == agreement["openObligations"] == remaining
    _, settled = http_req(base, agreements + "/fleet-1", headers=headers, expected=200)
    assert settled["parity"]["matches"] and settled["status"] == "settled", settled
    assert settled["modelVersion"] == "1.0.0" and settled["compiledDigest"] == first["digest"]
    refs[0]["version"] = "9.9.9"
    http_req(base, compile_url, request, headers=headers, expected=409)
    _, _, _, other = register_tenant_and_key(base, "isolated")
    assert root not in models(other)
    # Drive each catalog profile through the actual API, then repeat with all
    # profiles together. Assert against the original offers, not preview counts.
    catalog_ids = sorted(i for i, model in original.items() if model["source"] == "builtin")
    assert len(catalog_ids) == 13
    settled_lines = 0
    cases = [[i] for i in catalog_ids] + [catalog_ids]
    for number, subset in enumerate(cases):
        name = f"verified-model-{number}"
        body = {"rootId": name, "definitions": [], "versionReq": "=1.0.0",
                "composeProfiles": [{"id": i, "version": original[i]["version"]} for i in subset]}
        _, candidate = http_req(base, compile_url, {**body, "previewOnly": True}, headers=headers, expected=200)
        assert {p["channel"] for p in candidate["surfaces"] if p["tasks"]} == {"admin", "agent", "storefront", "embed"}
        _, published = http_req(base, compile_url, {**body, "reviewedDigest": candidate["reviewedDigest"]}, headers=headers, expected=200)
        expected = {i + ":" + line["lineId"] for i in subset for line in original[i]["offerPlan"]["lines"]}
        _, current = http_req(base, agreements, {
            "agreementId": name, "modelId": name, "modelVersion": "1.0.0",
            "compiledDigest": published["digest"], "openObligations": len(expected)}, headers=headers, expected=200)
        assert set(current["obligations"]) == expected
        for remaining in reversed(range(len(expected))):
            _, current = http_req(base, agreements + "/settle", {
                "agreementId": name, "revision": current["revision"]}, headers=headers, expected=200)
            assert current["kernelOpenObligations"] == current["openObligations"] == remaining
        _, final = http_req(base, agreements + "/" + name, headers=headers, expected=200)
        assert final["status"] == "settled" and final["parity"]["matches"]
        settled_lines += len(expected)
    return {"versions": 2, "channels": 4, "lines": len(expected_lines), "tenantIsolation": True,
            "additionalSettledAgreements": len(cases), "additionalSettledLines": settled_lines}


def check_four_orthogonal_compositions_via_eis(base):
    def eis_exec(hdrs, verb, args, idem):
        _, out = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": verb, "args": args}, headers={**hdrs, "Idempotency-Key": idem}, expected=200)
        return out

    def eis_query(hdrs, verb, args):
        _, out = http_req(base, "/api/merchant/commerce/eis/query", {"verb": verb, "args": args}, headers=hdrs, expected=200)
        return out

    # Composition 1: dtc-retail via EIS only
    tenant1, token1, _, h1 = register_tenant_and_key(base, "comp1dtc")
    _, s1 = http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}],
            "mandates": [{"id": "m-op", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}],
            "pools": [{"id": "sku-hoodie", "owner": "dtc", "kind": "sku", "resourceId": "hoodie-l", "rev": 1, "capacity": 5, "unit": "item"}],
            "blueprints": [DTC_BLUEPRINT],
            "offers": [{"id": "offer-dtc", "modelLockId": f"{DTC_BLUEPRINT['modelId']}@{DTC_BLUEPRINT['version']}", "offerVersion": 1, "parameters": {"unitMinor": 4000}, "active": True}],
        },
        headers=owner(tenant1, token1),
        expected=200,
    )
    buyer1, party1 = register_buyer(base, tenant1, h1)
    a1 = eis_exec(h1, "reserve_allocation", {"poolId": "sku-hoodie", "quantity": 2, "ttlSeconds": 300}, "c1-r")
    q1 = eis_exec(h1, "request_quote", {"offerId": "offer-dtc", "offerVersion": 1, "valuationInput": {"selectionKey": "hoodie-l", "unitMinor": 4000, "quantity": 2, "usageUnits": 0, "taxBps": 0, "currency": "EUR", "timeEpochSecs": 1700000000}}, "c1-q")
    qid1 = q1["result"]["quote"]["id"]
    c1 = eis_exec(h1, "commit_agreement", {"quoteId": qid1, "allocationIds": [a1["result"]["allocation"]["id"]], "partyIds": [s1["callerPrincipalId"], party1]}, "c1-c")
    agr1 = c1["result"]["agreement"]["id"]
    att_idx = 0
    while True:
        _, sp1 = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr1}", headers=h1, expected=200)
        pending = [a for a in sp1["actions"] if a["verb"] == "submit_attestation"]
        if not pending:
            break
        for act in pending:
            eis_exec(h1, "submit_attestation", {"agreementId": agr1, "obligationId": act["defaults"]["obligationId"], "attestationType": "fulfillment", "proofDigest": hashlib.sha256(f"c1-{att_idx}".encode()).hexdigest()}, f"c1-att-{att_idx}")
            att_idx += 1
    am1 = eis_exec(h1, "propose_amendment", {
        "agreementId": agr1,
        "reason": "partial_return_1_item",
        "deltaLedger": {
            "tenant": "default",
            "id": f"ltx-ret-{uuid.uuid4().hex[:6]}",
            "agreementId": agr1,
            "idempotencyKey": "c1-ret-ltx",
            "description": "Partial return refund reversal",
            "reversalsTxId": None,
            "entries": [
                {"id": f"le-{uuid.uuid4().hex[:8]}", "accountId": f"acct:rev:{DTC_BLUEPRINT['modelId']}:EUR", "unit": "EUR", "side": "debit", "amountMinor": 4000},
                {"id": f"le-{uuid.uuid4().hex[:8]}", "accountId": f"acct:ar:{qid1}:EUR", "unit": "EUR", "side": "credit", "amountMinor": 4000},
            ],
        },
    }, "c1-p")
    accept_as_buyer(base, buyer1, am1["result"]["amendment"], "c1-acc")
    led1 = eis_query(h1, "read_ledger_statement", {"agreementId": agr1})
    assert led1["result"]["conservedNetByUnit"].get("EUR") == 0, led1

    # Composition 2: External Equipment Fleet (0 catalog/customer!)
    tenant2, token2, _, h2 = register_tenant_and_key(base, "comp2fleet")
    fleet_bp = {
        "modelId": "external-fleet-eis",
        "version": "1.0.0",
        "requiredCapabilities": ["fleet.lease", "metering.usage"],
        "pinnedPorts": {},
        "parameters": {"depositMinor": {"unit": "money", "required": True, "min": 0, "currency": "EUR"}},
        "values": {"depositMinor": {"amountMinor": 50000, "currency": "EUR"}},
        "obligations": [
            {"nodeKey": "handover", "debtorParty": "merchant", "creditorParty": "buyer", "typeUri": "veyndo:fleet:handover", "payload": {}, "state": "ready", "triggerKind": "manual"},
            {"nodeKey": "return_asset", "debtorParty": "buyer", "creditorParty": "merchant", "typeUri": "veyndo:fleet:return", "payload": {"tariff": {"unit": "hours", "minorPerUnit": 500}}, "state": "ready", "triggerKind": "manual"},
        ],
        "edges": [{"fromNode": "handover", "toNode": "return_asset"}],
        "submodels": [],
        "crossEdges": [],
        "exports": ["return_asset"],
    }
    http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}],
            "mandates": [{"id": "m-op", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}],
            "pools": [{"id": "excavator-07", "owner": "fleet-partner", "kind": "machine", "resourceId": "exc-07", "rev": 1, "capacity": 1, "unit": "unit"}],
            "blueprints": [fleet_bp],
            "offers": [{"id": "offer-fleet", "modelLockId": "external-fleet-eis@1.0.0", "offerVersion": 1, "parameters": {"depositMinor": 50000}, "active": True}],
        },
        headers=owner(tenant2, token2),
        expected=200,
    )
    buyer2, party2 = register_buyer(base, tenant2, h2)
    a2 = eis_exec(h2, "reserve_allocation", {"poolId": "excavator-07", "quantity": 1, "ttlSeconds": 3600, "slotStartSecs": 1700000000, "slotEndSecs": 1700086400}, "c2-r1")
    # Overlap on same window MUST conflict
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "reserve_allocation", "args": {"poolId": "excavator-07", "quantity": 1, "ttlSeconds": 3600, "slotStartSecs": 1700010000, "slotEndSecs": 1700050000}}, headers={**h2, "Idempotency-Key": "c2-overlap"}, expected=409)
    q2 = eis_exec(h2, "request_quote", {"offerId": "offer-fleet", "offerVersion": 1, "valuationInput": {"selectionKey": "exc-07", "unitMinor": 20000, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "EUR", "timeEpochSecs": 1700000000}}, "c2-q")
    c2 = eis_exec(h2, "commit_agreement", {"quoteId": q2["result"]["quote"]["id"], "allocationIds": [a2["result"]["allocation"]["id"]], "partyIds": [party2]}, "c2-c")
    agr2 = c2["result"]["agreement"]["id"]
    _, sp2_a = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr2}", headers=h2, expected=200)
    ob_hand = next(a["defaults"]["obligationId"] for a in sp2_a["actions"] if a["obligationNodeKey"] == "handover")
    eis_exec(h2, "submit_attestation", {"agreementId": agr2, "obligationId": ob_hand, "attestationType": "handover", "proofDigest": hashlib.sha256(b"handover").hexdigest()}, "c2-h")
    eis_exec(h2, "record_meter_reading", {"agreementId": agr2, "periodKey": "2026-12", "meterKey": "engine_hours", "quantity": 12, "unit": "hours"}, "c2-m")
    eis_exec(h2, "close_billing_period", {"agreementId": agr2, "periodKey": "2026-12"}, "c2-close")
    _, sp2_b = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr2}", headers=h2, expected=200)
    ob_ret = next(a["defaults"]["obligationId"] for a in sp2_b["actions"] if a["obligationNodeKey"] == "return_asset")
    eis_exec(h2, "submit_attestation", {"agreementId": agr2, "obligationId": ob_ret, "attestationType": "return_clean", "proofDigest": hashlib.sha256(b"return").hexdigest()}, "c2-ret")
    am2 = eis_exec(h2, "propose_amendment", {
        "agreementId": agr2,
        "reason": "80_20_partner_split_settlement",
        "deltaLedger": {
            "tenant": "default",
            "id": f"ltx-split-{uuid.uuid4().hex[:6]}",
            "agreementId": agr2,
            "idempotencyKey": "c2-split-ltx",
            "description": "80/20 partner split from seller revenue",
            "reversalsTxId": None,
            "entries": [
                {"id": f"le-{uuid.uuid4().hex[:8]}", "accountId": "acct:rev:external-fleet-eis:EUR", "unit": "EUR", "side": "debit", "amountMinor": 20000},
                {"id": f"le-{uuid.uuid4().hex[:8]}", "accountId": f"acct:partner:{agr2}", "unit": "EUR", "side": "credit", "amountMinor": 16000},
                {"id": f"le-{uuid.uuid4().hex[:8]}", "accountId": f"acct:platform:{agr2}", "unit": "EUR", "side": "credit", "amountMinor": 4000},
            ],
        },
    }, "c2-sp")
    accept_as_buyer(base, buyer2, am2["result"]["amendment"], "c2-sp-acc")
    led2 = eis_query(h2, "read_ledger_statement", {"agreementId": agr2})
    assert led2["result"]["conservedNetByUnit"].get("EUR") == 0, led2

    # Composition 3: B2B RFQ with Mandate Approval Threshold + Close-Once Period
    tenant3, token3, _, h3 = register_tenant_and_key(base, "comp3b2b")
    approver3 = {"Authorization": f"Bearer {BOOTSTRAP}", "x-tenant": tenant3}
    _, second = http_req(base, "/api/merchant/commerce/eis/action-space", headers=approver3, expected=200)
    b2b_bp = {
        "modelId": "b2b-rfq-eis",
        "version": "1.0.0",
        "requiredCapabilities": ["b2b.rfq", "metering.period"],
        "pinnedPorts": {},
        "parameters": {"seatQuota": {"unit": "quantity", "required": True, "min": 1}},
        "values": {"seatQuota": 10},
        "obligations": [{"nodeKey": "deliver_batch", "debtorParty": "merchant", "creditorParty": "b2b-buyer", "typeUri": "veyndo:b2b:batch", "payload": {"tariff": {"unit": "calls", "minorPerUnit": 100}}, "state": "ready", "triggerKind": "manual"}],
        "edges": [],
        "submodels": [],
        "crossEdges": [],
        "exports": ["deliver_batch"],
    }
    http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}, {"id": second["actor"], "partyRef": "approver", "displayKind": "operator", "active": True}],
            "mandates": [
                {"id": "m-b2b", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "approvalThresholdMinor": 10000, "budgetCeilingMinor": 500000, "budgetUnit": "USD", "active": True},
                {"id": "m-approver", "principalId": second["actor"], "role": "merchant", "allowedActions": ["approve_mandate_action"], "active": True},
            ],
            "blueprints": [b2b_bp],
            "offers": [{"id": "offer-rfq", "modelLockId": "b2b-rfq-eis@1.0.0", "offerVersion": 1, "parameters": {"seatQuota": 10}, "active": True}],
        },
        headers=owner(tenant3, token3),
        expected=200,
    )
    q3 = eis_exec(h3, "request_quote", {"offerId": "offer-rfq", "offerVersion": 1, "valuationInput": {"selectionKey": "b2b-sku", "unitMinor": 25000, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000}}, "c3-q")
    qid3 = q3["result"]["quote"]["id"]
    # Above the threshold of 10000 the refusal names what another person has to approve; its holder cannot
    _, refused = http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "commit_agreement", "args": {"quoteId": qid3}}, headers={**h3, "Idempotency-Key": "c3-c-fail"}, expected=403)
    approval_digest = refused["errors"][0]["approval"]["approvalDigest"]
    approval = {"mandateId": "m-b2b", "approvalDigest": approval_digest}
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "approve_mandate_action", "args": approval}, headers={**h3, "Idempotency-Key": "c3-own"}, expected=403)
    eis_exec(approver3, "approve_mandate_action", approval, "c3-app")
    c3 = eis_exec(h3, "commit_agreement", {"quoteId": qid3, "approvalDigest": approval_digest}, "c3-c-ok")
    agr3 = c3["result"]["agreement"]["id"]
    eis_exec(h3, "record_meter_reading", {"agreementId": agr3, "periodKey": "2026-12", "meterKey": "api_calls", "quantity": 40, "unit": "calls"}, "c3-mr")
    # The agreement carries its tariff: a request that states one closes nothing.
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "close_billing_period", "args": {"agreementId": agr3, "periodKey": "2026-12", "unitMinorPerUnit": 1}}, headers={**h3, "Idempotency-Key": "c3-cl-own"}, expected=400)
    cl3 = eis_exec(h3, "close_billing_period", {"agreementId": agr3, "periodKey": "2026-12"}, "c3-cl1")
    assert cl3["result"]["bill"]["totalMinor"] == 40 * 100, cl3
    # Second close on closed period MUST fail (close-once invariant!)
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "close_billing_period", "args": {"agreementId": agr3, "periodKey": "2026-12"}}, headers={**h3, "Idempotency-Key": "c3-cl2"}, expected=409)
    led3 = eis_query(h3, "read_ledger_statement", {"agreementId": agr3})
    assert led3["result"]["conservedNetByUnit"].get("USD") == 0, led3

    # Composition 4: Holdout Marketplace Escrow + Dynamic Foreign Wasm Plugin + Outbox Reconcile
    tenant4, token4, _, h4 = register_tenant_and_key(base, "comp4hold")
    holdout_bp = {
        "modelId": "holdout-escrow-wasm",
        "version": "1.0.0",
        "requiredCapabilities": ["holdout.escrow", "holdout.wasm"],
        "pinnedPorts": {},
        "parameters": {},
        "values": {},
        "obligations": [
            {"nodeKey": "ms_design", "debtorParty": "provider", "creditorParty": "buyer", "typeUri": "veyndo:holdout:ms1", "payload": {}, "state": "ready", "triggerKind": "manual"},
            {"nodeKey": "ms_accept", "debtorParty": "buyer", "creditorParty": "provider", "typeUri": "veyndo:holdout:ms2", "payload": {}, "state": "ready", "triggerKind": "manual"},
        ],
        "edges": [{"fromNode": "ms_design", "toNode": "ms_accept"}],
        "submodels": [],
        "crossEdges": [],
        "exports": ["ms_accept"],
    }
    http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "evaluators": [{"portId": "holdout.escrow.wasm", "version": "1.0.0", "sourceWat": HOLDOUT_WASM_WAT, "unitSchema": {}}],
            "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True}],
            "mandates": [{"id": "m-op", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True}],
            "blueprints": [holdout_bp],
            "offers": [{"id": "offer-hold", "modelLockId": "holdout-escrow-wasm@1.0.0", "offerVersion": 1, "parameters": {}, "active": True}],
        },
        headers=owner(tenant4, token4),
        expected=200,
    )
    # Quote using holdout foreign Wasm: unit 3000 * qty 2 + usage 5 * 120 + 500 = 7100
    q4 = eis_exec(h4, "request_quote", {
        "offerId": "offer-hold",
        "offerVersion": 1,
        "valuationPortId": "holdout.escrow.wasm@1.0.0",
        "valuationInput": {"selectionKey": "milestone-pack", "unitMinor": 3000, "quantity": 2, "usageUnits": 5, "taxBps": 0, "currency": "USD", "timeEpochSecs": 1700000000},
    }, "c4-q")
    assert q4["result"]["quote"]["totalMinor"] == 7100, q4
    c4 = eis_exec(h4, "commit_agreement", {"quoteId": q4["result"]["quote"]["id"]}, "c4-c")
    agr4 = c4["result"]["agreement"]["id"]
    _, sp4_a = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr4}", headers=h4, expected=200)
    ob_d = next(a["defaults"]["obligationId"] for a in sp4_a["actions"] if a["obligationNodeKey"] == "ms_design")
    eis_exec(h4, "submit_attestation", {"agreementId": agr4, "obligationId": ob_d, "attestationType": "milestone_delivery", "proofDigest": hashlib.sha256(b"ms1").hexdigest()}, "c4-m1")
    _, sp4_b = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr4}", headers=h4, expected=200)
    ob_a = next(a["defaults"]["obligationId"] for a in sp4_b["actions"] if a["obligationNodeKey"] == "ms_accept")
    att_out = eis_exec(h4, "submit_attestation", {
        "agreementId": agr4,
        "obligationId": ob_a,
        "attestationType": "milestone_acceptance",
        "proofDigest": hashlib.sha256(b"ms2").hexdigest(),
        "outboxEffect": {"adapterId": "payout.escrow", "action": "release_escrow", "payload": {"amountMinor": 7100}, "dispatchOutsideTx": True},
    }, "c4-m2")
    # Nobody in this shop pays an escrow out: the effect waits, and asking for it confirms nothing.
    eff = att_out["result"]["outboxEffect"]
    assert eff["state"] == "pending" and not eff.get("externalRef"), att_out
    http_req(base, "/api/merchant/commerce/eis/execute", {"verb": "reconcile_effect", "args": {"effectId": eff["id"]}}, headers={**h4, "Idempotency-Key": "c4-rec"}, expected=400)
    led4 = eis_query(h4, "read_ledger_statement", {"agreementId": agr4})
    assert led4["result"]["conservedNetByUnit"].get("USD") == 0, led4

    return {
        "passed": True,
        "compositions": [
            {"id": "dtc-retail", "agreementId": agr1, "modelLockDigest": c1["result"]["agreement"]["modelLockDigest"], "conservedEur": 0},
            {"id": "external-equipment-fleet", "agreementId": agr2, "modelLockDigest": c2["result"]["agreement"]["modelLockDigest"], "conservedEur": 0},
            {"id": "b2b-rfq-framework", "agreementId": agr3, "modelLockDigest": c3["result"]["agreement"]["modelLockDigest"], "conservedUsd": 0, "closeOnceVerified": True},
            {"id": "holdout-escrow-wasm", "agreementId": agr4, "modelLockDigest": c4["result"]["agreement"]["modelLockDigest"], "conservedUsd": 0, "wasmTotalMinor": 7100},
        ],
        "projectLockDigest": eis_query(h1, "inspect_project_lock", {})["result"]["projectLock"]["lockDigest"],
        "modelLockDigests": [
            c1["result"]["agreement"]["modelLockDigest"],
            c2["result"]["agreement"]["modelLockDigest"],
            c3["result"]["agreement"]["modelLockDigest"],
            c4["result"]["agreement"]["modelLockDigest"],
        ],
    }


def build_agent_guide_markdown():
    return """# Veyndo Economic Instruction Set (EIS v1) Standalone Reference

You have access to a generated Veyndo SDK (`sdks/python/veyndo_sdk`) and `target.json` containing:
- `baseUrl`: Live HTTP server URL
- `tenant`: Merchant tenant ID
- `apiKey`: Authorized integration API key
- `principalId`: Kernel principal ID
- `agreementHint` (optional) or initial state provisioned on the server

## Using the Python SDK (`veyndo_sdk`)
```python
from veyndo_sdk import Auth, VeyndoClient
client = VeyndoClient(base_url, tenant=tenant, auth=Auth.integration_key(api_key))
```

## Core EIS Workflow (No domain-specific endpoints needed)
1. Call `space = client.eis.inspect_action_space(principal_id=principal_id)` to see currently permitted actions, `evaluators` (including dynamic Wasm ports `eis.port.*`), published offers, and `mcpTools`.
2. Call `client.eis.discover_offers()` or `client.eis.inspect_project_lock()` to inspect published OfferVersions, parameters, and active ports.
3. Reserve scarce resources if pools exist via `client.eis.reserve_allocation({"poolId": ..., "quantity": 1, "ttlSeconds": 300}, idempotency_key=..., principal_id=principal_id)`.
4. Request a server-computed quote via a discovered Wasm or native ValuationPort:
   `client.eis.request_quote({"offerId": ..., "offerVersion": ..., "valuationPortId": ..., "valuationInput": {"selectionKey": ..., "unitMinor": ..., "quantity": ..., "usageUnits": ..., "taxBps": ..., "currency": "USD", "timeEpochSecs": ...}}, idempotency_key=..., principal_id=principal_id)`
   (or call `client.eis.discover_and_execute(action_selector, args, ...)`).
5. Commit the quote into an immutable Agreement & Obligation DAG:
   `client.eis.commit_agreement({"quoteId": quote_id, "allocationIds": [...]}, idempotency_key=..., principal_id=principal_id)`
6. Repeatedly inspect `client.eis.inspect_action_space(agreement_id=agreement_id, principal_id=principal_id)`!
   Look at `actions` (where `permitted == True` and `executable == True` and preconditions are met) vs `blockedActions`.
   - Execute `submit_attestation` obligations in DAG dependency order using the suggested `defaults` plus any required `proofDigest` (64-char sha256 hex).
   - If meter recording / period billing is open, run `record_meter_reading` and `close_billing_period`.
7. Verify final ledger conservation via `client.eis.read_ledger_statement({"agreementId": agreement_id}, principal_id=principal_id)` (`conservedNetByUnit` values MUST equal `0`) and confirm `submit_attestation` items are all resolved.
"""


def run_external_agent_session(scratch_url, session_dir: Path, pg_version: str):
    session_dir.mkdir(parents=True, exist_ok=True)
    ws_dir = session_dir / "agent_sandbox"
    ws_dir.mkdir(parents=True, exist_ok=True)
    ready_file = session_dir / "ready.json"
    done_file = session_dir / "agent_done.json"

    proc, base, log_path, log_handle = start_veyndo(scratch_url)
    try:
        tenant, token, api_key, hdrs = register_tenant_and_key(base, "extagent")
        # Brand-new unseen foreign business model: Acoustic Calibration Lab + Wasm Pricing + Metered Period
        cal_wat = make_wit_component_wat(
            "(i64.add (i64.mul (local.get $unit_minor) (local.get $qty)) (i64.const 880))"
        )
        foreign_bp = {
            "modelId": "acoustic-calibration-service",
            "version": "1.0.0",
            "requiredCapabilities": ["lab.calibrate", "metering.decibels"],
            "pinnedPorts": {},
            "parameters": {"calibrationFeeMinor": {"unit": "money", "required": True, "min": 0, "currency": "USD"}},
            "values": {"calibrationFeeMinor": {"amountMinor": 4500, "currency": "USD"}},
            "obligations": [
                {"nodeKey": "intake_rig", "debtorParty": "merchant", "creditorParty": "ext-client", "typeUri": "veyndo:lab:intake", "payload": {}, "state": "ready", "triggerKind": "manual"},
                {"nodeKey": "certify_report", "debtorParty": "merchant", "creditorParty": "ext-client", "typeUri": "veyndo:lab:certify", "payload": {}, "state": "ready", "triggerKind": "manual"},
            ],
            "edges": [{"fromNode": "intake_rig", "toNode": "certify_report"}],
            "submodels": [],
            "crossEdges": [],
            "exports": ["certify_report"],
        }
        _, ext_setup = http_req(
            base,
            "/api/merchant/commerce/eis/setup",
            {
                "evaluators": [{"portId": "acoustic.lab.wasm", "version": "1.0.0", "sourceWat": cal_wat, "unitSchema": {"formula": "unit * qty + 880"}}],
                "principals": [{"id": "@self", "partyRef": "@self", "displayKind": "agent", "active": True}],
                "mandates": [{"id": "m-agent", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "budgetCeilingMinor": 500000, "budgetUnit": "USD", "active": True}],
                "pools": [{"id": "chamber-bay-a", "owner": "acoustic-lab", "kind": "bay", "resourceId": "bay-a", "rev": 1, "capacity": 2, "unit": "slot"}],
                "blueprints": [foreign_bp],
                "offers": [{"id": "offer-acoustic-lab", "modelLockId": "acoustic-calibration-service@1.0.0", "offerVersion": 1, "parameters": {"calibrationFeeMinor": 4500}, "active": True}],
            },
            headers=owner(tenant, token),
            expected=200,
        )
        ext_pid = ext_setup["callerPrincipalId"]

        # Copy ONLY generated SDK + generated EIS manual + target.json into isolated agent sandbox
        shutil.copytree(ROOT / "sdks/python/veyndo_sdk", ws_dir / "veyndo_sdk", dirs_exist_ok=True)
        shutil.copytree(ROOT / "sdks/typescript/src", ws_dir / "ts_sdk", dirs_exist_ok=True)
        (ws_dir / "EIS_REFERENCE.md").write_text(build_agent_guide_markdown(), encoding="utf-8")
        target = {
            "baseUrl": base,
            "tenant": tenant,
            "apiKey": api_key,
            "principalId": ext_pid,
            "goal": "Discover and complete the unknown foreign business model provisioned on this tenant from start to finish (allocate bay, quote using discovered Wasm evaluator with unitMinor=4500 qty=1, commit agreement, satisfy every obligation in DAG order, record 10 meter units on period 2026-12 and close the billing period at 50 minor/unit, verify conserved ledger net == 0) using ONLY veyndo_sdk + EIS_REFERENCE.md. Write final solution_report.json into the sandbox directory.",
        }
        (ws_dir / "target.json").write_text(json.dumps(target, indent=2), encoding="utf-8")
        ready_file.write_text(json.dumps({"status": "ready", "sandboxDir": str(ws_dir), "baseUrl": base, "tenant": tenant, "pgVersion": pg_version}), encoding="utf-8")

        deadline = time.monotonic() + 240
        while not done_file.exists():
            if time.monotonic() > deadline:
                raise TimeoutError(f"External agent session timed out waiting for {done_file}")
            time.sleep(0.5)

        solution = json.loads((ws_dir / "solution_report.json").read_text(encoding="utf-8"))
        agr_id = solution["agreementId"]
        # Independently verify in PostgreSQL via direct HTTP/EIS query + psql!
        _, led = http_req(base, "/api/merchant/commerce/eis/query", {"verb": "read_ledger_statement", "principalId": ext_pid, "args": {"agreementId": agr_id}}, headers=hdrs, expected=200)
        assert led["result"]["conservedNetByUnit"].get("USD") == 0, led
        _, space_after = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr_id}&principalId={ext_pid}", headers=hdrs, expected=200)
        open_attestations = [a for a in space_after["actions"] + space_after["blockedActions"] if a["verb"] == "submit_attestation"]
        assert not open_attestations, f"Unresolved obligations remain after external agent run: {open_attestations}"
        # Verify Wasm quote math: 4500 * 1 + 880 = 5380; plus metered close 10 * 50 = 500
        q_total = run_cmd([*client(scratch_url), "-X", "-qAt", "-c", f"SELECT total_minor FROM public.kernel_quotes WHERE tenant = '{tenant}' LIMIT 1;"]).stdout.strip()
        assert int(q_total) == 5380, q_total
        obs_states = run_cmd([*client(scratch_url), "-X", "-qAt", "-c", f"SELECT string_agg(state, ',' ORDER BY node_key) FROM public.kernel_obligations WHERE tenant = '{tenant}' AND agreement_id = '{agr_id}';"]).stdout.strip()
        assert obs_states == "satisfied,satisfied", obs_states
        period_cnt = run_cmd([*client(scratch_url), "-X", "-qAt", "-c", f"SELECT count(*) FROM public.kernel_meter_readings WHERE tenant = '{tenant}' AND agreement_id = '{agr_id}' AND period_closed = true;"]).stdout.strip()
        assert int(period_cnt) == 1, period_cnt
        print(json.dumps({"passed": True, "agreementId": agr_id, "quoteTotalMinor": int(q_total), "obligations": obs_states, "closedPeriods": int(period_cnt), "conservedUsd": 0}, indent=2))
    finally:
        stop(proc)
        log_handle.close()
        log_path.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description="Gate G3 EIS & ActionSpace contract test suite")
    parser.add_argument("--json-out", default=artifact_path("eis-contract.json"), help="File for the structured G3 report")
    parser.add_argument("--external-agent-session", help="Start isolated server and wait for external agent completion inside session directory")
    args = parser.parse_args()

    require_fresh_binary()
    db_url = os.environ.get("DATABASE_URL")
    assert db_url, "DATABASE_URL required"
    db_name, scratch_url, pg_version, admin_url, psql_bin = create_temp_db(db_url, "veyndo_g3")
    k_db_name, scratch_k_url, _, _, _ = create_temp_db(db_url, "veyndo_g3k")
    try:
        if args.external_agent_session:
            run_external_agent_session(scratch_url, Path(args.external_agent_session), pg_version)
            return

        proc, base, log_path, log_handle = start_veyndo(scratch_url)
        k_proc, kernel_base, k_log_path, k_log_handle = start_kernel_binary(scratch_k_url)
        try:
            c1 = check_zero_catchall_and_100pct_resolution(base, kernel_base)
            c2 = check_cross_channel_receipt_equivalence(base)
            c3 = check_unknown_wasm_auto_discoverable(base, kernel_base)
            c4 = check_four_orthogonal_compositions_via_eis(base)
            c5 = check_versioned_composition(base)
            c6 = check_composed_checkout(base)
            c7 = eis_access_checks.check(
                base,
                lambda query: run_cmd([*client(scratch_url), "-X", "-qAt", "-v", "ON_ERROR_STOP=1", "-c", query]).stdout.strip(),
                http_req,
                register_tenant_and_key,
                FLAT_FEE_WAT,
            )
        finally:
            stop(k_proc)
            stop(proc)
            k_log_handle.close()
            log_handle.close()
            k_log_path.unlink(missing_ok=True)
            log_path.unlink(missing_ok=True)

        summary = {
            "gate": "G3",
            "status": "PASS",
            "postgresqlVersion": pg_version,
            "checks": {
                "zero_catchall_and_100pct_resolution": c1,
                "cross_channel_receipt_equivalence": c2,
                "unknown_wasm_module_auto_discoverable": c3,
                "four_orthogonal_compositions_via_eis": c4,
                "versioned_composition": c5,
                "composed_storefront_checkout": c6,
                "principal_and_agreement_access": c7,
            },
        }
        out_path = Path(args.json_out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(summary, indent=2))
    finally:
        drop_temp_db(psql_bin, admin_url, k_db_name)
        drop_temp_db(psql_bin, admin_url, db_name)


if __name__ == "__main__":
    main()
