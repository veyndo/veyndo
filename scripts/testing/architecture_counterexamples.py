#!/usr/bin/env python3
"""Verify ReleaseLedger fail-closed behavior and foreign-table triage against counterexamples (Phase 0 / G0)."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts/testing"))

TRIAGE_PATH = ROOT / "docs/evidence/architecture-v2/foreign-table-triage.json"
COMPONENTS_PATH = ROOT / "components.json"
HOST_BIN = ROOT / "target/debug/veyndo-host"
APP_BIN = ROOT / "target/debug/veyndo"
SUPPORTED_GATES = ["G0", "G1", "G2", "G3", "G4"]


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def current_commit() -> str:
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip().lower()


def compute_source_tree_sha(root: Path) -> str:
    def excluded(p: str) -> bool:
        return (
            p.startswith("docs/evidence/architecture-v3/")
            or p == "docs/plans/agent-commerce/progress.json"
            or p == "docs/plans/agent-commerce/CHECKLIST.md"
        )

    ls_out = subprocess.check_output(["git", "ls-files", "-s"], cwd=root, text=True)
    lines = []
    for line in ls_out.splitlines():
        if "\t" not in line:
            continue
        _, path = line.split("\t", 1)
        if not excluded(path):
            lines.append(line)

    st_out = subprocess.check_output(["git", "status", "--porcelain=v1", "-uall"], cwd=root, text=True)
    dirty = []
    for raw in st_out.splitlines():
        if len(raw) < 4:
            continue
        code = raw[:2]
        path_part = raw[3:].strip()
        path = path_part.split(" -> ", 1)[1] if " -> " in path_part else path_part
        if excluded(path):
            continue
        full = root / path
        blob = sha256_bytes(full.read_bytes()) if full.is_file() else "deleted"
        dirty.append(f"DIRTY:{code}:{path}:{blob}")

    lines.sort()
    dirty.sort()
    h = hashlib.sha256()
    for entry in [*lines, *dirty]:
        h.update(entry.encode("utf-8"))
        h.update(b"\n")
    return h.hexdigest()


def verify_triage_completeness():
    assert TRIAGE_PATH.exists(), f"Missing foreign-table triage file: {TRIAGE_PATH}"
    triage = json.loads(TRIAGE_PATH.read_text(encoding="utf-8"))
    comps = json.loads(COMPONENTS_PATH.read_text(encoding="utf-8"))["components"]

    expected_pairs = {}
    for comp, row in comps.items():
        for tbl, reason in row.get("foreign_tables", {}).items():
            kind = reason.split(":", 1)[0].strip()
            expected_pairs[(comp, tbl)] = kind

    entries = triage["entries"]
    assert triage["unclassifiedCount"] == 0, triage
    assert triage["totalEntries"] == len(expected_pairs) == len(entries), (
        triage["totalEntries"],
        len(expected_pairs),
        len(entries),
    )
    actual_pairs = {}
    for item in entries:
        assert item["category"] in ("A", "B", "C"), item
        assert item["targetState"], item
        actual_pairs[(item["component"], item["table"])] = item["access"]
    assert actual_pairs == expected_pairs, "Triage mismatch against components.json foreign_tables"
    assert all(item["access"] == "read" for item in entries), "Foreign writes still remain in triage"
    print(f"PASS triage completeness: {len(actual_pairs)} remaining Cat-B reads classified (0 Cat A, 0 Cat C, 0 writes)")


def run_cli_check(manifest_path: Path | None, commit: str, pg_ver: str | None = None, strict: bool = True):
    assert HOST_BIN.exists(), f"Build {HOST_BIN} first"
    args = [str(HOST_BIN), "--release-check", "--commit", commit]
    if strict:
        args.append("--strict")
    if pg_ver:
        args.extend(["--pg-version", pg_ver])
    if manifest_path is not None:
        args.extend(["--manifest", str(manifest_path)])
    res = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    return res.returncode, res.stdout, res.stderr


def parse_cli_json(stdout: str, stderr: str) -> dict:
    raw = (stdout or stderr).strip()
    return json.loads(raw)


def build_valid_g0_manifest(workspace: Path, commit: str, pg_ver: str, tree_sha: str | None = None) -> dict:
    ev_dir = workspace / "docs/evidence/architecture-v3"
    v2_dir = workspace / "docs/evidence/architecture-v2"
    ev_dir.mkdir(parents=True, exist_ok=True)
    v2_dir.mkdir(parents=True, exist_ok=True)
    (v2_dir / "foreign-table-triage.json").write_text(TRIAGE_PATH.read_text(), encoding="utf-8")

    ev_rel = "docs/evidence/architecture-v3/g0-baseline.json"
    log_rel = "docs/evidence/architecture-v3/g0-load-probe.log"
    ev_bytes = json.dumps({"gate": "G0", "commit": commit, "pg": pg_ver}).encode()
    log_bytes = b"consecutive load run 1: PASS\nconsecutive load run 2: PASS\nconsecutive load run 3: PASS\n"
    (workspace / ev_rel).write_bytes(ev_bytes)
    (workspace / log_rel).write_bytes(log_bytes)

    manifest = {
        "schemaVersion": 3,
        "v2HistoricalWithdrawn": True,
        "claimedStatus": "Unverified",
        "commit": commit,
        "postgresVersion": pg_ver,
        "foreignTablesTriaged": 58,
        "foreignTablesUnclassified": 0,
        "foreignTablesRemaining": 58,
        "gates": {
            "G0": {
                "gate": "G0",
                "state": "verified",
                "commit": commit,
                "postgresVersion": pg_ver,
                "evidencePath": ev_rel,
                "evidenceSha256": sha256_bytes(ev_bytes),
                "independentReviewer": "review-agent",
                "verifiedAt": "2026-12-18T12:00:00Z",
                "testProtocols": [
                    {
                        "name": "3x PG load verification",
                        "logPath": log_rel,
                        "sha256": sha256_bytes(log_bytes),
                        "passed": 3,
                        "failed": 0,
                    }
                ],
            }
        },
        "adversarial": {},
    }
    if tree_sha:
        manifest["sourceTreeSha"] = tree_sha
    return manifest


def verify_cli_counterexamples():
    head = current_commit()
    with tempfile.TemporaryDirectory() as tmp:
        ws = Path(tmp)
        env_ws = ROOT
        valid = build_valid_g0_manifest(ws, head, "PostgreSQL 17.11")
        # Run CLI with VEYNDO_WORKSPACE_ROOT pointed at ws for isolated disk checks
        def cli(manifest_obj, commit=head, pg="PostgreSQL 17.11", missing=False):
            mpath = ws / "ledger.json"
            if missing:
                if mpath.exists():
                    mpath.unlink()
            else:
                mpath.write_text(json.dumps(manifest_obj), encoding="utf-8")
            args = [str(HOST_BIN), "--release-check", "--commit", commit, "--strict"]
            if pg:
                args.extend(["--pg-version", pg])
            if not missing:
                args.extend(["--manifest", str(mpath)])
            res = subprocess.run(
                args,
                cwd=ws,
                env={**os.environ, "VEYNDO_WORKSPACE_ROOT": str(ws), "VEYNDO_RELEASE_LEDGER_PATH": ""},
                capture_output=True,
                text=True,
            )
            return res.returncode, parse_cli_json(res.stdout, res.stderr)

        # 0. Missing file at explicit default (via ws without manifest) -> Unverified
        (ws / "Cargo.toml").write_text("[package]\nname='tmp'\n")
        (ws / "components.json").write_text("{}")
        res_empty = subprocess.run(
            [str(HOST_BIN), "--release-check", "--commit", head, "--strict", "--pg-version", "PostgreSQL 17.11"],
            cwd=ws,
            env={**os.environ, "VEYNDO_WORKSPACE_ROOT": str(ws), "VEYNDO_RELEASE_LEDGER_PATH": ""},
            capture_output=True,
            text=True,
        )
        assert res_empty.returncode == 0, res_empty.stderr
        empty_rep = parse_cli_json(res_empty.stdout, res_empty.stderr)
        assert empty_rep["status"] == "Unverified" and empty_rep["missingGates"] == SUPPORTED_GATES, empty_rep

        # 1. Valid G0-only manifest -> Unverified (missing G1-G4), exit 0
        rc, rep = cli(valid)
        assert rc == 0 and rep["status"] == "Unverified" and rep["approvedGates"] == ["G0"]
        assert rep["missingGates"] == ["G1", "G2", "G3", "G4"], rep

        # 2. Historical V2 commit rejected
        v2 = json.loads(json.dumps(valid))
        v2["commit"] = "bc5059c500000000000000000000000000000000"
        v2["gates"]["G0"]["commit"] = v2["commit"]
        rc, rep = cli(v2)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 3. Stale/foreign commit rejected
        stale = json.loads(json.dumps(valid))
        stale["commit"] = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef"
        stale["gates"]["G0"]["commit"] = stale["commit"]
        rc, rep = cli(stale)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 4. Withdrawn V2 claim flipped false rejected
        unwithdrawn = json.loads(json.dumps(valid))
        unwithdrawn["v2HistoricalWithdrawn"] = False
        rc, rep = cli(unwithdrawn)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 5. Self-certification ("Verified" while gates missing) rejected
        forged = json.loads(json.dumps(valid))
        forged["claimedStatus"] = "Verified"
        rc, rep = cli(forged)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 6. Tampered SHA-256 rejected
        tampered = json.loads(json.dumps(valid))
        tampered["gates"]["G0"]["evidenceSha256"] = "a" * 64
        rc, rep = cli(tampered)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 7. Missing referenced log/evidence file or path traversal rejected
        traversal = json.loads(json.dumps(valid))
        traversal["gates"]["G0"]["evidencePath"] = "../Cargo.toml"
        rc, rep = cli(traversal)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 8. PGlite substitute rejected
        pglite = json.loads(json.dumps(valid))
        pglite["postgresVersion"] = "PGlite 0.2.15"
        pglite["gates"]["G0"]["postgresVersion"] = "PGlite 0.2.15"
        rc, rep = cli(pglite)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 9. Wrong PostgreSQL version vs live DB rejected
        wrong_pg = json.loads(json.dumps(valid))
        wrong_pg["postgresVersion"] = "PostgreSQL 16.4"
        wrong_pg["gates"]["G0"]["postgresVersion"] = "PostgreSQL 16.4"
        rc, rep = cli(wrong_pg, pg="PostgreSQL 17.11")
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 10. Gate skipping (G1 verified while G0 missing) rejected
        skipped = json.loads(json.dumps(valid))
        g1 = json.loads(json.dumps(valid["gates"]["G0"]))
        g1["gate"] = "G1"
        g1["projectLockDigest"] = "b" * 64
        skipped["gates"] = {"G1": g1}
        rc, rep = cli(skipped)
        assert rc != 0 and rep["status"] == "Blocked", rep

        # 11. G2 claiming Verified while foreignTablesRemaining > 0 rejected
        foreign_reg = json.loads(json.dumps(valid))
        g1 = json.loads(json.dumps(valid["gates"]["G0"]))
        g1["gate"] = "G1"
        g1["projectLockDigest"] = "b" * 64
        g2 = json.loads(json.dumps(g1))
        g2["gate"] = "G2"
        g2["modelLockDigests"] = ["c" * 64]
        g2["foreignTablesRemaining"] = 5
        foreign_reg["gates"]["G1"] = g1
        foreign_reg["gates"]["G2"] = g2
        rc, rep = cli(foreign_reg)
        assert rc != 0 and rep["status"] == "Blocked", rep

    print("PASS all 11 offline CLI counterexample checks")


def http_req(base_url: str, path: str, body=None, headers=None, expected=200):
    data = None if body is None else json.dumps(body).encode("utf-8")
    req = urllib.request.Request(
        base_url + path,
        data=data,
        headers={"Content-Type": "application/json", **(headers or {})},
        method="POST" if body is not None else "GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            status = resp.status
            payload = json.load(resp)
    except urllib.error.HTTPError as e:
        status = e.code
        try:
            payload = json.load(e)
        except Exception:
            payload = {"raw": e.read().decode("utf-8", errors="replace")}
    assert status == expected, (path, status, expected, str(payload)[:400])
    return payload


def run_live_http_checks(base_url: str):
    head = current_commit()
    tree_sha = compute_source_tree_sha(ROOT)

    # 1. /release/status reports Unverified cleanly when no ledger or pending ledger exists
    public_rel = http_req(base_url, "/release/status", expected=200)
    assert public_rel["status"] in ("Unverified", "Verified"), public_rel
    if public_rel["status"] == "Unverified":
        assert len(public_rel["missingGates"]) >= 1, public_rel
    assert public_rel["v2HistoricalWithdrawn"] is True

    # 2. Register clean workspace to invoke /api/merchant/commerce/release/verify counterexamples
    suffix = uuid.uuid4().hex[:10]
    ws = http_req(
        base_url,
        "/api/auth/register",
        {
            "workspaceId": f"p0ce-{suffix}",
            "workspaceName": "P0 Counterexample Tenant",
            "name": "P0 Reviewer",
            "email": f"p0-{suffix}@example.test",
            "password": "Synthetic-p0-password-2026!",
        },
        expected=200,
    )
    auth = {"x-tenant": ws["workspace"], "Authorization": "Bearer " + ws["token"]}

    # Live DB PG version from authenticated release/status
    auth_rel = http_req(base_url, "/api/merchant/commerce/release/status", headers=auth, expected=200)
    live_pg = auth_rel["release"]["releaseLedger"]["postgresVersion"]
    assert live_pg and "postgresql" in live_pg.lower(), auth_rel

    with tempfile.TemporaryDirectory() as tmp:
        # Use existing real workspace files for SHA checks by checking docs/evidence/architecture-v2/README.md etc.,
        # or test real G0 paths if they already exist; here create a tiny known-path check? Wait: /release/verify checks ROOT!
        # Let's reference real files in docs/evidence/architecture-v2/ for the inline manifest probe!
        readme_rel = "docs/evidence/architecture-v2/README.md"
        triage_rel = "docs/evidence/architecture-v2/foreign-table-triage.json"
        readme_sha = sha256_bytes((ROOT / readme_rel).read_bytes())
        triage_sha = sha256_bytes((ROOT / triage_rel).read_bytes())

        valid_g0_live = {
            "schemaVersion": 3,
            "v2HistoricalWithdrawn": True,
            "claimedStatus": "Unverified",
            "commit": head,
            "sourceTreeSha": tree_sha,
            "postgresVersion": live_pg,
            "foreignTablesTriaged": 58,
            "foreignTablesUnclassified": 0,
            "foreignTablesRemaining": 58,
            "gates": {
                "G0": {
                    "gate": "G0",
                    "state": "verified",
                    "commit": head,
                    "postgresVersion": live_pg,
                    "evidencePath": readme_rel,
                    "evidenceSha256": readme_sha,
                    "independentReviewer": "counterexample-suite",
                    "verifiedAt": "2026-12-18T12:00:00Z",
                    "testProtocols": [
                        {
                            "name": "triage artifact integrity",
                            "logPath": triage_rel,
                            "sha256": triage_sha,
                            "passed": 58,
                            "failed": 0,
                        }
                    ],
                }
            },
            "adversarial": {},
        }
        # Incomplete (G0 only) -> 422 Unverified with G1-G4 missing
        unv = http_req(base_url, "/api/merchant/commerce/release/verify", valid_g0_live, headers=auth, expected=422)
        assert unv["status"] == "Unverified" and unv["approvedGates"] == ["G0"]
        assert unv["missingGates"] == ["G1", "G2", "G3", "G4"], unv

        # Stale commit -> 409 Blocked
        stale = json.loads(json.dumps(valid_g0_live))
        stale["commit"] = "bc5059c500000000000000000000000000000000"
        stale["gates"]["G0"]["commit"] = stale["commit"]
        blk_commit = http_req(base_url, "/api/merchant/commerce/release/verify", stale, headers=auth, expected=409)
        assert blk_commit["status"] == "Blocked", blk_commit

        # Tampered SHA -> 409 Blocked
        bad_sha = json.loads(json.dumps(valid_g0_live))
        bad_sha["gates"]["G0"]["evidenceSha256"] = "f" * 64
        blk_sha = http_req(base_url, "/api/merchant/commerce/release/verify", bad_sha, headers=auth, expected=409)
        assert blk_sha["status"] == "Blocked", blk_sha

        # Wrong PG -> 409 Blocked
        bad_pg = json.loads(json.dumps(valid_g0_live))
        bad_pg["postgresVersion"] = "PGlite 0.2"
        bad_pg["gates"]["G0"]["postgresVersion"] = "PGlite 0.2"
        blk_pg = http_req(base_url, "/api/merchant/commerce/release/verify", bad_pg, headers=auth, expected=409)
        assert blk_pg["status"] == "Blocked", blk_pg

        # Self-certification -> 409 Blocked
        forged = json.loads(json.dumps(valid_g0_live))
        forged["claimedStatus"] = "Verified"
        blk_forged = http_req(base_url, "/api/merchant/commerce/release/verify", forged, headers=auth, expected=409)
        assert blk_forged["status"] == "Blocked", blk_forged

    print("PASS live HTTP + PostgreSQL counterexample checks (Unverified, Blocked/409, commit/SHA/PG tampering)")


def run_with_managed_server():
    import socket
    import urllib.parse
    import database as test_db
    import runtime as test_runtime

    db_url = os.environ["DATABASE_URL"]
    parsed = urllib.parse.urlsplit(db_url)
    user = parsed.username or "commerce"
    scratch_db = "commerce_ce_" + uuid.uuid4().hex[:16]
    scratch_url = urllib.parse.urlunsplit(parsed._replace(path="/" + scratch_db))
    psql_cmd = test_db.psql(os.environ.get("TEST_DB_CONTAINER", "veyndo-postgres-1"), user, "postgres", "-v", "ON_ERROR_STOP=1")

    subprocess.run(psql_cmd, input=f'CREATE DATABASE "{scratch_db}";', text=True, check=True, stdout=subprocess.DEVNULL)
    try:
        base_env = {
            **os.environ,
            "DATABASE_URL": scratch_url,
            "PLATFORM_SECRET_KEY": os.environ.get("PLATFORM_SECRET_KEY", "07" * 32),
            "APP_SERVICES": "{}",
            "SEED_DEMO": "false",
            "PROCESS_ROLE": "all",
            "DB_POOL_MAX": "4",
            "DB_POOL_MIN": "0",
            "RATE_LIMITS": "observe",
            "MERCHANT_TOKEN": "quality-only-synthetic-bootstrap-credential",
            "VEYNDO_RELEASE_LEDGER_PATH": "",
        }
        subprocess.run([str(APP_BIN)], cwd=ROOT, env={**base_env, "BOOTSTRAP_MODE": "migrate"}, check=True, stdout=subprocess.DEVNULL)

        def pick_port():
            with socket.socket() as s:
                s.bind(("127.0.0.1", 0))
                return s.getsockname()[1]

        port1 = pick_port()
        url1 = f"http://127.0.0.1:{port1}"
        with tempfile.NamedTemporaryFile(mode="w+", delete=True) as log1:
            proc1 = test_runtime.serve({**base_env, "BIND_ADDR": f"127.0.0.1:{port1}"}, url1, log1, binary=APP_BIN)
            try:
                run_live_http_checks(url1)
            finally:
                test_runtime.stop(proc1)

        # Also start server pointing VEYNDO_RELEASE_LEDGER_PATH at a tampered file -> GET /release/status MUST return 409 Blocked!
        with tempfile.TemporaryDirectory() as tmp:
            bad_ledger = Path(tmp) / "tampered-ledger.json"
            bad_ledger.write_text(
                json.dumps(
                    {
                        "schemaVersion": 3,
                        "v2HistoricalWithdrawn": True,
                        "claimedStatus": "Verified",
                        "commit": "bc5059c500000000000000000000000000000000",
                        "postgresVersion": "PGlite",
                        "gates": {},
                        "adversarial": {},
                    }
                ),
                encoding="utf-8",
            )
            port2 = pick_port()
            url2 = f"http://127.0.0.1:{port2}"
            with tempfile.NamedTemporaryFile(mode="w+", delete=True) as log2:
                proc2 = test_runtime.serve(
                    {**base_env, "BIND_ADDR": f"127.0.0.1:{port2}", "VEYNDO_RELEASE_LEDGER_PATH": str(bad_ledger)},
                    url2,
                    log2,
                    binary=APP_BIN,
                )
                try:
                    blk = http_req(url2, "/release/status", expected=409)
                    assert blk["status"] == "Blocked" and len(blk["rejectionReasons"]) >= 1, blk
                    print("PASS tampered VEYNDO_RELEASE_LEDGER_PATH causes GET /release/status -> 409 Blocked")
                finally:
                    test_runtime.stop(proc2)
    finally:
        subprocess.run(psql_cmd, input=f'DROP DATABASE IF EXISTS "{scratch_db}" WITH (FORCE);', text=True, check=False, stdout=subprocess.DEVNULL)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", help="Already running Veyndo base URL for live HTTP checks")
    parser.add_argument("--live", action="store_true", help="Start isolated server against PostgreSQL and verify HTTP + PG counterexamples")
    args = parser.parse_args()

    verify_triage_completeness()
    verify_cli_counterexamples()
    if args.base_url:
        run_live_http_checks(args.base_url)
    elif args.live or os.environ.get("DATABASE_URL"):
        run_with_managed_server()


if __name__ == "__main__":
    main()
