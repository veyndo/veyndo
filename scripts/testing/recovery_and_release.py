#!/usr/bin/env python3
"""
Phase 4 Production Hardening, Adversarial (A5), Portable Handover & Recovery Verification Suite:
- (A5) Manual @veyndo:locked edit preservation across @veyndo/headless SDK upgrade + CAS promote conflict + UI-only rollback preserving Agreement/Ledger/Receipts
- Crash-resumable Glass build run via PostgreSQL lease + builder/operator role separation
- Portable secret/PII-free handover archive (export & import via `veyndo` CLI + SDK + HTTP) running 100% LLM-free on a 2nd independent PG instance
- Real PSP Sandbox HTTP certification (`effect.psp`): authorize/capture, uncertain 503 -> Unknown -> reconcile_effect -> Confirmed (single effect), forged webhook 401 rejection, duplicate idempotent webhook, payment.refunded + charge.dispute.created conserved ledger reversals
- PII-free OpenTelemetry span correlation (`x-trace-id` -> 5 spans across API -> Kernel TX -> Outbox -> Adapter -> Receipt)
- Cold `pg_dump` -> `pg_restore` -> replay active IdempotencyKeys (0 double bookings)
- Read-replica lag routing (`x-veyndo-routed: replica` vs `primary`) & graceful SIGINT node drain
- Real `veyndo-load` benchmark compared against Phase 0 baseline (`g0-baseline.json`)
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import hmac
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))

from eis_contract_suite import (  # noqa: E402
    CLI_BIN,
    DTC_BLUEPRINT,
    UNSEEN_G3_WAT,
    create_temp_db,
    drop_temp_db,
    free_port,
    http_req,
    register_tenant_and_key,
    run_cmd,
    start_veyndo,
)
from testing.runtime import require_fresh_binary, serve, stop  # noqa: E402

PSP_WEBHOOK_SECRET = "psp-sandbox-secret"


def pg_tool(psql_bin: str, tool_name: str) -> str:
    candidate = Path(psql_bin).parent / tool_name
    if candidate.exists():
        return str(candidate)
    resolved = shutil.which(tool_name)
    if resolved:
        return resolved
    raise RuntimeError(f"Missing PostgreSQL binary {tool_name} next to {psql_bin}")


def sign_psp_webhook(body_bytes: bytes, secret: str = PSP_WEBHOOK_SECRET, ts: int = 1_700_000_000) -> str:
    msg = f"{ts}.".encode("utf-8") + body_bytes
    sig = hmac.new(secret.encode("utf-8"), msg, hashlib.sha256).hexdigest()
    return f"t={ts},v1={sig}"


def http_raw_headers(base: str, path: str, body=None, headers=None, method=None, timeout=30):
    data = None if body is None else (body if isinstance(body, (bytes, bytearray)) else json.dumps(body).encode("utf-8"))
    hdrs = {"Content-Type": "application/json", **(headers or {})}
    req = urllib.request.Request(base + path, data=data, headers=hdrs, method=method or ("POST" if body is not None else "GET"))
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode("utf-8")
            return resp.status, {k.lower(): v for k, v in resp.headers.items()}, json.loads(raw)
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace")
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            payload = {"raw": raw}
        return err.code, {k.lower(): v for k, v in err.headers.items()}, payload


class PspSandboxServer:
    """Real loopback PSP HTTP Sandbox supporting dispatch, 503 Unknown injection, reconcile, and signed webhooks."""

    def __init__(self):
        self.mode = "confirm"  # "confirm" | "unknown"
        self.dispatches = []
        self.reconciles = []
        self.effects_status = {}
        parent = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                if self.path != "/v1/psp/dispatch":
                    self.send_response(404)
                    self.end_headers()
                    return
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length)
                sig_hdr = self.headers.get("X-Psp-Signature", "")
                ts_val = None
                v1_val = None
                for part in sig_hdr.split(","):
                    if "=" in part:
                        k, v = part.strip().split("=", 1)
                        if k == "t":
                            ts_val = int(v)
                        elif k == "v1":
                            v1_val = v
                expected_v1 = hmac.new(
                    PSP_WEBHOOK_SECRET.encode("utf-8"),
                    f"{ts_val}.".encode("utf-8") + raw,
                    hashlib.sha256,
                ).hexdigest()
                assert ts_val is not None and hmac.compare_digest(v1_val or "", expected_v1), "Invalid PSP outbound signature"

                req_json = json.loads(raw.decode("utf-8"))
                idem = req_json["idempotencyKey"]
                parent.dispatches.append(req_json)
                if parent.mode == "unknown":
                    parent.effects_status[idem] = {"status": "unknown", "externalRef": None}
                    self.send_response(503)
                    self.send_header("Content-Type", "application/json")
                    self.end_headers()
                    self.wfile.write(json.dumps({"status": "unknown", "reason": "simulated_timeout"}).encode("utf-8"))
                    return

                ext_ref = f"psp_ch_{hashlib.sha256(idem.encode()).hexdigest()[:12]}"
                parent.effects_status[idem] = {"status": "confirmed", "externalRef": ext_ref}
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(json.dumps({"status": "confirmed", "externalRef": ext_ref}).encode("utf-8"))

            def do_GET(self):
                if not self.path.startswith("/v1/psp/effects/"):
                    self.send_response(404)
                    self.end_headers()
                    return
                idem = urllib.parse.unquote(self.path.split("/v1/psp/effects/", 1)[1])
                parent.reconciles.append(idem)
                record = parent.effects_status.get(idem, {"status": "unknown"})
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(json.dumps(record).encode("utf-8"))

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.port = self.httpd.server_address[1]
        self.base_url = f"http://127.0.0.1:{self.port}"
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)
        self.thread.start()

    def close(self):
        self.httpd.shutdown()
        self.httpd.server_close()


def start_veyndo_with_env(scratch_url: str, extra_env: dict[str, str]):
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    env = {
        **os.environ,
        "DATABASE_URL": scratch_url,
        "BASE_URL": base,
        "BIND_ADDR": f"127.0.0.1:{port}",
        "MERCHANT_TOKEN": "quality-only-synthetic-bootstrap-credential",
        "APP_SERVICES": "{}",
        "SEED_DEMO": extra_env.get("SEED_DEMO", "false"),
        "PROCESS_ROLE": "all",
        "TENANT_CONCURRENCY": "32",
        "RATE_LIMITS": "observe",
        "DB_POOL_MAX": "8",
        "DB_POOL_MIN": "0",
        "PLATFORM_SECRET_KEY": "07" * 32,
        "SHOP_DOMAIN_SUFFIX": "veyndo.ai",
        "CANONICAL_DOMAIN": "veyndo.ai",
        "PSP_WEBHOOK_SECRET": PSP_WEBHOOK_SECRET,
        **extra_env,
    }
    for k in ("OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OPENAI_BASE_URL", "ANTHROPIC_BASE_URL"):
        env.pop(k, None)
    tf = tempfile.NamedTemporaryFile("w", suffix=".log", delete=False)
    log_path = Path(tf.name)
    proc = serve(env, base, tf)
    return proc, base, log_path, tf


def seed_fleet_and_dtc(base: str, prefix="g4ops"):
    tenant, token, api_key, hdrs = register_tenant_and_key(
        base,
        prefix,
        permissions=[
            "settings.read",
            "settings.write",
            "orders.read",
            "orders.write",
            "payments.manage",
            "channels.read",
            "channels.manage",
        ],
    )
    bp = {
        **DTC_BLUEPRINT,
        "modelId": f"model-{prefix}",
        "version": "1.0.0",
    }
    _, setup = http_req(
        base,
        "/api/merchant/commerce/eis/setup",
        {
            "principals": [
                {"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True},
                {"id": "merchant", "partyRef": "party:merchant", "displayKind": "operator", "active": True},
                {"id": "buyer", "partyRef": "party:buyer", "displayKind": "customer", "active": True},
            ],
            "mandates": [
                {"id": "mandate-self", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True},
                {"id": "mandate-merchant", "principalId": "merchant", "role": "merchant", "allowedActions": ["*"], "active": True},
                {"id": "mandate-buyer", "principalId": "buyer", "role": "buyer", "allowedActions": ["*"], "active": True},
            ],
            "pools": [
                {"id": "pool-main", "owner": "merchant", "kind": "stock", "resourceId": "sku-ops-1", "rev": 1, "capacity": 25, "unit": "unit"},
            ],
            "blueprints": [bp],
            "offers": [{"id": "offer-main", "modelLockId": f"{bp['modelId']}@1.0.0", "offerVersion": 1, "parameters": {"unitMinor": 2500, "currency": "EUR"}, "active": True}],
        },
        headers=hdrs,
        expected=200,
    )
    http_req(
        base,
        "/api/merchant/commerce/eis/evaluators",
        {
            "portId": "val.handover_wasm",
            "version": "1.0.0",
            "sourceWat": UNSEEN_G3_WAT,
            "unitSchema": {"inputUnit": "kWh", "outputUnit": "EUR"},
        },
        headers=hdrs,
        expected=200,
    )
    return {
        "tenant": tenant,
        "token": token,
        "api_key": api_key,
        "hdrs": {"Authorization": f"Bearer {token}", "x-tenant": tenant},
        "key_hdrs": hdrs,
        "model_lock_id": setup["modelLocks"][0]["id"],
        "offer_id": "offer-main",
    }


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


def run_a5_and_crash_resume(base: str, ctx: dict):
    hdrs = ctx["hdrs"]
    locked_marker = '<div className="custom-banner">LockedBrandHero-V99</div>'

    # 1. Crash-resumable PG lease build run
    _, crash_run = http_req(
        base,
        "/api/merchant/commerce/glass/runs",
        {
            "role": "builder",
            "modelLockId": ctx["model_lock_id"],
            "brandName": "RecoveryCo",
            "directionId": "editorial",
            "surface": "storefront",
            "sandboxDriver": "firecracker-portable",
            "lockedOverrides": {"src/App.tsx::brandHero": locked_marker},
            "simulateCrashBeforeComplete": True,
        },
        headers=hdrs,
        expected=200,
    )
    assert crash_run["resumable"] is True and crash_run["artifact"] is None
    assert crash_run["run"]["state"] == "running" and crash_run["run"]["stepCursor"] == "sandbox_prepared"
    run_id = crash_run["run"]["id"]

    _, resumed = http_req(
        base,
        f"/api/merchant/commerce/glass/runs/{run_id}/resume",
        {
            "leaseOwner": "recovery-worker-2",
            "brandName": "RecoveryCo",
            "lockedOverrides": {"src/App.tsx::brandHero": locked_marker},
        },
        headers=hdrs,
        expected=200,
    )
    assert resumed["run"]["state"] == "verified"
    v1_digest = resumed["artifact"]["digest"]
    assert locked_marker in resumed["artifact"]["sourceFiles"]["src/App.tsx"]
    locked_sha_before = resumed["artifact"]["lockedRegions"]["src/App.tsx::brandHero"]["sha256"]

    # Promote v1
    _, prom1 = http_req(
        base,
        "/api/merchant/commerce/glass/promote",
        {"role": "operator", "surface": "storefront", "expectedActiveDigest": None, "candidateDigest": v1_digest},
        headers=hdrs,
        expected=200,
    )
    assert prom1["deployment"]["activeDigest"] == v1_digest

    # 2. SDK Upgrade preserving locked region verbatim!
    _, upgraded_res = http_req(
        base,
        f"/api/merchant/commerce/glass/artifacts/{v1_digest}/upgrade-sdk",
        {"newSdkVersion": "1.2.0"},
        headers=hdrs,
        expected=200,
    )
    v2_art = upgraded_res["artifact"]
    v2_digest = v2_art["digest"]
    assert v2_art["sdkVersion"] == "1.2.0"
    assert locked_marker in v2_art["sourceFiles"]["src/App.tsx"]
    assert v2_art["lockedRegions"]["src/App.tsx::brandHero"]["sha256"] == locked_sha_before

    # Second candidate v3 so we can race two CAS promotes expecting expectedActiveDigest=v1_digest!
    _, v3_res = http_req(
        base,
        "/api/merchant/commerce/glass/runs",
        {
            "role": "builder",
            "modelLockId": ctx["model_lock_id"],
            "brandName": "RecoveryCo",
            "directionId": "utilitarian",
            "surface": "storefront",
        },
        headers=hdrs,
        expected=200,
    )
    v3_digest = v3_res["artifact"]["digest"]

    def promote_candidate(cand):
        return http_req(
            base,
            "/api/merchant/commerce/glass/promote",
            {"role": "operator", "surface": "storefront", "expectedActiveDigest": v1_digest, "candidateDigest": cand},
            headers=hdrs,
        )

    with ThreadPoolExecutor(max_workers=2) as pool:
        f1 = pool.submit(promote_candidate, v2_digest)
        f2 = pool.submit(promote_candidate, v3_digest)
        r1, r2 = f1.result(), f2.result()
    statuses = sorted([r1[0], r2[0]])
    assert statuses == [200, 409], f"Expected one 200 and one 409 CAS conflict, got {statuses}: {r1}, {r2}"
    promoted_after_race = r1[1]["deployment"]["activeDigest"] if r1[0] == 200 else r2[1]["deployment"]["activeDigest"]

    # 3. Execute real EIS Quote + Commit Agreement + Reserve Allocation BEFORE rollback!
    res_idem = "a5-alloc-1"
    quote_idem = "a5-quote-1"
    commit_idem = "a5-commit-1"
    _, alloc_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "reserve_allocation", "idempotencyKey": res_idem, "args": {"poolId": "pool-main", "quantity": 1, "ttlSeconds": 600}},
        headers=hdrs,
        expected=200,
    )
    alloc_id = alloc_rec["result"]["allocation"]["id"]
    _, quote_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "request_quote",
            "idempotencyKey": quote_idem,
            "args": {
                "offerId": ctx["offer_id"],
                "offerVersion": 1,
                "valuationPortId": "val.handover_wasm@1.0.0",
                "valuationInput": {"selectionKey": "recovery-sku", "unitMinor": 2500, "quantity": 2, "usageUnits": 10, "taxBps": 1900, "currency": "EUR"},
            },
        },
        headers=hdrs,
        expected=200,
    )
    quote_id = quote_rec["result"]["quote"]["id"]
    _, commit_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "commit_agreement",
            "idempotencyKey": commit_idem,
            "principalId": "buyer",
            "args": {"quoteId": quote_id, "allocationIds": [alloc_id]},
        },
        headers=hdrs,
        expected=200,
    )
    agr_id = commit_rec["result"]["agreement"]["id"]

    # 4. Roll back UI deployment -> verify UI rolled back to v1 while Agreement/Ledger untouched!
    _, rb_res = http_req(
        base,
        "/api/merchant/commerce/glass/rollback",
        {"role": "operator", "surface": "storefront"},
        headers=hdrs,
        expected=200,
    )
    assert rb_res["deployment"]["activeDigest"] == v1_digest, (promoted_after_race, rb_res)
    assert rb_res["economicCommitmentsUntouched"] is True

    _, ledger_check = http_req(
        base,
        "/api/merchant/commerce/eis/query",
        {"verb": "read_ledger_statement", "args": {"agreementId": agr_id}},
        headers=hdrs,
        expected=200,
    )
    assert ledger_check["result"]["conservedNetByUnit"]["EUR"] == 0

    return {
        "crashedRunId": run_id,
        "resumedState": resumed["run"]["state"],
        "v1Digest": v1_digest,
        "v2UpgradedDigest": v2_digest,
        "lockedRegionSha256Preserved": locked_sha_before,
        "casRaceStatuses": statuses,
        "rollbackRestoredDigest": v1_digest,
        "agreementIdIntactAfterRollback": agr_id,
        "quoteId": quote_id,
        "allocationId": alloc_id,
        "idempotencyKeys": {"reserve": res_idem, "quote": quote_idem, "commit": commit_idem},
    }


def run_psp_and_otel_checks(base: str, ctx: dict, psp: PspSandboxServer):
    hdrs = ctx["hdrs"]

    # Create fresh Agreement for PSP Sandbox effects + OTel trace correlation
    _, q_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "request_quote",
            "idempotencyKey": "psp-quote-1",
            "args": {
                "offerId": ctx["offer_id"],
                "offerVersion": 1,
                "valuationInput": {"selectionKey": "psp-sku", "unitMinor": 2500, "quantity": 1, "usageUnits": 0, "taxBps": 0, "currency": "EUR"},
            },
        },
        headers=hdrs,
        expected=200,
    )
    q_id = q_rec["result"]["quote"]["id"]
    _, c_rec = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "commit_agreement", "idempotencyKey": "psp-commit-1", "principalId": "buyer", "args": {"quoteId": q_id}},
        headers=hdrs,
        expected=200,
    )
    agr_id = c_rec["result"]["agreement"]["id"]

    # Look up obligations via ActionSpace
    _, space = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr_id}", headers=hdrs, expected=200)
    ready_obs = [a for a in space["actions"] if a["verb"] == "submit_attestation"]
    assert len(ready_obs) >= 1
    first_ob = ready_obs[0]["defaults"]["obligationId"]

    # 1. Confirm dispatch via real PSP Sandbox HTTP server + OTel trace verification with PII probe
    psp.mode = "confirm"
    trace_id = f"trace-g4-{uuid.uuid4().hex[:10]}"
    _, att_confirm = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "submit_attestation",
            "idempotencyKey": "psp-att-confirm",
            "args": {
                "agreementId": agr_id,
                "obligationId": first_ob,
                "attestationType": ready_obs[0]["defaults"]["attestationType"],
                "proofDigest": hashlib.sha256(b"psp-confirm").hexdigest(),
                "evidence": {"email": "secret.customer@example.test", "phone": "+4915123456789"},
                "outboxEffect": {
                    "adapterId": "effect.psp",
                    "action": "authorize_capture",
                    "payload": {"amountMinor": 2500, "currency": "EUR"},
                    "dispatchOutsideTx": True,
                },
            },
        },
        headers={**hdrs, "x-trace-id": trace_id},
        expected=200,
    )
    assert att_confirm["externalStatus"] == "confirmed", att_confirm
    assert len(psp.dispatches) >= 1

    # Query OTel trace buffer -> verify 5 spans & zero PII leakage!
    _, trace_res = http_req(base, f"/api/merchant/commerce/ops/traces/{trace_id}", headers=hdrs, expected=200)
    assert trace_res["piiRedacted"] is True
    assert trace_res["spanCount"] == 5, trace_res
    trace_blob = json.dumps(trace_res)
    assert "secret.customer@example.test" not in trace_blob
    assert "+4915123456789" not in trace_blob

    # 2. Uncertain 503 dispatch -> Unknown -> reconcile_effect -> Confirmed!
    _, space2 = http_req(base, f"/api/merchant/commerce/eis/action-space?agreementId={agr_id}", headers=hdrs, expected=200)
    next_obs = [a for a in space2["actions"] if a["verb"] == "submit_attestation"]
    assert len(next_obs) >= 1, space2
    second_ob = next_obs[0]["defaults"]["obligationId"]

    psp.mode = "unknown"
    dispatches_before = len(psp.dispatches)
    _, att_unk = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "submit_attestation",
            "idempotencyKey": "psp-att-unknown",
            "args": {
                "agreementId": agr_id,
                "obligationId": second_ob,
                "attestationType": next_obs[0]["defaults"]["attestationType"],
                "proofDigest": hashlib.sha256(b"psp-unk").hexdigest(),
                "outboxEffect": {
                    "adapterId": "effect.psp",
                    "action": "capture",
                    "payload": {"amountMinor": 2500, "currency": "EUR"},
                    "dispatchOutsideTx": True,
                },
            },
        },
        headers=hdrs,
        expected=200,
    )
    assert att_unk["externalStatus"] == "unknown", att_unk
    eff_unk = att_unk["result"]["outboxEffect"]
    eff_id = eff_unk["id"]
    eff_idem = eff_unk["idempotencyKey"]

    # PSP settles upstream -> kernel reconciles via GET /v1/psp/effects/{idem} (no second dispatch!)
    psp.effects_status[eff_idem] = {"status": "confirmed", "externalRef": f"psp_rec_{eff_id}"}
    _, rec_res = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "reconcile_effect", "idempotencyKey": "psp-reconcile-1", "args": {"effectId": eff_id}},
        headers=hdrs,
        expected=200,
    )
    assert rec_res["externalStatus"] == "confirmed", rec_res
    assert len(psp.dispatches) == dispatches_before + 1, "Reconcile must not re-dispatch!"

    # 3. Webhook Spoof rejection (401), Refund webhook + Duplicate webhook + Dispute webhook!
    spoof_body = json.dumps({"eventId": "evt-spoof-1", "eventType": "payment.refunded", "agreementId": agr_id, "amountMinor": 1000, "unit": "EUR"}).encode()
    st_spoof, _, _ = http_raw_headers(base, "/api/merchant/commerce/ops/psp/webhook", spoof_body, headers={**hdrs, "X-Psp-Signature": "t=1700000000,v1=0000dead"})
    assert st_spoof == 401, f"Spoofed webhook must return 401, got {st_spoof}"

    refund_body = json.dumps({"eventId": "evt-refund-1", "eventType": "payment.refunded", "effectId": eff_id, "agreementId": agr_id, "amountMinor": 1000, "unit": "EUR"}).encode()
    sig_refund = sign_psp_webhook(refund_body)
    st_ref1, _, ref1_json = http_raw_headers(base, "/api/merchant/commerce/ops/psp/webhook", refund_body, headers={**hdrs, "X-Psp-Signature": sig_refund})
    assert st_ref1 == 200 and ref1_json["applied"] is True and ref1_json["duplicate"] is False, ref1_json

    st_ref2, _, ref2_json = http_raw_headers(base, "/api/merchant/commerce/ops/psp/webhook", refund_body, headers={**hdrs, "X-Psp-Signature": sig_refund})
    assert st_ref2 == 200 and ref2_json["duplicate"] is True and ref2_json["applied"] is False, ref2_json

    dispute_body = json.dumps({"eventId": "evt-dispute-1", "eventType": "charge.dispute.created", "agreementId": agr_id, "amountMinor": 500, "unit": "EUR"}).encode()
    sig_disp = sign_psp_webhook(dispute_body)
    st_disp, _, disp_json = http_raw_headers(base, "/api/merchant/commerce/ops/psp/webhook", dispute_body, headers={**hdrs, "X-Psp-Signature": sig_disp})
    assert st_disp == 200 and disp_json["applied"] is True, disp_json

    _, final_led = http_req(
        base,
        "/api/merchant/commerce/eis/query",
        {"verb": "read_ledger_statement", "args": {"agreementId": agr_id}},
        headers=hdrs,
        expected=200,
    )
    assert final_led["result"]["conservedNetByUnit"]["EUR"] == 0

    return {
        "agreementId": agr_id,
        "pspDispatches": len(psp.dispatches),
        "pspReconciles": len(psp.reconciles),
        "spoofWebhookStatus": st_spoof,
        "duplicateWebhookIgnored": ref2_json["duplicate"],
        "conservedEurAfterRefundDispute": final_led["result"]["conservedNetByUnit"]["EUR"],
        "otelSpanCount": trace_res["spanCount"],
        "otelPiiRedacted": trace_res["piiRedacted"],
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write-evidence", action="store_true")
    args = ap.parse_args()

    require_fresh_binary()
    assert CLI_BIN.exists(), f"Missing CLI binary at {CLI_BIN}"
    run_cmd(["cargo", "build", "--offline", "-p", "veyndo-load"], capture=False)
    load_bin = ROOT / "target/debug/veyndo-load"
    assert load_bin.exists()

    base_url = os.environ.get("DATABASE_URL")
    assert base_url, "DATABASE_URL env var required"

    psp = PspSandboxServer()
    db1, url1, pg_version, admin_url, psql_bin = create_temp_db(base_url, prefix="veyndo_g4_ops1")
    db2, url2, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_ops2")
    db_restore, url_restore, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_rest")
    db_load, url_load, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_load")

    pg_dump_bin = pg_tool(psql_bin, "pg_dump")
    pg_restore_bin = pg_tool(psql_bin, "pg_restore")

    p1 = p2 = p_rest = p_load = None
    l1 = l2 = l_rest = l_load = None

    try:
        # Boot Instance 1 with real PSP Sandbox
        p1, base1, _, l1 = start_veyndo_with_env(url1, {"PSP_SANDBOX_URL": psp.base_url})
        ctx1 = seed_fleet_and_dtc(base1, prefix="g4ops1")

        # 1. A5 + PG lease resume
        a5_info = run_a5_and_crash_resume(base1, ctx1)

        # 2. PSP Sandbox + OTel PII-free traces
        psp_info = run_psp_and_otel_checks(base1, ctx1, psp)

        # 3. Read-replica lag routing check on Instance 1
        st_rep, hdr_rep, j_rep = http_raw_headers(base1, "/api/merchant/commerce/ops/replica-read?lagMs=15", headers=ctx1["hdrs"])
        assert st_rep == 200 and hdr_rep["x-veyndo-routed"] == "replica" and j_rep["routedTarget"] == "replica"
        st_pri, hdr_pri, j_pri = http_raw_headers(base1, "/api/merchant/commerce/ops/replica-read?lagMs=500", headers=ctx1["hdrs"])
        assert st_pri == 200 and hdr_pri["x-veyndo-routed"] == "primary" and j_pri["routedTarget"] == "primary"

        # 4. Portable CLI Handover Export -> 2nd Independent Instance (NO LLM) -> CLI Import + E2E EIS flow
        with tempfile.TemporaryDirectory(prefix="veyndo_handover_") as td:
            td_path = Path(td)
            bundle_path = td_path / "handover-bundle.json"
            cli_env1 = {**os.environ, "VEYNDO_API_KEY": ctx1["api_key"], "VEYNDO_CONFIG_DIR": str(td_path / "cfg1")}
            run_cmd(
                [str(CLI_BIN), "--server", base1, "--shop", ctx1["tenant"], "--json", "handover", "export", "--out", str(bundle_path)],
                env=cli_env1,
            )
            bundle_text = bundle_path.read_text(encoding="utf-8")
            bundle_obj = json.loads(bundle_text)
            assert bundle_obj["format"] == "veyndo-handover/v1"
            assert bundle_obj["secretsStripped"] is True and bundle_obj["piiStripped"] is True
            for forbidden in ("quality-only-synthetic-bootstrap-credential", "psp-sandbox-secret", "Bearer"):
                assert forbidden not in bundle_text, f"Handover leaked sensitive marker: {forbidden}"

            # Boot Instance 2 on completely separate DB2 with dead LLM URL (LLM-free runtime proof!)
            p2, base2, _, l2 = start_veyndo_with_env(url2, {"OLLAMA_URL": "http://127.0.0.1:1"})
            t2, tok2, key2, hdrs2 = register_tenant_and_key(
                base2,
                "g4ops2",
                permissions=[
                    "settings.read", "settings.write", "orders.read", "orders.write",
                    "payments.manage", "channels.read", "channels.manage",
                ],
            )
            http_req(
                base2,
                "/api/merchant/commerce/eis/setup",
                {
                    "principals": [
                        {"id": "@self", "partyRef": "@self", "displayKind": "operator", "active": True},
                        {"id": "merchant", "partyRef": "party:m2", "displayKind": "operator", "active": True},
                        {"id": "buyer", "partyRef": "party:b2", "displayKind": "customer", "active": True},
                    ],
                    "mandates": [
                        {"id": "m-s2", "principalId": "@self", "role": "merchant", "allowedActions": ["*"], "active": True},
                        {"id": "m-m2", "principalId": "merchant", "role": "merchant", "allowedActions": ["*"], "active": True},
                        {"id": "m-b2", "principalId": "buyer", "role": "buyer", "allowedActions": ["*"], "active": True},
                    ],
                },
                headers=hdrs2,
                expected=200,
            )
            # Tampered bundle must be rejected!
            tampered = dict(bundle_obj)
            tampered["signature"] = "00" * 32
            st_tamper, _ = http_req(base2, "/api/merchant/commerce/glass/handover/import", tampered, headers=hdrs2)
            assert st_tamper == 400, f"Tampered handover must fail with 400, got {st_tamper}"

            cli_env2 = {**os.environ, "VEYNDO_API_KEY": key2, "VEYNDO_CONFIG_DIR": str(td_path / "cfg2")}
            imp_out = json.loads(
                run_cmd(
                    [str(CLI_BIN), "--server", base2, "--shop", t2, "--json", "handover", "import", "--file", str(bundle_path)],
                    env=cli_env2,
                ).stdout
            )
            assert imp_out["imported"] is True and imp_out["requiresRuntimeLlm"] is False
            assert imp_out["counts"]["evaluators"] >= 1 and imp_out["counts"]["modelLocks"] >= 1

            # Generate fresh design direction & execute complete EIS purchase lifecycle on Instance 2 with 0 LLM access!
            _, gen2 = http_req(
                base2,
                "/api/merchant/commerce/glass/runs",
                {
                    "role": "builder",
                    "modelLockId": ctx1["model_lock_id"],
                    "brandName": "HandoverTargetBrand",
                    "directionId": "expressive",
                    "surface": "storefront",
                },
                headers=hdrs2,
                expected=200,
            )
            _, prom2 = http_req(
                base2,
                "/api/merchant/commerce/glass/promote",
                {
                    "role": "operator",
                    "surface": "storefront",
                    "expectedActiveDigest": a5_info["v1Digest"],
                    "candidateDigest": gen2["artifact"]["digest"],
                },
                headers=hdrs2,
                expected=200,
            )
            assert prom2["deployment"]["activeDigest"] == gen2["artifact"]["digest"]

            _, q2 = http_req(
                base2,
                "/api/merchant/commerce/eis/execute",
                {
                    "verb": "request_quote",
                    "idempotencyKey": "llm-free-q-1",
                    "args": {
                        "offerId": "offer-main",
                        "offerVersion": 1,
                        "valuationPortId": "val.handover_wasm@1.0.0",
                        "valuationInput": {"selectionKey": "llm-free-sku", "unitMinor": 1500, "quantity": 2, "usageUnits": 4, "taxBps": 1900, "currency": "EUR"},
                    },
                },
                headers=hdrs2,
                expected=200,
            )
            _, c2 = http_req(
                base2,
                "/api/merchant/commerce/eis/execute",
                {"verb": "commit_agreement", "idempotencyKey": "llm-free-c-1", "principalId": "buyer", "args": {"quoteId": q2["result"]["quote"]["id"]}},
                headers=hdrs2,
                expected=200,
            )
            agr2_id = c2["result"]["agreement"]["id"]
            stop(p2)
            p2 = None

            # 5. Cold pg_dump -> pg_restore + Graceful SIGINT Drain of Instance 1!
            dump_file = td_path / "cold-backup.pgc"
            # Issue graceful SIGINT drain first on p1!
            p1.send_signal(signal.SIGINT)
            exit_p1 = p1.wait(timeout=20)
            assert exit_p1 == 0, f"p1 SIGINT graceful drain exited with {exit_p1}"
            p1 = None

            run_cmd([pg_dump_bin, "--format=custom", "--no-owner", "--no-acl", "-f", str(dump_file), url1])
            run_cmd([pg_restore_bin, "--exit-on-error", "--no-owner", "--no-acl", "-d", url_restore, str(dump_file)])

            p_rest, base_rest, _, l_rest = start_veyndo_with_env(url_restore, {"PSP_SANDBOX_URL": psp.base_url})
            # Replay exact IdempotencyKeys from before cold backup!
            agr_count_before = int(
                psql_query(psql_bin, url_restore, f"SELECT count(*) FROM public.kernel_agreements WHERE tenant = '{ctx1['tenant']}';")
            )
            _, rep_alloc = http_req(
                base_rest,
                "/api/merchant/commerce/eis/execute",
                {"verb": "reserve_allocation", "idempotencyKey": a5_info["idempotencyKeys"]["reserve"], "args": {"poolId": "pool-main", "quantity": 1, "ttlSeconds": 600}},
                headers=ctx1["hdrs"],
                expected=200,
            )
            assert rep_alloc["result"]["allocation"]["id"] == a5_info["allocationId"]
            _, rep_commit = http_req(
                base_rest,
                "/api/merchant/commerce/eis/execute",
                {
                    "verb": "commit_agreement",
                    "idempotencyKey": a5_info["idempotencyKeys"]["commit"],
                    "principalId": "buyer",
                    "args": {"quoteId": a5_info["quoteId"]},
                },
                headers=ctx1["hdrs"],
                expected=200,
            )
            assert rep_commit["result"]["agreement"]["id"] == a5_info["agreementIdIntactAfterRollback"]
            assert "kernel.agreement.replayed" in rep_commit["events"]
            agr_count_after = int(
                psql_query(psql_bin, url_restore, f"SELECT count(*) FROM public.kernel_agreements WHERE tenant = '{ctx1['tenant']}';")
            )
            assert agr_count_after == agr_count_before, "Cold restore replay created duplicate agreement!"
            stop(p_rest)
            p_rest = None

            # 6. Load Benchmark vs Phase 0 Baseline (`veyndo-load`)
            run_cmd([str(load_bin), "check"])
            p_load, base_load, _, l_load = start_veyndo_with_env(url_load, {"SEED_DEMO": "true"})
            load_out = td_path / "g4-load.json"
            run_cmd(
                [
                    str(load_bin),
                    "run",
                    "--base-url",
                    base_load,
                    "--profile",
                    "smoke",
                    "--dataset",
                    "builtin-demo",
                    "--duration",
                    "8s",
                    "--out",
                    str(load_out),
                ]
            )
            load_res = json.loads(load_out.read_text(encoding="utf-8"))
            stop(p_load)
            p_load = None

        g0_base_path = ROOT / "docs/evidence/architecture-v3/g0-baseline.json"
        g0_base = json.loads(g0_base_path.read_text(encoding="utf-8")) if g0_base_path.exists() else {}
        g0_p95 = g0_base.get("loadStability", {}).get("runs", [{}])[0].get("fairnessP95Ms")

        # Extract representative checkout / browse / search p50/p95/p99
        endpoints = load_res.get("endpoints", {})
        overall_p50 = max((v.get("p50Ms", 0.0) for v in endpoints.values()), default=0.0)
        overall_p95 = max((v.get("p95Ms", 0.0) for v in endpoints.values()), default=0.0)
        overall_p99 = max((v.get("p99Ms", 0.0) for v in endpoints.values()), default=0.0)

        head_commit = run_cmd(["git", "rev-parse", "HEAD"]).stdout.strip()
        report = {
            "gate": "G4-recovery-and-production-hardening",
            "commit": head_commit,
            "pgVersion": pg_version,
            "a5UpgradeCasRollback": a5_info,
            "pspSandboxAndOtel": psp_info,
            "portableHandoverAndLlmFree": {
                "bundleDigest": bundle_obj["bundleDigest"],
                "targetTenant": t2,
                "targetAgreementId": agr2_id,
                "requiresRuntimeLlm": False,
            },
            "coldBackupRestore": {
                "agreementsBefore": agr_count_before,
                "agreementsAfterReplay": agr_count_after,
                "zeroDuplicateBookings": True,
            },
            "replicaRoutingAndDrain": {
                "lowLagRouted": hdr_rep["x-veyndo-routed"],
                "highLagRouted": hdr_pri["x-veyndo-routed"],
                "sigintGracefulExitCode": exit_p1,
            },
            "loadBenchmark": {
                "profile": "smoke",
                "dataset": "builtin-demo",
                "durationSeconds": 8,
                "phase0BaselineFairnessP95Ms": g0_p95,
                "maxEndpointP50Ms": overall_p50,
                "maxEndpointP95Ms": overall_p95,
                "maxEndpointP99Ms": overall_p99,
                "endpoints": endpoints,
                "correctnessPassed": load_res.get("correctness", {}).get("passed", False),
            },
        }
        assert report["loadBenchmark"]["correctnessPassed"] is True, load_res.get("correctness")

        if args.write_evidence:
            out_dir = ROOT / "docs/evidence/architecture-v3"
            out_dir.mkdir(parents=True, exist_ok=True)
            (out_dir / "g4-recovery.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
            (out_dir / "g4-recovery.md").write_text(
                "\n".join(
                    [
                        "# Gate G4 · Recovery, Handover, PSP Sandbox & Production Hardening",
                        "",
                        f"- **Commit**: `{head_commit}`",
                        f"- **PostgreSQL**: `{pg_version}`",
                        f"- **A5 Locked Edit / CAS Race / Rollback**: `casRaceStatuses={a5_info['casRaceStatuses']}`, `agreementIntact={a5_info['agreementIdIntactAfterRollback']}`",
                        f"- **PSP Sandbox (`effect.psp`) + OTel**: `dispatches={psp_info['pspDispatches']}`, `reconciles={psp_info['pspReconciles']}`, `spoofStatus={psp_info['spoofWebhookStatus']}`, `conservedNetEur={psp_info['conservedEurAfterRefundDispute']}`, `spans={psp_info['otelSpanCount']}` (PII redacted)",
                        f"- **Handover + LLM-Free Runtime**: `bundleDigest={bundle_obj['bundleDigest'][:16]}...`, `targetAgreementId={agr2_id}` (`requiresRuntimeLlm=false`)",
                        f"- **Cold `pg_dump`/`pg_restore` Replay**: `{agr_count_before} -> {agr_count_after}` agreements (0 duplicates)",
                        f"- **Replica Lag Routing & Drain**: `lagMs=15 -> {hdr_rep['x-veyndo-routed']}`, `lagMs=500 -> {hdr_pri['x-veyndo-routed']}`, `SIGINT exit={exit_p1}`",
                        f"- **Load Benchmark (`veyndo-load`)**: `p50={overall_p50}ms`, `p95={overall_p95}ms`, `p99={overall_p99}ms` (Phase 0 fairness p95={g0_p95}ms), correctness=`{report['loadBenchmark']['correctnessPassed']}`",
                        "",
                    ]
                ),
                encoding="utf-8",
            )
        print("PASS recovery_and_release against live PostgreSQL:", json.dumps(report["loadBenchmark"]))
        return 0
    finally:
        for p in (p1, p2, p_rest, p_load):
            if p is not None:
                stop(p)
        for lh in (l1, l2, l_rest, l_load):
            if lh is not None:
                lh.close()
        psp.close()
        for db in (db1, db2, db_restore, db_load):
            drop_temp_db(psql_bin, admin_url, db)


if __name__ == "__main__":
    raise SystemExit(main())
