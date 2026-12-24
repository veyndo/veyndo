#!/usr/bin/env python3
"""Query plan regression guard: the plans of the hot-path queries on dataset M must keep their shape.

The suite creates its own database in the selected PostgreSQL container, lets the prebuilt server
migrate it, places one real order through the storefront API and loads dataset M
(`scripts/testing/query_plans_dataset.sql`). It then enables PostgreSQL's `auto_explain` (JSON, no
ANALYZE) for that database only, restarts the server and sends the hot-path requests of the R1 SLO
table plus the Studio product, category, order, customer and business record lists. Every plan PostgreSQL chose for the
real statements is read back from the container log, so the guard checks the queries the code runs,
not copies of them.

It fails when
* a plan reads a large table with a sequential scan (unless the snapshot allows it with a reason),
* a snapshotted query's plan shape (node types, tables, indexes in pre-order) differs from the
  snapshot by more than the threshold (similarity below `SHAPE_THRESHOLD`; statements cheaper than
  `SHAPE_COST_FLOOR` are only reported),
* a statement of a record list with a model filter takes longer than `RECORD_BUDGET_MS` at its best of
  `RECORD_ROUNDS` runs, or
* fewer than `MINIMUM_CAPTURED` snapshotted queries were seen at all (the capture broke).
Smaller shape changes, new and missing queries are reported. `--write` records the 40 most
expensive queries (by planner cost) as the new snapshot `scripts/testing/query-plans.json`.
Plans are keyed by workload and normalized statement. To make them repeatable, M's statistics are
taken from every row (statistics target 1000) and the database forces custom plans; generic plans
of prepared statements, which production may switch to after five executions, are not covered.
Plans are estimates from table statistics: a deliberate data-model change re-records the snapshot.
"""
import argparse
import difflib
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from testing.database import psql  # noqa: E402
from testing.runtime import ROOT, artifact_path, require_fresh_binary, serve, stop  # noqa: E402

SNAPSHOT = ROOT / 'scripts/testing/query-plans.json'
DATASET = ROOT / 'scripts/testing/query_plans_dataset.sql'
TOP = 40
SHAPE_THRESHOLD = 0.75
# Below this planner cost a statement is a lookup on a tiny table whose index choice flips on cost
# ties; its shape changes are reported, not failed.
SHAPE_COST_FLOOR = 20
MINIMUM_CAPTURED = 20
# A table is large when dataset M gives it at least this many rows (planner estimate, after ANALYZE):
# a sequential scan of it grows with the shop. Empty or small tables may be scanned.
LARGE_ROWS = 5000
LARGE = set()
TENANT = 'plans-m'
# The lists of a business model's records, 50,000 of each kind. Each statement of a list with a model filter answers
# within the budget; its best of `RECORD_ROUNDS` runs counts, so another program on the machine does not decide.
RECORDS = 'studio.records.'
RECORD_KINDS = [('rentals', 'tool-rental'), ('reservations', 'tool-rental'), ('splits', 'tool-rental'), ('entitlements', 'music'), ('usage', 'music')]
RECORD_BUDGET_MS = 100
RECORD_ROUNDS = 5


