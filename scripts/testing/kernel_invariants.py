#!/usr/bin/env python3
"""Independently reproducible Gate G1 verification suite against empty-host build and real PostgreSQL 17.11."""
import argparse
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]

EXPECTED_KERNEL_TABLES = sorted([
    "kernel_migrations",
    "kernel_principals",
    "kernel_mandates",
    "kernel_mandate_approvals",
    "kernel_mandate_spend",
    "kernel_resource_pools",
    "kernel_allocations",
    "kernel_evaluator_registry",
    "kernel_model_locks",
    "kernel_offers",
    "kernel_quotes",
    "kernel_agreements",
    "kernel_amendments",
    "kernel_obligations",
    "kernel_obligation_edges",
    "kernel_ledger_accounts",
    "kernel_ledger_transactions",
    "kernel_ledger_entries",
    "kernel_outbox_effects",
    "kernel_attestations",
    "kernel_meter_readings",
    "kernel_state_events",
])

FORBIDDEN_DOMAIN_CRATES = {
    "veyndo-catalog",
    "veyndo-checkout",
    "veyndo-orders",
    "veyndo-customers",
    "veyndo-marketing",
    "veyndo-shop",
    "veyndo-pricing",
    "veyndo-inventory",
    "veyndo-payments",
    "veyndo-shipping",
    "veyndo-b2b",
    "veyndo-pos",
    "veyndo-apps",
    "veyndo-cognition",
    "veyndo-automation",
    "veyndo-studio",
}


def run_cmd(cmd, *, env=None, capture=False, check=True):
    return subprocess.run(
        cmd,
        cwd=ROOT,
        env=env or os.environ.copy(),
        text=True,
        capture_output=capture,
        check=check,
    )


def pick_free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def http_json(method, url, payload=None):
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    headers = {"Content-Type": "application/json"} if data is not None else {}
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=5) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", errors="replace")
        try:
            body = json.loads(raw)
        except json.JSONDecodeError:
            body = raw
        return err.code, body


def verify_empty_dependency_tree():
    tree = run_cmd(
        ["cargo", "tree", "--offline", "--no-default-features", "--edges", "normal", "-p", "veyndo"],
        capture=True,
    ).stdout
    crates = set()
    for line in tree.splitlines():
        for tok in line.split():
            if tok.startswith("veyndo"):
                crates.add(tok.strip())
    leaked = sorted(crates & FORBIDDEN_DOMAIN_CRATES)
    assert not leaked, f"empty host linked forbidden domain crates: {leaked}"
    assert {"veyndo", "veyndo-host", "veyndo-kernel"} <= crates, crates
    return sorted(crates)


def create_temp_db(base_url):
    parsed = urllib.parse.urlsplit(base_url)
    db_name = f"veyndo_g1_{uuid.uuid4().hex[:12]}"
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


