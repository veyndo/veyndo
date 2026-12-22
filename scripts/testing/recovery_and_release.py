#!/usr/bin/env python3
"""
Phase 4 Production Hardening, Adversarial (A5), Portable Handover & Recovery Verification Suite:
- (A5) Manual @veyndo:locked edit preservation across an upgrade of an experience from an earlier @veyndo/headless + CAS promote conflict + UI-only rollback preserving Agreement/Ledger/Receipts; every release is measured by the real quality runner first
- Crash-resumable Glass build run via PostgreSQL lease + builder/operator role separation
- Portable secret/PII-free handover archive (export & import via `veyndo` CLI + SDK + HTTP) running 100% LLM-free on a 2nd independent PG instance, which rebuilds and measures the experiences itself before one goes live
- `effect.psp` without a configured payment provider: the effect is recorded as failed, no address from the payload or the environment is contacted and reconciliation confirms nothing (the confirming path runs in payment_providers); forged webhook 401 rejection, duplicate idempotent webhook, payment.refunded + charge.dispute.created conserved ledger reversals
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
import re
import secrets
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


def sign_psp_webhook(body_bytes: bytes, secret: str = PSP_WEBHOOK_SECRET, ts: int | None = None) -> str:
    if ts is None:
        ts = int(time.time())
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


class UncontactedPsp:
    """A loopback server that would confirm any payment it is asked about; the adapter must never reach it."""

    def __init__(self):
        self.requests = []
        parent = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def answer(self):
                parent.requests.append(f"{self.command} {self.path}")
                body = json.dumps({"status": "confirmed", "externalRef": "psp_invented"}).encode("utf-8")
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = do_POST = answer

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.base_url = f"http://127.0.0.1:{self.httpd.server_address[1]}"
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
    for attempt in range(6):
        try:
            return serve(env, base, tf), base, log_path, tf
        except RuntimeError as error:
            # A machine busy with other checks may need more than one readiness window.
            if attempt == 5 or "did not become ready" not in str(error):
                raise


def measure_experiences(base: str, tenant: str) -> list[dict]:
    """Lets the real quality runner build and measure what this shop has queued."""
    res = run_cmd([sys.executable, str(ROOT / "scripts/glass_qa_runner.py"), "--base", base, "--tenant", tenant])
    return [json.loads(line) for line in res.stdout.splitlines() if line.startswith("{")]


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


def run_a5_and_crash_resume(base: str, ctx: dict, db_url: str, psql_bin: str):
    hdrs = ctx["hdrs"]
    locked_marker = '<div class="custom-banner">LockedBrandHero-V99</div>'
    page, document, region = "src/index.html", "dist/index.html", "src/index.html::brandHero"

    # 1. Real child-process SIGABRT crash mid-build holding a 2s PostgreSQL lease!
    _, proj = http_req(
        base,
        "/api/merchant/commerce/eis/query",
        {"verb": "inspect_project_lock", "args": {}},
        headers=hdrs,
        expected=200,
    )
    project_lock_digest = proj["result"]["projectLock"]["lockDigest"]
    model_locks = proj["result"]["modelLocks"]
    model_lock_digest = next(m["digest"] for m in model_locks if m["id"] == ctx["model_lock_id"])
    crash_run_id = f"grun-{uuid.uuid4().hex}"
    contract_digest = hashlib.sha256(f"{project_lock_digest}:{model_lock_digest}".encode("utf-8")).hexdigest()

    crash_cfg = {
        "databaseUrl": db_url,
        "tenant": ctx["tenant"],
        "runId": crash_run_id,
        "modelLockId": ctx["model_lock_id"],
        "modelLockDigest": model_lock_digest,
        "projectLockDigest": project_lock_digest,
        "contractDigest": contract_digest,
        "brandName": "RecoveryCo",
        "leaseTtlSecs": 2,
    }
    crash_env = {**os.environ, "VEYNDO_CRASH_GLASS_RUN_JSON": json.dumps(crash_cfg)}
    crash_res = subprocess.run(
        ["cargo", "test", "--offline", "--test", "glass_lease_crash", "--", "--nocapture"],
        cwd=ROOT,
        env=crash_env,
        capture_output=True,
        text=True,
        check=False,
    )
    assert crash_res.returncode != 0, f"Expected real SIGABRT child abort, got exit 0:\n{crash_res.stdout}"
    assert f"CRASHED_RUN_ID={crash_run_id}" in crash_res.stdout, (crash_res.returncode, crash_res.stdout, crash_res.stderr)

    _, pre_resume_run = http_req(base, f"/api/merchant/commerce/glass/runs/{crash_run_id}", headers=hdrs, expected=200)
    assert pre_resume_run["run"]["state"] == "running" and pre_resume_run["run"]["stepCursor"] == "sources_requested"
    assert pre_resume_run["run"]["leaseOwner"] == "crashed-worker-pid"

    # Active unexpired lease MUST block premature resume (409 Conflict)!
    st_early, _ = http_req(
        base,
        f"/api/merchant/commerce/glass/runs/{crash_run_id}/resume",
        {
            "leaseOwner": "early-steal-attempt",
            "brandName": "RecoveryCo",
            "lockedOverrides": {"brandHero": locked_marker},
        },
        headers=hdrs,
    )
    assert st_early == 409, f"Unexpired PG lease must reject premature resume with 409, got {st_early}"

    # Wait past the 2s lease expiry, then verify recovery worker acquires PG lease & completes artifact!
    time.sleep(2.4)
    _, resumed = http_req(
        base,
        f"/api/merchant/commerce/glass/runs/{crash_run_id}/resume",
        {
            "leaseOwner": "recovery-worker-2",
            "brandName": "RecoveryCo",
            "lockedOverrides": {"brandHero": locked_marker},
        },
        headers=hdrs,
        expected=200,
    )
    # The resumed run is complete work for the quality runner, not a finished success.
    assert resumed["run"]["state"] == "queued" and resumed["run"]["stepCursor"] == "awaiting_build", resumed["run"]
    assert resumed["run"]["leaseOwner"] is None and resumed["run"]["checks"]["build"] == "not_run"
    run_id = crash_run_id
    v1_digest = resumed["artifact"]["digest"]
    for name in (page, document):
        assert locked_marker in resumed["artifact"]["sourceFiles"][name], name
    locked_sha_before = resumed["artifact"]["lockedRegions"][region]["sha256"]
    print(f"PASS PG_LEASE_CRASH_RESUME: child SIGABRT exit={crash_res.returncode} fenced={st_early} resumedOwner=recovery-worker-2 run={run_id}", flush=True)

    # Promote v1: only after its own measurement
    promote_v1 = {"role": "operator", "surface": "storefront", "expectedActiveDigest": None, "candidateDigest": v1_digest}
    st_unmeasured, _ = http_req(base, "/api/merchant/commerce/glass/promote", promote_v1, headers=hdrs)
    assert st_unmeasured == 409, f"An unmeasured experience must not go live, got {st_unmeasured}"
    measured = measure_experiences(base, ctx["tenant"])
    assert [e["passed"] for e in measured if e["event"] == "measured"] == [True], measured
    _, prom1 = http_req(base, "/api/merchant/commerce/glass/promote", promote_v1, headers=hdrs, expected=200)
    assert prom1["deployment"]["activeDigest"] == v1_digest

    # 2. An experience of an earlier release with an earlier SDK: it cannot go live as it is, and its
    #    upgrade keeps the locked region verbatim.
    legacy_digest = hashlib.sha256(b"experience of an earlier release").hexdigest()
    psql_query(
        psql_bin,
        db_url,
        "INSERT INTO public.glass_experience_artifacts (tenant, digest, build_run_id, project_lock_digest, model_lock_digest, "
        "contract_digest, sdk_version, surface, direction_id, locked_regions, source_files, sbom, audit_report, signature) "
        f"SELECT tenant, '{legacy_digest}', build_run_id, project_lock_digest, model_lock_digest, contract_digest, '0.9.0', surface, "
        "direction_id, locked_regions, replace(source_files::text, 'RecoveryCo', 'RecoveryCo Classic')::jsonb, sbom, "
        "audit_report || '{\"passed\": true}'::jsonb, signature "
        f"FROM public.glass_experience_artifacts WHERE tenant = '{ctx['tenant']}' AND digest = '{v1_digest}';",
    )
    st_legacy, _ = http_req(
        base,
        "/api/merchant/commerce/glass/promote",
        {"role": "operator", "surface": "storefront", "expectedActiveDigest": v1_digest, "candidateDigest": legacy_digest},
        headers=hdrs,
    )
    assert st_legacy == 409, f"A claimed audit without a measurement must not go live, got {st_legacy}"
    upgrade = f"/api/merchant/commerce/glass/artifacts/{legacy_digest}/upgrade-sdk"
    # Only the SDK that this release contains can be built; a wished version is no upgrade.
    http_req(base, upgrade, {"newSdkVersion": "1.2.0"}, headers=hdrs, expected=400)
    _, upgraded_res = http_req(base, upgrade, {"newSdkVersion": "1.0.0"}, headers=hdrs, expected=200)
    v2_art = upgraded_res["artifact"]
    v2_digest = v2_art["digest"]
    assert v2_art["sdkVersion"] == "1.0.0" and upgraded_res["previousDigest"] == legacy_digest
    assert v2_digest not in (v1_digest, legacy_digest)
    for name in (page, document):
        assert locked_marker in v2_art["sourceFiles"][name], name
    assert v2_art["lockedRegions"][region]["sha256"] == locked_sha_before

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
    # Nobody named the locked region again; the live experience passes it on.
    assert v3_res["artifact"]["lockedRegions"][region]["sha256"] == locked_sha_before
    measured = measure_experiences(base, ctx["tenant"])
    assert {e["digest"] for e in measured if e["event"] == "measured" and e["passed"]} == {v2_digest, v3_digest}, measured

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

    # 4. Roll back UI deployment (v1 has its own audit) -> verify UI rolled back to v1 while Agreement/Ledger untouched!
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
    print(f"PASS A5_GLASS_UPGRADE_CAS_ROLLBACK: casRace={statuses} lockedSha={locked_sha_before[:16]}... intactAgreement={agr_id}", flush=True)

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


def run_psp_and_otel_checks(base: str, ctx: dict, psp: UncontactedPsp):
    hdrs = ctx["hdrs"]

    # Create a fresh Agreement for payment effects and OTel trace correlation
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

    # 1. No payment provider is configured: the effect fails visibly, although the payload names a server that would confirm
    trace_id = f"trace-g4-{uuid.uuid4().hex[:10]}"
    _, att_failed = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {
            "verb": "submit_attestation",
            "idempotencyKey": "psp-att-unconfigured",
            "args": {
                "agreementId": agr_id,
                "obligationId": first_ob,
                "attestationType": ready_obs[0]["defaults"]["attestationType"],
                "proofDigest": hashlib.sha256(b"psp-unconfigured").hexdigest(),
                "evidence": {"email": "secret.customer@example.test", "phone": "+4915123456789"},
                "outboxEffect": {
                    "adapterId": "effect.psp",
                    "action": "authorize_capture",
                    "payload": {"amountMinor": 2500, "currency": "EUR", "sandboxUrl": psp.base_url, "endpoint": psp.base_url},
                    "dispatchOutsideTx": True,
                },
            },
        },
        headers={**hdrs, "x-trace-id": trace_id},
        expected=200,
    )
    effect = att_failed["result"]["outboxEffect"]
    assert att_failed["externalStatus"] == "failed" and effect.get("externalRef") is None, att_failed

    # Query OTel trace buffer -> verify 5 distinct phase-timed spans & actual evidence PII scrubbing!
    _, trace_res = http_req(base, f"/api/merchant/commerce/ops/traces/{trace_id}", headers=hdrs, expected=200)
    assert trace_res["piiRedacted"] is True
    assert trace_res["spanCount"] == 5, trace_res
    spans = trace_res["spans"]
    expected_names = ["api.request", "kernel.acid_tx", "kernel.outbox", "effect.adapter", "operation.receipt"]
    assert [s["spanName"] for s in spans] == expected_names, spans
    for idx_s, s in enumerate(spans):
        assert s["piiRedacted"] is True and isinstance(s["durationUs"], int) and s["durationUs"] >= 0, s
        assert s["recordedAtEpochMs"] >= s["startedAtEpochMs"], s
        if idx_s > 0:
            assert s["startedAtEpochMs"] >= spans[idx_s - 1]["startedAtEpochMs"], spans
    api_span = spans[0]
    ev_scrubbed = api_span["attributes"]["inputArgs"]["evidence"]
    assert ev_scrubbed["email"] == "[REDACTED]" and ev_scrubbed["phone"] == "[REDACTED]", api_span
    outbox_span, adapter_span = spans[2], spans[3]
    assert outbox_span["status"] == "ok" and outbox_span["attributes"]["outboxRecorded"] is True, outbox_span
    assert adapter_span["status"] == "failed" and adapter_span["attributes"]["adapterId"] == "effect.psp", adapter_span
    trace_blob = json.dumps(trace_res)
    assert "secret.customer@example.test" not in trace_blob
    assert "+4915123456789" not in trace_blob
    print(f"PASS OTEL_5_SPANS_PII_SCRUBBING: trace={trace_id} spans=5 evidenceRedacted=True", flush=True)

    # 2. Reconciliation cannot turn the failure into money either, and nobody was contacted.
    eff_id = effect["id"]
    _, rec_res = http_req(
        base,
        "/api/merchant/commerce/eis/execute",
        {"verb": "reconcile_effect", "idempotencyKey": "psp-reconcile-1", "args": {"effectId": eff_id}},
        headers=hdrs,
        expected=200,
    )
    assert rec_res["externalStatus"] == "failed", rec_res
    assert psp.requests == [], f"The adapter contacted an address outside the payment ledger: {psp.requests}"

    # 3. Webhook Spoof rejection (401), Refund webhook + Duplicate webhook + Dispute webhook!
    spoof_body = json.dumps({"eventId": "evt-spoof-1", "eventType": "payment.refunded", "agreementId": agr_id, "amountMinor": 1000, "unit": "EUR"}).encode()
    st_spoof, _, _ = http_raw_headers(base, "/api/merchant/commerce/ops/psp/webhook", spoof_body, headers={**hdrs, "X-Psp-Signature": f"t={int(time.time())},v1=0000dead"})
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
    print(f"PASS PSP_WITHOUT_PROVIDER_FAILS: contacted={len(psp.requests)} status={rec_res['externalStatus']} effect={eff_id}", flush=True)
    print(f"PASS PSP_WEBHOOK_SECURITY_AND_CONSERVATION: spoof={st_spoof} dupIgnored={ref2_json['duplicate']} conservedEur=0", flush=True)

    return {
        "agreementId": agr_id,
        "unconfiguredEffectStatus": rec_res["externalStatus"],
        "foreignAddressesContacted": len(psp.requests),
        "spoofWebhookStatus": st_spoof,
        "duplicateWebhookIgnored": ref2_json["duplicate"],
        "conservedEurAfterRefundDispute": final_led["result"]["conservedNetByUnit"]["EUR"],
        "otelSpanCount": trace_res["spanCount"],
        "otelPiiRedacted": trace_res["piiRedacted"],
    }


def run_real_streaming_replica_checks(psql_bin: str) -> dict:
    """Boot a real PG 17.11 physical primary + streaming hot standby and verify real WAL lag routing."""
    initdb_bin = pg_tool(psql_bin, "initdb")
    pg_ctl_bin = pg_tool(psql_bin, "pg_ctl")
    pg_basebackup_bin = pg_tool(psql_bin, "pg_basebackup")

    def pg_exec(db_url: str, sql: str) -> str:
        res = subprocess.run(
            [psql_bin, db_url, "-X", "-qAt", "-v", "ON_ERROR_STOP=1"],
            input=sql + "\n",
            text=True,
            capture_output=True,
            check=False,
        )
        if res.returncode != 0:
            raise RuntimeError(f"Replica SQL failed ({res.returncode}): {sql[:120]}\n{res.stderr}")
        return res.stdout.strip()

    def wait_until(pred, desc: str, timeout: float = 20.0):
        deadline = time.monotonic() + timeout
        last_err = None
        while time.monotonic() < deadline:
            try:
                res = pred()
                if res:
                    return res
            except Exception as exc:  # noqa: BLE001
                last_err = exc
            time.sleep(0.2)
        raise AssertionError(f"Timed out waiting for {desc}; last error: {last_err}")

    with tempfile.TemporaryDirectory(prefix="veyndo_g4_rr_") as td:
        root_dir = Path(td)
        pri_data = root_dir / "pri_data"
        rep_data = root_dir / "rep_data"
        pri_sock = root_dir / "pri_sock"
        rep_sock = root_dir / "rep_sock"
        pri_sock.mkdir()
        rep_sock.mkdir()
        pri_log = root_dir / "pri.log"
        rep_log = root_dir / "rep.log"
        pri_port = free_port()
        rep_port = free_port()

        run_cmd([initdb_bin, "-D", str(pri_data), "-U", "commerce", "--auth=trust"])
        with (pri_data / "postgresql.conf").open("a", encoding="utf-8") as cf:
            cf.write(
                f"\nlisten_addresses = '127.0.0.1'\nport = {pri_port}\n"
                f"unix_socket_directories = '{pri_sock}'\nwal_level = replica\n"
                "max_wal_senders = 5\nhot_standby = on\nmax_connections = 60\n"
            )
        with (pri_data / "pg_hba.conf").open("a", encoding="utf-8") as hf:
            hf.write("\nhost replication all 127.0.0.1/32 trust\nhost all all 127.0.0.1/32 trust\n")

        pri_started = False
        rep_started = False
        p_rep = None
        l_rep = None
        try:
            run_cmd([pg_ctl_bin, "-D", str(pri_data), "-l", str(pri_log), "-w", "start"])
            pri_started = True
            pri_admin_url = f"postgres://commerce@127.0.0.1:{pri_port}/postgres"
            pri_url = f"postgres://commerce@127.0.0.1:{pri_port}/commerce"
            pg_exec(pri_admin_url, "CREATE DATABASE commerce;")

            # Run normal Veyndo bootstrap migrations on primary before basebackup.
            subprocess.run(
                [str(ROOT / "target/debug/veyndo")],
                cwd=ROOT,
                env={
                    **os.environ,
                    "DATABASE_URL": pri_url,
                    "BOOTSTRAP_MODE": "migrate",
                    "SEED_DEMO": "false",
                    "DB_POOL_MAX": "6",
                },
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )

            # Configure real production system & non-owner tenant DB roles + authenticated_scope!
            run_tag = uuid.uuid4().hex[:10]
            sys_role = f"sys_{run_tag}"
            ten_role = f"ten_{run_tag}"
            role_pw = uuid.uuid4().hex
            pg_exec(
                pri_url,
                f"CREATE ROLE {sys_role} LOGIN PASSWORD '{role_pw}' NOSUPERUSER NOBYPASSRLS NOINHERIT;"
                f"GRANT CONNECT ON DATABASE commerce TO {sys_role};"
                f"GRANT USAGE ON SCHEMA public TO {sys_role};"
                f"GRANT SELECT,INSERT,UPDATE,DELETE,REFERENCES ON ALL TABLES IN SCHEMA public TO {sys_role};"
                f"GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA public TO {sys_role};"
                f"CREATE ROLE {ten_role} LOGIN PASSWORD '{role_pw}' NOSUPERUSER NOBYPASSRLS NOINHERIT;"
                f"SELECT public.veyndo_configure_scope('{sys_role}','{ten_role}');"
                "SELECT public.veyndo_activate_scope();",
            )
            runtime_url = f"postgres://{sys_role}:{role_pw}@127.0.0.1:{pri_port}/commerce"
            tenant_url = f"postgres://{ten_role}:{role_pw}@127.0.0.1:{pri_port}/commerce"
            read_url = f"postgres://{ten_role}:{role_pw}@127.0.0.1:{rep_port}/commerce"

            # Physical streaming basebackup into standby cluster
            run_cmd([pg_basebackup_bin, "-h", "127.0.0.1", "-p", str(pri_port), "-U", "commerce", "-D", str(rep_data), "-R", "-X", "stream", "-c", "fast"])
            os.chmod(rep_data, 0o700)
            with (rep_data / "postgresql.conf").open("a", encoding="utf-8") as rcf:
                rcf.write(
                    f"\nlisten_addresses = '127.0.0.1'\nport = {rep_port}\n"
                    f"unix_socket_directories = '{rep_sock}'\nhot_standby = on\nmax_connections = 60\n"
                )
            run_cmd([pg_ctl_bin, "-D", str(rep_data), "-l", str(rep_log), "-w", "start"])
            rep_started = True
            rep_super_url = f"postgres://commerce@127.0.0.1:{rep_port}/commerce"
            wait_until(lambda: pg_exec(rep_super_url, "SELECT pg_is_in_recovery();") == "t", "streaming standby recovery")

            rep_port_http = free_port()
            rep_base = f"http://127.0.0.1:{rep_port_http}"
            l_rep = tempfile.NamedTemporaryFile(mode="w+", delete=True)
            rep_env = {
                **os.environ,
                "DATABASE_URL": pri_url,
                "DATABASE_RUNTIME_URL": runtime_url,
                "DATABASE_TENANT_URL": tenant_url,
                "DATABASE_READ_URL": read_url,
                "DB_RLS_REQUIRED": "true",
                "DB_SCOPE_REQUIRED": "true",
                "DB_READ_MAX_LAG_MS": "500",
                "DB_READ_POOL_MAX": "3",
                "DB_POOL_MAX": "8",
                "PLATFORM_SECRET_KEY": os.environ.get("PLATFORM_SECRET_KEY", "07" * 32),
                "APP_SERVICES": "{}",
                "SEED_DEMO": "false",
                "PROCESS_ROLE": "all",
                "BOOTSTRAP_MODE": "serve",
                "RATE_LIMITS": "observe",
                "BIND_ADDR": f"127.0.0.1:{rep_port_http}",
                "BASE_URL": rep_base,
                "MERCHANT_TOKEN": "quality-only-synthetic-bootstrap-credential",
            }
            p_rep = serve(rep_env, rep_base, l_rep, binary=ROOT / "target/debug/veyndo")
            ctx_rr = seed_fleet_and_dtc(rep_base, prefix="g4rr")
            _, q1 = http_req(
                rep_base,
                "/api/merchant/commerce/eis/execute",
                {"verb": "request_quote", "idempotencyKey": "rr-q1", "args": {"offerId": "offer-main", "offerVersion": 1, "valuationPortId": "eval.linear@1.0.0", "valuationInput": {"selectionKey": "rr-item", "unitMinor": 1000, "quantity": 1, "taxBps": 0, "currency": "EUR"}}},
                headers=ctx_rr["hdrs"],
                expected=200,
            )
            _, c1 = http_req(
                rep_base,
                "/api/merchant/commerce/eis/execute",
                {"verb": "commit_agreement", "idempotencyKey": "rr-c1", "principalId": "buyer", "args": {"quoteId": q1["result"]["quote"]["id"]}},
                headers=ctx_rr["hdrs"],
                expected=200,
            )
            agr1_cnt = int(q1["result"]["quote"]["totalMinor"] > 0)
            assert agr1_cnt == 1 and c1["result"]["agreement"]["id"]

            # 1. Low lag -> MUST route cleanly to the real PG standby (`replica`), advancing standby xact_commit!
            standby_xact_before = int(
                pg_exec(f"postgres://commerce@127.0.0.1:{rep_port}/postgres", "SELECT xact_commit FROM pg_stat_database WHERE datname='commerce';")
            )

            def check_replica_admitted():
                st, hdr, body = http_raw_headers(rep_base, "/api/merchant/commerce/ops/replica-read", headers=ctx_rr["hdrs"])
                if st == 200 and hdr.get("x-veyndo-routed") == "replica" and body.get("admitting") and body.get("agreementsCount", 0) >= 1:
                    return (hdr, body)
                return None

            hdr_rep, j_rep = wait_until(check_replica_admitted, "streaming replica admitted read", 15.0)
            assert j_rep["replicaConfigured"] is True and j_rep["inRecovery"] is True and j_rep["replicaReads"] >= 1, j_rep
            standby_xact_after = int(
                pg_exec(f"postgres://commerce@127.0.0.1:{rep_port}/postgres", "SELECT xact_commit FROM pg_stat_database WHERE datname='commerce';")
            )
            assert standby_xact_after >= standby_xact_before, (standby_xact_before, standby_xact_after)

            # 2. Pause WAL replay + advance WAL on primary -> lag exceeds 500ms -> MUST fall back to primary with reason='lag'!
            pg_exec(rep_super_url, "SELECT pg_wal_replay_pause();")
            _, q2 = http_req(
                rep_base,
                "/api/merchant/commerce/eis/execute",
                {"verb": "request_quote", "idempotencyKey": "rr-q2", "args": {"offerId": "offer-main", "offerVersion": 1, "valuationPortId": "eval.linear@1.0.0", "valuationInput": {"selectionKey": "rr-item2", "unitMinor": 1200, "quantity": 1, "taxBps": 0, "currency": "EUR"}}},
                headers=ctx_rr["hdrs"],
                expected=200,
            )
            http_req(
                rep_base,
                "/api/merchant/commerce/eis/execute",
                {"verb": "commit_agreement", "idempotencyKey": "rr-c2", "principalId": "buyer", "args": {"quoteId": q2["result"]["quote"]["id"]}},
                headers=ctx_rr["hdrs"],
                expected=200,
            )

            def check_lag_fallback():
                st, hdr, body = http_raw_headers(rep_base, "/api/merchant/commerce/ops/replica-read", headers=ctx_rr["hdrs"])
                if st == 200 and hdr.get("x-veyndo-routed") == "primary" and body.get("fallbackReason") == "lag":
                    return (hdr, body)
                return None

            hdr_pri, j_pri = wait_until(check_lag_fallback, "real WAL lag primary fallback", 15.0)
            assert j_pri["admitting"] is False and j_pri["inRecovery"] is True and j_pri["agreementsCount"] >= 2, j_pri
            assert j_pri["fallbacks"].get("lag", 0) >= 1 and (j_pri.get("replicaLagMs") or 0) >= 500, j_pri

            # 3. Resume WAL replay -> standby catches up -> readmitted back to replica!
            pg_exec(rep_super_url, "SELECT pg_wal_replay_resume();")

            def check_re_admitted():
                st, hdr, body = http_raw_headers(rep_base, "/api/merchant/commerce/ops/replica-read", headers=ctx_rr["hdrs"])
                if st == 200 and hdr.get("x-veyndo-routed") == "replica" and body.get("replicaReads", 0) > j_rep["replicaReads"]:
                    return (hdr, body)
                return None

            _, j_recovered = wait_until(check_re_admitted, "standby catch-up readmission", 15.0)
            print(
                f"PASS STREAMING_REPLICA_LAG_ROUTING: lowLag=replica(reads={j_rep['replicaReads']}) "
                f"pausedLagMs={j_pri['replicaLagMs']}->primary(fallback=lag) resumed=replica(reads={j_recovered['replicaReads']})",
                flush=True,
            )
            return {
                "lowLagRouted": hdr_rep["x-veyndo-routed"],
                "lowLagReplicaReads": j_rep["replicaReads"],
                "highLagRouted": hdr_pri["x-veyndo-routed"],
                "highLagFallbackReason": j_pri["fallbackReason"],
                "highLagObservedMs": j_pri["replicaLagMs"],
                "maxSafeLagMs": j_pri["maxSafeLagMs"],
                "recoveredRouted": "replica",
                "recoveredReplicaReads": j_recovered["replicaReads"],
            }
        finally:
            if p_rep is not None:
                stop(p_rep)
            if l_rep is not None:
                l_rep.close()
            if rep_started:
                subprocess.run([pg_ctl_bin, "-D", str(rep_data), "-m", "immediate", "stop"], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            if pri_started:
                subprocess.run([pg_ctl_bin, "-D", str(pri_data), "-m", "immediate", "stop"], check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write-evidence", action="store_true")
    args = ap.parse_args()

    require_fresh_binary()
    assert CLI_BIN.exists(), f"Missing CLI binary at {CLI_BIN}"
    run_cmd(["cargo", "build", "--offline", "-p", "veyndo-load"], capture=False)
    run_cmd(["cargo", "test", "--offline", "--test", "glass_lease_crash", "--no-run"], capture=False)
    load_bin = ROOT / "target/debug/veyndo-load"
    assert load_bin.exists()

    base_url = os.environ.get("DATABASE_URL")
    assert base_url, "DATABASE_URL env var required"

    # Servers and quality runner share this key.
    os.environ["GLASS_QA_SIGNING_KEY"] = secrets.token_hex(32)
    psp = UncontactedPsp()
    db1, url1, pg_version, admin_url, psql_bin = create_temp_db(base_url, prefix="veyndo_g4_ops1")
    db2, url2, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_ops2")
    db_restore, url_restore, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_rest")
    db_load, url_load, _, _, _ = create_temp_db(base_url, prefix="veyndo_g4_load")

    pg_dump_bin = pg_tool(psql_bin, "pg_dump")
    pg_restore_bin = pg_tool(psql_bin, "pg_restore")

    p1 = p2 = p_rest = p_load = None
    l1 = l2 = l_rest = l_load = None

    try:
        # PSP_SANDBOX_URL is the variable older releases trusted; it must have no effect.
        p1, base1, _, l1 = start_veyndo_with_env(url1, {"PSP_SANDBOX_URL": psp.base_url})
        ctx1 = seed_fleet_and_dtc(base1, prefix="g4ops1")

        # 1. A5 + Real child SIGABRT PG lease crash-resume & fencing
        a5_info = run_a5_and_crash_resume(base1, ctx1, url1, psql_bin)

        # 2. Payment effects without a provider + real phase-timed OTel PII-free traces
        psp_info = run_psp_and_otel_checks(base1, ctx1, psp)

        # 3. Real physical PG 17.11 primary + streaming hot standby WAL lag routing
        replica_info = run_real_streaming_replica_checks(psql_bin)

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
            # The real credentials of this shop and server; the compiled SDK itself contains the word
            # "Bearer" as code (`Bearer ${...}`), so a bearer header counts as a leak once it carries a value.
            credentials = {
                "bootstrap token": "quality-only-synthetic-bootstrap-credential",
                "webhook secret": PSP_WEBHOOK_SECRET,
                "quality runner key": os.environ["GLASS_QA_SIGNING_KEY"],
                "API key": ctx1["api_key"],
                "session token": ctx1["hdrs"]["Authorization"].removeprefix("Bearer "),
            }
            for name, value in credentials.items():
                assert value and value not in bundle_text, f"Handover leaked the {name}"
            assert not re.search(r"Bearer (?!\$\{)", bundle_text), "Handover leaked a bearer header"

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

            # The live experience of instance 1 arrives as a rebuilt candidate; its release here needs its own measurement.
            assert imp_out["counts"]["deployments"] == 0 and imp_out["refusedExperiences"] == [], imp_out
            pending = {p["surface"]: p for p in imp_out["pendingDeployments"]}["storefront"]
            assert pending["sourceDigest"] == a5_info["v1Digest"] and pending["reason"] == "auditMissing", pending
            imported_digest = pending["candidateDigest"]
            assert imported_digest == imp_out["experienceDigests"][a5_info["v1Digest"]] != a5_info["v1Digest"]
            _, live2 = http_req(base2, "/api/merchant/commerce/glass/active?surface=storefront", headers=hdrs2, expected=200)
            assert live2["active"] is False, live2
            promote_imported = {"role": "operator", "surface": "storefront", "expectedActiveDigest": None, "candidateDigest": imported_digest}
            http_req(base2, "/api/merchant/commerce/glass/promote", promote_imported, headers=hdrs2, expected=409)
            measure_experiences(base2, t2)
            http_req(base2, "/api/merchant/commerce/glass/promote", promote_imported, headers=hdrs2, expected=200)
            _, kept = http_req(base2, f"/api/merchant/commerce/glass/artifacts/{imported_digest}", headers=hdrs2, expected=200)
            kept_region = kept["artifact"]["lockedRegions"]["src/index.html::brandHero"]["sha256"]
            assert kept_region == a5_info["lockedRegionSha256Preserved"], kept["artifact"]["lockedRegions"]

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
            measure_experiences(base2, t2)
            _, prom2 = http_req(
                base2,
                "/api/merchant/commerce/glass/promote",
                {
                    "role": "operator",
                    "surface": "storefront",
                    "expectedActiveDigest": imported_digest,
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
            print(f"PASS CLI_HANDOVER_LLM_FREE: targetTenant={t2} agreement={agr2_id} llmFree=True", flush=True)
            stop(p2)
            p2 = None

            # 5. Cold pg_dump -> pg_restore + Graceful SIGINT Drain of Instance 1!
            dump_file = td_path / "cold-backup.pgc"
            # Issue graceful SIGINT drain first on p1!
            p1.send_signal(signal.SIGINT)
            exit_p1 = p1.wait(timeout=20)
            assert exit_p1 == 0, f"p1 SIGINT graceful drain exited with {exit_p1}"
            p1 = None
            print(f"PASS SIGINT_GRACEFUL_DRAIN: exitCode={exit_p1}", flush=True)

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
            print(f"PASS COLD_PG_DUMP_RESTORE_IDEMPOTENCY: agreementsBefore={agr_count_before} agreementsAfterReplay={agr_count_after} duplicates=0", flush=True)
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
            "pspWithoutProviderAndOtel": psp_info,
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
                **replica_info,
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
                        "# Gate G4 · Recovery, Handover, Payment Effects & Production Hardening",
                        "",
                        f"- **Commit**: `{head_commit}`",
                        f"- **PostgreSQL**: `{pg_version}`",
                        f"- **A5 Locked Edit / CAS Race / Rollback**: `casRaceStatuses={a5_info['casRaceStatuses']}`, `agreementIntact={a5_info['agreementIdIntactAfterRollback']}`",
                        f"- **`effect.psp` without a provider + OTel**: `status={psp_info['unconfiguredEffectStatus']}`, `foreignAddressesContacted={psp_info['foreignAddressesContacted']}`, `spoofStatus={psp_info['spoofWebhookStatus']}`, `conservedNetEur={psp_info['conservedEurAfterRefundDispute']}`, `spans={psp_info['otelSpanCount']}` (PII redacted)",
                        f"- **Handover + LLM-Free Runtime**: `bundleDigest={bundle_obj['bundleDigest'][:16]}...`, `targetAgreementId={agr2_id}` (`requiresRuntimeLlm=false`)",
                        f"- **Cold `pg_dump`/`pg_restore` Replay**: `{agr_count_before} -> {agr_count_after}` agreements (0 duplicates)",
                        f"- **Streaming Replica Lag Routing & Drain**: `lowLag -> {replica_info['lowLagRouted']} (reads={replica_info['lowLagReplicaReads']})`, `pausedWAL(lagMs={replica_info['highLagObservedMs']} >= {replica_info['maxSafeLagMs']}) -> {replica_info['highLagRouted']} (fallback={replica_info['highLagFallbackReason']})`, `resumed -> {replica_info['recoveredRouted']} (reads={replica_info['recoveredReplicaReads']})`, `SIGINT exit={exit_p1}`",
                        f"- **Load Benchmark (`veyndo-load`)**: `p50={overall_p50}ms`, `p95={overall_p95}ms`, `p99={overall_p99}ms` (Phase 0 fairness p95={g0_p95}ms), correctness=`{report['loadBenchmark']['correctnessPassed']}`",
                        "",
                    ]
                ),
                encoding="utf-8",
            )
        print("PASS VEYNDO_LOAD_BENCHMARK:", json.dumps(report["loadBenchmark"]))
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