def workloads():
    """(label, method, path, body, audience) of the requests whose statements are explained."""
    s, m = 'store', 'studio'
    return [
        ('store.list', 'POST', '/store-api/product', {}, s),
        ('store.list.page', 'POST', '/store-api/product', {'after': 'p010000'}, s),
        ('store.list.category', 'POST', '/store-api/product', {'categoryId': 'c2-3-4'}, s),
        ('store.list.leaf', 'POST', '/store-api/product', {'categoryId': 'c4-3-4-5-1'}, s),
        ('store.detail', 'GET', '/store-api/product/p007123', None, s),
        ('store.search.common', 'POST', '/store-api/product', {'search': 'walnut'}, s),
        ('store.search.rare', 'POST', '/store-api/product', {'search': 'Spiegel 7499'}, s),
        ('store.navigation', 'GET', '/store-api/navigation', None, s),
        ('store.navigation.level', 'GET', '/store-api/navigation?parentId=c2-3-4', None, s),
        ('store.navigation.crumb', 'GET', '/store-api/navigation?categoryId=c4-3-4-5-1', None, s),
        ('studio.products', 'GET', '/api/merchant/products?limit=50', None, m),
        ('studio.products.search', 'GET', '/api/merchant/products?limit=50&search=walnut', None, m),
        ('studio.products.category', 'GET', '/api/merchant/products?limit=50&categoryId=c4-3-4-5-1', None, m),
        ('studio.categories.level', 'GET', '/api/merchant/categories?parentId=c2-3-4&limit=100', None, m),
        ('studio.categories.search', 'GET', '/api/merchant/categories?search=blatt%203.4&limit=50', None, m),
        ('studio.categories.path', 'GET', '/api/merchant/categories?pathOf=c4-3-4-5-1', None, m),
        ('studio.orders', 'GET', '/api/merchant/orders?limit=50', None, m),
        ('studio.orders.search', 'GET', '/api/merchant/orders?limit=50&query=buyer4711', None, m),
        ('studio.orders.state', 'GET', '/api/merchant/orders?limit=50&state=cancelled', None, m),
        ('studio.customers', 'GET', '/api/merchant/customers?limit=50', None, m),
        ('studio.customers.search', 'GET', '/api/merchant/customers?limit=50&query=last97', None, m),
        ('studio.overview', 'GET', '/api/merchant/overview', None, m),
        *((f'{RECORDS}{kind}', 'GET', f'/api/merchant/commerce/records/{kind}?limit=50&model={model}', None, m) for kind, model in RECORD_KINDS),
        (f'{RECORDS}rentals.rare', 'GET', '/api/merchant/commerce/records/rentals?limit=50&model=bikes', None, m),
        (f'{RECORDS}rentals.attention', 'GET', '/api/merchant/commerce/records/rentals?limit=50&model=tool-rental&risk=overdue,needed,not_collected', None, m),
        (f'{RECORDS}rentals.end', 'GET', '/api/merchant/commerce/records/rentals?limit=50&model=tool-rental&sort=end&direction=asc', None, m),
    ]


def call(base, path, body=None, headers=None, method=None, expected=200):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})},
                                     method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=60) as r:
            status, value = r.status, json.load(r)
    except urllib.error.HTTPError as e:
        status, value = e.code, json.load(e)
    assert status == expected, (path, status, value)
    return value


def normalize(text):
    """Statement text without comments, literals and layout: the snapshot key."""
    text = re.sub(r'--[^\n]*', ' ', text)
    text = re.sub(r"'(?:[^']|'')*'", '?', text)
    text = re.sub(r'\b\d+\b', '?', text)
    return re.sub(r'\s+', ' ', text).strip()


def fingerprint(text):
    return hashlib.sha256(normalize(text).encode()).hexdigest()[:16]


def shape(plan):
    """Pre-order list of node type, relation and index; costs and row estimates are left out."""
    nodes = []

    def walk(node):
        label = node.get('Node Type', '?')
        for key in ('Join Type', 'Strategy', 'Relation Name', 'Index Name', 'Subplan Name', 'Parent Relationship'):
            if node.get(key) and key not in ('Parent Relationship',):
                label += ':' + str(node[key])
        nodes.append(label)
        for child in node.get('Plans', []):
            walk(child)
    walk(plan)
    return nodes


def seq_scans(plan):
    found = []

    def walk(node):
        if node.get('Node Type') == 'Seq Scan' and node.get('Relation Name') in LARGE:
            found.append(node['Relation Name'])
        for child in node.get('Plans', []):
            walk(child)
    walk(plan)
    return found


def captured(log_text):
    """auto_explain JSON entries of the log: {fingerprint: {query, plan, cost, ms}} (most expensive per query, longest run)."""
    plans = {}
    for match in re.finditer(r'duration: ([0-9.]+) ms\s+plan:\s*\n', log_text):
        start = log_text.find('{', match.end())
        depth, i = 0, start
        while i < len(log_text):
            ch = log_text[i]
            if ch == '"':
                i += 1
                while i < len(log_text) and log_text[i] != '"':
                    i += 2 if log_text[i] == '\\' else 1
            elif ch == '{':
                depth += 1
            elif ch == '}':
                depth -= 1
                if depth == 0:
                    break
            i += 1
        try:
            entry = json.loads(log_text[start:i + 1])
        except ValueError:
            continue
        query, plan = entry.get('Query Text', ''), entry.get('Plan', {})
        if not query or not plan:
            continue
        key = fingerprint(query)
        cost = float(plan.get('Total Cost', 0))
        took = max(float(match[1]), plans.get(key, {}).get('ms', 0))
        if key not in plans or cost > plans[key]['cost']:
            plans[key] = {'query': normalize(query)[:240], 'plan': plan, 'cost': cost}
        plans[key]['ms'] = took
    return plans