def verify_empty_host_http_and_tables(scratch_url):
    binary = ROOT / "target/debug/veyndo-kernel"
    env = {**os.environ, "DATABASE_URL": scratch_url}
    tables_out = run_cmd([str(binary), "--check-tables"], env=env, capture=True).stdout
    tables = sorted(json.loads(tables_out))
    assert tables == EXPECTED_KERNEL_TABLES, f"unexpected table inventory: {tables}"

    port = pick_free_port()
    srv_env = {**env, "KERNEL_BIND_ADDR": f"127.0.0.1:{port}"}
    proc = subprocess.Popen(
        [str(binary)],
        cwd=ROOT,
        env=srv_env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    try:
        base = f"http://127.0.0.1:{port}"
        health = None
        for _ in range(40):
            try:
                status, health = http_json("GET", f"{base}/health")
                if status == 200:
                    break
            except Exception:
                time.sleep(0.1)
        assert health and health.get("mode") == "ring0-empty-host", health
        assert sorted(health.get("tables", [])) == EXPECTED_KERNEL_TABLES, health

        # Shop / commerce routes MUST be 404 on empty kernel host
        for forbidden_path in ("/api/store/products", "/api/admin/products", "/api/v1/catalog/products"):
            code, _ = http_json("GET", f"{base}{forbidden_path}")
            assert code == 404, f"expected 404 on {forbidden_path}, got {code}"

        # Generic EIS InspectProjectLock execution over HTTP succeeds without shop modules
        exec_code, receipt = http_json(
            "POST",
            f"{base}/kernel/execute",
            {
                "scope": {"tenant": "empty-host-t1", "principalId": "p-1", "role": "operator"},
                "idempotencyKey": f"idem-{uuid.uuid4().hex}",
                "verb": {"verb": "inspect_project_lock"},
            },
        )
        assert exec_code == 200 and receipt.get("operation") == "inspect_project_lock", (exec_code, receipt)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
    return tables


def verify_replay_of_every_tenant(psql_bin, scratch_url):
    """The operator command rebuilds every tenant the suites wrote; the one a test edited by hand must fail."""
    binary = ROOT / "target/debug/veyndo-kernel"
    env = {**os.environ, "DATABASE_URL": scratch_url}
    query = "SELECT DISTINCT tenant FROM kernel_principals ORDER BY tenant"
    tenants = run_cmd([psql_bin, scratch_url, "-X", "-qAt", "-c", query], capture=True).stdout.split()
    assert len(tenants) >= 8, tenants
    differing = []
    for tenant in tenants:
        run = run_cmd([str(binary), "--replay", tenant], env=env, capture=True, check=False)
        report = json.loads(run.stdout)
        assert (run.returncode == 0) == report["matches"], (tenant, run.returncode, report)
        if not report["matches"]:
            differing.append((tenant, report["differences"]))
    assert len(differing) == 1 and differing[0][0].startswith("replay-"), differing
    absent = run_cmd([str(binary), "--replay", "no-such-tenant"], env=env, capture=True, check=False)
    assert absent.returncode == 1, "a replay that saw no row must not count as a match"
    return len(tenants)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json-out", help="Write structured Gate G1 check summary to file")
    args = parser.parse_args()

    base_url = os.environ.get(
        "DATABASE_URL",
        "postgres://commerce:ci-only-password@127.0.0.1:15487/commerce",
    )

    crates = verify_empty_dependency_tree()
    print(f"PASS empty_dependency_tree: {crates}")

    run_cmd(["cargo", "build", "--offline", "--no-default-features", "--bin", "veyndo-kernel"])
    print("PASS build: cargo build --offline --no-default-features --bin veyndo-kernel")

    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-kernel", "--test", "ledger_proptest"])
    print("PASS ledger_conservation_proptest: 10,000 proptest sequences passed")

    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-kernel", "--features", "wasm", "wasm::tests"])
    run_cmd(["cargo", "test", "--offline", "-p", "veyndo-host", "--features", "kernel", "registry::tests"])
    print("PASS wasm_and_rust_port_equivalence: bit-identical math, registry swap, and runaway fuel trap")

    db_name, scratch_url, pg_version, admin_url, psql_bin = create_temp_db(base_url)
    try:
        tables = verify_empty_host_http_and_tables(scratch_url)
        print(f"PASS empty_host_zero_commerce_tables: {len(tables)} kernel tables only, 0 shop tables/routes")

        pg_env = {**os.environ, "KERNEL_TEST_DATABASE_URL": scratch_url, "DATABASE_URL": scratch_url}
        run_cmd(
            [
                "cargo",
                "test",
                "--offline",
                "-p",
                "veyndo-kernel",
                "--features",
                "server",
                "--test",
                "pg_invariants",
                "--test",
                "pg_authority",
                "--test",
                "pg_state_history",
                "--",
                "--nocapture",
            ],
            env=pg_env,
        )
        print("PASS pg_invariants: 32-way last-allocation race, workerless TTL, RLS, triggers, A3 crash recovery")
        print("PASS pg_authority: one limit under parallel actions, delegated limits, single-use approvals by another person")
        print("PASS pg_state_history: replay from events, evidence modes, idempotent postings and closes, peak occupancy")
        tenants = verify_replay_of_every_tenant(psql_bin, scratch_url)
        print(f"PASS replay: {tenants} tenants rebuilt from their history; only the edited one differs")
    finally:
        drop_temp_db(psql_bin, admin_url, db_name)

    summary = {
        "gate": "G1",
        "postgresVersion": pg_version,
        "emptyHostCrates": crates,
        "kernelTables": EXPECTED_KERNEL_TABLES,
        "checks": {
            "empty_host_zero_commerce_tables": "passed",
            "ledger_conservation_proptest": "passed (10000 cases)",
            "concurrent_last_allocation_pg": "passed (32 clients: 1 ok, 31 conflict + workerless TTL)",
            "crash_after_external_dispatch_reconcile": "passed (A3 SIGABRT recovery + duplicate webhook)",
            "state_replay_from_history": "passed (every tenant of the suites, edited rows named)",
            "wasm_and_rust_port_equivalence": "passed (WIT bit-identical + fuel abort)",
        },
    }
    if args.json_out:
        out_path = Path(args.json_out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