def over_budget(current):
    """The statements of the record lists that take longer than their budget."""
    return [f'{key}: {entry["ms"]:.0f} ms is over the budget of {RECORD_BUDGET_MS} ms: {entry["query"][:120]}'
            for key, entry in sorted(current.items()) if key.startswith(RECORDS) and entry['ms'] > RECORD_BUDGET_MS]


def compare(current, snapshot):
    """(failures, notes) of the current plans against the snapshot."""
    failures, notes = [], []
    allowed = snapshot.get('allowedSequentialScans', {})
    for key, entry in sorted(current.items()):
        scans = [t for t in seq_scans(entry['plan']) if t not in allowed.get(key, {}).get('tables', [])]
        if scans:
            failures.append(f'{key}: sequential scan of {", ".join(sorted(set(scans)))} in {entry["query"][:160]}')
    # An exception names one statement. Once that statement is written differently, its exception would hide the next scan.
    failures += [f'{key}: allowed to scan, but no longer executed; remove the exception' for key in sorted(allowed) if key not in current]
    seen = 0
    for key, recorded in snapshot.get('queries', {}).items():
        if key not in current:
            notes.append(f'{key}: not executed ({recorded["query"][:120]})')
            continue
        seen += 1
        now = shape(current[key]['plan'])
        ratio = difflib.SequenceMatcher(a=recorded['shape'], b=now).ratio()
        if ratio < SHAPE_THRESHOLD and recorded['cost'] >= SHAPE_COST_FLOOR:
            failures.append(f'{key}: plan shape similarity {ratio:.2f} < {SHAPE_THRESHOLD}: {recorded["shape"]} -> {now} ({recorded["query"][:120]})')
        elif now != recorded['shape']:
            notes.append(f'{key}: plan shape changed slightly ({ratio:.2f}): {recorded["shape"]} -> {now}')
    if snapshot.get('queries') and seen < min(MINIMUM_CAPTURED, len(snapshot['queries'])):
        failures.append(f'only {seen} of {len(snapshot["queries"])} snapshotted queries were captured')
    known = {key.rsplit(':', 1)[-1] for key in snapshot.get('queries', {})}
    floor = min((q['cost'] for q in snapshot.get('queries', {}).values()), default=0)
    for key in sorted(current):
        if key.rsplit(':', 1)[-1] not in known and current[key]['cost'] > floor:
            known.add(key.rsplit(':', 1)[-1])
            notes.append(f'{key}: new statement costlier than the snapshot (cost {current[key]["cost"]:.0f}): {current[key]["query"][:120]}')
    return failures, notes


def record(current, snapshot):
    """The most expensive distinct statements, each under the workload where it cost most."""
    top, statements = [], set()
    for key, entry in sorted(current.items(), key=lambda kv: (-kv[1]['cost'], kv[0])):
        statement = key.rsplit(':', 1)[-1]
        if statement not in statements and len(top) < TOP:
            statements.add(statement)
            top.append((key, entry))
    return {
        'about': 'Plan shapes of the 40 most expensive hot-path statements on dataset M; written by scripts/query_plans.py --write.',
        'threshold': SHAPE_THRESHOLD,
        'costFloor': SHAPE_COST_FLOOR,
        'allowedSequentialScans': snapshot.get('allowedSequentialScans', {}),
        'queries': {key: {'query': e['query'], 'cost': round(e['cost']), 'shape': shape(e['plan'])} for key, e in top},
    }


def self_test():
    """Negative controls for the parser and the comparison, without a database."""
    LARGE.add('products')
    plan = {'Node Type': 'Limit', 'Total Cost': 10, 'Plans': [{'Node Type': 'Index Scan', 'Relation Name': 'products', 'Index Name': 'products_pkey'}]}
    seq = {'Node Type': 'Limit', 'Total Cost': 99, 'Plans': [{'Node Type': 'Seq Scan', 'Relation Name': 'products'}]}
    log = ('2026-11-30 LOG:  duration: 0.1 ms  plan:\n' + json.dumps({'Query Text': "SELECT 1 FROM products WHERE id='a' -- x", 'Plan': plan}, indent=1)
           + '\n2026-11-30 LOG:  duration: 0.2 ms  plan:\n' + json.dumps({'Query Text': "SELECT 1 FROM products WHERE id='b'", 'Plan': plan}) + '\n')
    got = captured(log)
    assert len(got) == 1, got
    key = next(iter(got))
    assert got[key]['ms'] == 0.2, got
    assert not over_budget({RECORDS + 'usage:' + key: got[key], 'studio.orders:' + key: {**got[key], 'ms': 101.0}})
    assert over_budget({RECORDS + 'usage:' + key: {**got[key], 'ms': 101.0}})
    snap = record(got, {})
    assert compare(got, snap) == ([], []), compare(got, snap)
    snap['queries'][key]['cost'] = SHAPE_COST_FLOOR
    changed = {key: {**got[key], 'plan': seq}}
    failures, _ = compare(changed, snap)
    assert any('sequential scan of products' in f for f in failures), failures
    assert any('similarity' in f for f in failures), failures
    allowed = {**snap, 'allowedSequentialScans': {key: {'tables': ['products'], 'reason': 'test'}}}
    assert not any('sequential' in f for f in compare(changed, allowed)[0])
    assert any('remove the exception' in f for f in compare({}, allowed)[0])
    assert any('only 0 of 1' in f for f in compare({}, snap)[0])
    LARGE.clear()
    print('PASS query plan guard self-test')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true', help='record the current plans as the snapshot')
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    self_test()
    if args.self_test:
        return
    require_fresh_binary()
    container = os.environ['TEST_DB_CONTAINER']
    url = urllib.parse.urlsplit(os.environ['DATABASE_URL'])
    user = url.username or 'commerce'
    name = 'commerce_plans_' + uuid.uuid4().hex[:12]

    def sql(database, text, *options):
        return subprocess.run(psql(container, user, database, '-qAt', '-v', 'ON_ERROR_STOP=1', *options),
                              input=text, text=True, capture_output=True, check=True).stdout

    sql('postgres', f'CREATE DATABASE "{name}";')
    env = {**os.environ, 'DATABASE_URL': urllib.parse.urlunsplit(url._replace(path='/' + name)),
           'SEED_DEMO': 'true', 'PROCESS_ROLE': 'http', 'RUST_LOG': 'warn', 'TENANT_CONCURRENCY': '32'}
    port = 18000 + int(uuid.uuid4().int % 2000)
    env['BASE_URL'], env['BIND_ADDR'] = f'http://127.0.0.1:{port}', f'127.0.0.1:{port}'
    base = env['BASE_URL']
    log_path = artifact_path('query-plans/server.log')
    try:
        with log_path.open('w') as log:
            server = serve(env, base, log)
            try:
                owner = call(base, '/api/auth/register', {
                    'email': f'plans-{uuid.uuid4().hex[:8]}@example.test', 'name': 'Plan guard owner',
                    'password': uuid.uuid4().hex + '!Aa1', 'workspaceId': TENANT, 'workspaceName': 'Plan guard M'})
                # One real order through the storefront: dataset M clones it.
                shopper = {'x-tenant': TENANT}
                product = call(base, '/store-api/product', {'limit': 1}, shopper)['elements'][0]['id']
                cart = call(base, '/store-api/checkout/cart', {'session': uuid.uuid4().hex}, shopper)
                shopper['sw-context-token'] = cart['token']
                call(base, '/store-api/checkout/cart/line-item', {'items': [{'referencedId': product, 'quantity': 1}]}, shopper)
                call(base, '/store-api/checkout/order', {}, {**shopper, 'Idempotency-Key': uuid.uuid4().hex})
            finally:
                stop(server)
        started = time.monotonic()
        sql(name, DATASET.read_text(), '-v', f't={TENANT}')
        print(f'dataset M loaded in {time.monotonic() - started:.1f}s', flush=True)
        LARGE.update(sql(name, f"SELECT relname FROM pg_class WHERE relkind='r' AND relnamespace='public'::regnamespace AND reltuples>={LARGE_ROWS}").split())
        print('large tables:', ', '.join(sorted(LARGE)), flush=True)
        sql('postgres', f'''ALTER DATABASE "{name}" SET session_preload_libraries = 'auto_explain';
ALTER DATABASE "{name}" SET auto_explain.log_min_duration = 0;
ALTER DATABASE "{name}" SET auto_explain.log_format = 'json';
ALTER DATABASE "{name}" SET auto_explain.log_analyze = off;
ALTER DATABASE "{name}" SET auto_explain.log_nested_statements = off;
ALTER DATABASE "{name}" SET plan_cache_mode = 'force_custom_plan';''')
        current = {}
        with log_path.open('a') as log:
            server = serve(env, base, log)
            try:
                studio = {'x-tenant': TENANT, 'Authorization': 'Bearer ' + owner['token']}
                # Anonymous reads would otherwise come from the public response cache and run no SQL at all.
                store = {'x-tenant': TENANT, 'Cache-Control': 'no-cache'}
                # A warm-up round lets per-process caches settle, so each workload explains only its own reads.
                for label, method, path, body, audience in workloads():
                    call(base, path, body, studio if audience == 'studio' else store, method)
                for label, method, path, body, audience in workloads():
                    for _ in range(RECORD_ROUNDS if label.startswith(RECORDS) else 1):
                        since = subprocess.run(['docker', 'exec', container, 'date', '-u', '+%Y-%m-%dT%H:%M:%S.%NZ'],
                                               capture_output=True, text=True, check=True).stdout.strip()
                        call(base, path, body, studio if audience == 'studio' else store, method)
                        time.sleep(0.3)
                        logs = subprocess.run(['docker', 'logs', '--since', since, container], capture_output=True, text=True, check=True)
                        for key, entry in captured(logs.stdout + logs.stderr).items():
                            known = current.setdefault(label + ':' + key, entry)
                            known['ms'] = min(known['ms'], entry['ms'])
            finally:
                stop(server)
        report = artifact_path('query-plans/plans.json')
        report.write_text(json.dumps({k: {'query': v['query'], 'cost': v['cost'], 'ms': v['ms'], 'shape': shape(v['plan']), 'plan': v['plan']}
                                      for k, v in sorted(current.items(), key=lambda kv: -kv[1]['cost'])}, indent=1))
        print(f'captured {len(current)} distinct statements; full plans in {report}', flush=True)
        slowest = {}
        for key, entry in current.items():
            label = key.rsplit(':', 1)[0]
            if label.startswith(RECORDS):
                slowest[label] = max(slowest.get(label, 0), entry['ms'])
        for label, took in sorted(slowest.items()):
            print(f'{label}: slowest statement {took:.0f} ms of {RECORD_BUDGET_MS} ms', flush=True)
        snapshot = json.loads(SNAPSHOT.read_text()) if SNAPSHOT.exists() else {}
        if args.write:
            SNAPSHOT.write_text(json.dumps(record(current, snapshot), indent=1, ensure_ascii=False) + '\n')
            print(f'PASS wrote {SNAPSHOT.relative_to(ROOT)}')
            return
        failures, notes = compare(current, snapshot)
        assert len(slowest) == sum(label.startswith(RECORDS) for label, *_ in workloads()), slowest
        failures += over_budget(current)
        for note in notes:
            print('NOTE', note)
        if failures:
            for failure in failures:
                print('FAIL', failure)
            raise SystemExit(f'{len(failures)} query plan regressions (see {report}); a deliberate change: --write')
        print(f'PASS {len(snapshot.get("queries", {}))} snapshotted query plans keep their shape; no unallowed sequential scans of large tables; every record list with a model filter stays below {RECORD_BUDGET_MS} ms')
    finally:
        sql('postgres', f'DROP DATABASE IF EXISTS "{name}" WITH (FORCE);')


if __name__ == '__main__':
    main()
