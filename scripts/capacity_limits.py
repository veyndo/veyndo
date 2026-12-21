#!/usr/bin/env python3
"""Real Rust replicas test per-shop/per-client rate limits and headers, fairness between two shops under load, and graceful shutdown under load behind a readiness-aware balancer."""
import concurrent.futures
import http.client
import http.server
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
import uuid

from testing.database import psql
from testing.runtime import ROOT, artifact_path, serve, stop

env = dict(os.environ)
env['PROCESS_ROLE'] = 'http'
env['RATE_LIMITS'] = 'enforce'
BOOTSTRAP = {'Authorization': 'Bearer ' + env['MERCHANT_TOKEN']}
checks = []


def check(message):
    checks.append(message)
    print('PASS', message, flush=True)


def sql(text):
    return subprocess.check_output(psql(env['TEST_DB_CONTAINER'], 'commerce', env['TEST_DATABASE'], '-qAt', '-v', 'ON_ERROR_STOP=1'),
                                   input="SELECT set_config('rac.system','on',false);\n" + text, text=True).strip().splitlines()[-1:] or ['']


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def call(base, path, body=None, headers=None, method=None):
    """Status, headers and JSON body; never raises for an HTTP status."""
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=30) as r:
            raw = r.read()
            return r.status, r.headers, json.loads(raw or b'null')
    except urllib.error.HTTPError as e:
        raw = e.read()
        try:
            value = json.loads(raw or b'null')
        except ValueError:
            value = raw.decode(errors='replace')
        return e.code, e.headers, value


def start(label, extra=None):
    current = {**env, **(extra or {})}
    current['BASE_URL'] = f'http://127.0.0.1:{port()}'
    current['BIND_ADDR'] = current['BASE_URL'][7:]
    path = artifact_path('capacity-' + label + '.log')
    log = path.open('w')
    return serve(current, current['BASE_URL'], log), log, current['BASE_URL'], path


def close(server):
    stop(server[0])
    server[1].close()


def set_limits(tenant, overrides, plan='standard'):
    document = json.dumps(overrides).replace("'", "''")
    sql(f"INSERT INTO tenant_rate_limits(tenant,plan,overrides,revision) VALUES('{tenant}','{plan}','{document}',2) "
        f"ON CONFLICT(tenant) DO UPDATE SET plan=excluded.plan,overrides=excluded.overrides,revision=tenant_rate_limits.revision+1;")


def budget_lease_ids():
    raw = sql("SELECT coalesce(string_agg(id, ',' ORDER BY id), '') FROM resource_leases WHERE tenant='__runtime' AND class='db-connections' AND expires_at>now();")[0]
    return {item for item in raw.split(',') if item}


def live_replicas():
    return int(sql("SELECT count(*) FROM resource_leases WHERE tenant='__runtime' AND class='http-replicas' AND expires_at>now();")[0])


def burst_then_limited(statuses, burst, rate, elapsed):
    """The burst passes, then 429; tokens refilled during slow requests may admit a few more."""
    refill = int(elapsed * rate) + 1
    admitted = sum(1 for status in statuses if status != 429)
    assert 429 in statuses and burst <= admitted <= burst + refill, (statuses, elapsed)
    assert all(status != 429 for status in statuses[:burst]), statuses


def timed(requests):
    began = time.monotonic()
    results = [request() for request in requests]
    return results, time.monotonic() - began


def listing(base, tenant, headers=None):
    return call(base, '/store-api/product', {}, {'x-tenant': tenant, **(headers or {})})


# 1. Enforcement and headers on the Store API, Admin API (per credential) and MCP.
# A replica of a previous suite on this database that stopped without releasing its lease
# expires within its 60 s heartbeat lease; wait for that instead of sharing the limits with it.
deadline = time.time() + 75
while live_replicas() and time.time() < deadline:
    time.sleep(1)
assert live_replicas() == 0, 'another replica is still registered; limits would be shared'
set_limits('workshop', {'store': {'rate': 0.1, 'burst': 6, 'clientRate': 0.1, 'clientBurst': 6}})
server = start('limits')
try:
    base = server[2]
    assert live_replicas() == 1
    results, elapsed = timed([lambda: listing(base, 'workshop')] * 12)
    burst_then_limited([r[0] for r in results], 6, 0.1, elapsed)
    allowed = [r for r in results if r[0] == 200]
    refused = [r for r in results if r[0] == 429]
    first = allowed[0][1]
    assert first['RateLimit-Limit'] == '6' and first['RateLimit-Remaining'] == '5', dict(first)
    assert first['RateLimit-Policy'] == '6;w=60;name="shop-store"', first['RateLimit-Policy']
    status, headers, body = refused[0]
    problem = body['errors'][0]
    assert problem['kind'] == 'rate_limited' and problem['retryable'] is True and problem['status'] == 429, body
    assert 'this shop' in problem['detail'], problem
    assert headers['RateLimit-Remaining'] == '0' and int(headers['Retry-After']) >= 1, dict(headers)
    other = listing(base, 'atelier')
    assert other[0] == 200 and other[1]['RateLimit-Limit'] == '400', (other[0], dict(other[1]))
    check('Store API: burst then 429 rate_limited problem with Retry-After and RateLimit-* headers; another shop unaffected')
    time.sleep(int(headers['Retry-After']) + 0.1)
    assert listing(base, 'workshop')[0] == 200
    check('the shop bucket refills after Retry-After')

    suffix = uuid.uuid4().hex[:8]
    workspace = f'rates-{suffix}'
    owner = call(base, '/api/auth/register', {'name': 'Rate operator', 'email': f'rates-{suffix}@example.test',
                                              'password': 'Synthetic-rates-2026!', 'workspaceId': workspace, 'workspaceName': 'Rates'})
    assert owner[0] == 200, owner
    operator = {'Authorization': 'Bearer ' + owner[2]['token']}
    session = {**operator, 'x-tenant': workspace}
    key = call(base, '/api/workspace/integrations', {'name': 'Rate limit probe', 'permissions': ['catalog.read'], 'expiresInDays': 1}, session)
    assert key[0] == 200, key
    set_limits(workspace, {'admin': {'rate': 50, 'burst': 100, 'clientRate': 0.1, 'clientBurst': 3},
                           'mcp': {'rate': 0.1, 'burst': 2, 'clientRate': 0.1, 'clientBurst': 2}})
    # The integration call above cached the default plan; this replica re-reads after 30 s.
    time.sleep(31)
    first_key = {'Authorization': 'Bearer ' + key[2]['key'], 'x-tenant': workspace}
    results, elapsed = timed([lambda: call(base, '/api/merchant/products', headers=first_key)] * 6)
    burst_then_limited([r[0] for r in results], 3, 0.1, elapsed)
    status, headers, body = call(base, '/api/merchant/products', headers=first_key)
    assert status == 429 and 'this client' in body['errors'][0]['detail'] and 'client-admin' in headers['RateLimit-Policy'], (status, body, dict(headers))
    status, headers, _ = call(base, '/api/merchant/products', headers=session)
    assert status == 200 and headers['RateLimit-Limit'], status
    check('Admin API: one API key is limited per credential while another credential of the same shop continues; stored changes apply within 30 s')

    mcp = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list', 'params': {}}
    results, elapsed = timed([lambda: call(base, '/mcp', mcp, session)] * 5)
    burst_then_limited([r[0] for r in results], 2, 0.1, elapsed)
    check('MCP: its own bucket refuses with 429 after the burst')

    assert call(base, '/api/platform/shops/workshop/rate-limits', headers=operator)[0] == 403
    subprocess.run([sys.executable, str(ROOT / 'scripts/platform_admin.py'), 'grant', '--email', f'rates-{suffix}@example.test',
                    '--container', env['TEST_DB_CONTAINER'], '--database', env['TEST_DATABASE']], check=True, stdout=subprocess.DEVNULL)
    status, _, current = call(base, '/api/platform/shops/workshop/rate-limits', headers=operator)
    assert status == 200 and current['plan'] == 'standard' and current['effective']['store']['rate'] == 0.1, current
    assert set(current['plans']) == {'starter', 'standard', 'growth', 'enterprise'}, current['plans']
    revision = current['revision']
    stale = call(base, '/api/platform/shops/workshop/rate-limits', {'plan': 'growth', 'overrides': {}, 'revision': revision - 1}, operator, 'PUT')
    assert stale[0] == 409, stale
    for bad in [{'plan': 'unlimited', 'revision': revision}, {'plan': 'growth', 'overrides': {'store': {'rate': 0}}, 'revision': revision},
                {'plan': 'growth', 'overrides': {'search': {'rate': 5}}, 'revision': revision}]:
        assert call(base, '/api/platform/shops/workshop/rate-limits', bad, operator, 'PUT')[0] == 400, bad
    status, _, saved = call(base, '/api/platform/shops/workshop/rate-limits',
                            {'plan': 'growth', 'overrides': {'mcp': {'rate': 60, 'burst': 120}}, 'revision': revision}, operator, 'PUT')
    assert status == 200 and saved['revision'] == revision + 1 and saved['effective']['store']['rate'] == 1000, saved
    assert saved['effective']['mcp']['rate'] == 60 and not saved['inheritsDefaultPlan'], saved
    audit = sql("SELECT data->>'plan' FROM platform_audit WHERE action='shop.rate_limits_changed' AND tenant='workshop' ORDER BY id DESC LIMIT 1;")
    assert audit == ['growth'], audit
    status, headers, _ = listing(base, 'workshop')
    assert status == 200 and headers['RateLimit-Limit'] == '2000', (status, dict(headers))
    check('operator API: plan + overrides with revision conflict, validation, audit and immediate effect on this replica')
finally:
    close(server)
assert live_replicas() == 0, 'a stopped replica must release its registration'
check('graceful stop releases the replica registration')

# 2. Fairness: one shop flooding its Store API cannot slow or refuse another shop.
set_limits('atelier', {'store': {'rate': 20, 'burst': 20, 'clientRate': 20, 'clientBurst': 20}})
set_limits('workshop', {})
server = start('fairness')
try:
    base = server[2]
    stop_at = time.monotonic() + 6
    noisy, quiet, latencies = [], [], []
    lock = threading.Lock()

    def flood():
        while time.monotonic() < stop_at:
            status = listing(base, 'atelier')[0]
            with lock:
                noisy.append(status)

    def steady():
        while time.monotonic() < stop_at:
            began = time.monotonic()
            status = listing(base, 'workshop')[0]
            with lock:
                quiet.append(status)
                latencies.append(time.monotonic() - began)
            time.sleep(0.05)

    with concurrent.futures.ThreadPoolExecutor(20) as pool:
        futures = [pool.submit(flood) for _ in range(16)] + [pool.submit(steady) for _ in range(4)]
        for future in futures:
            future.result()
    noisy_ok = noisy.count(200)
    assert set(noisy) <= {200, 429} and noisy.count(429) > noisy_ok, (noisy_ok, noisy.count(429), set(noisy))
    # 20 burst + 20/s over ~6 s, allowing for scheduling jitter.
    assert noisy_ok <= 20 + 20 * 7, noisy_ok
    assert quiet and set(quiet) == {200}, sorted(set(quiet))
    latencies.sort()
    p95 = latencies[int(len(latencies) * 0.95) - 1]
    assert p95 < 2.0, p95
    check(f'fairness: flooding shop admitted {noisy_ok}/{len(noisy)} (rest 429); the other shop got {len(quiet)}/{len(quiet)} 200, p95 {p95*1000:.0f} ms')
finally:
    close(server)


# 3. Graceful shutdown under load: two replicas behind a balancer that follows readiness.
class Balancer:
    def __init__(self, backends):
        self.backends = backends
        self.healthy = {b: True for b in backends}
        self.served = {b: 0 for b in backends}
        self.failures = []
        self.turn = 0
        self.lock = threading.Lock()
        self.running = True
        balancer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = 'HTTP/1.1'

            def log_message(self, *args):
                pass

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get('Content-Length') or 0))
                backend = balancer.pick()
                try:
                    target = http.client.HTTPConnection(backend.split('//')[1], timeout=30)
                    target.request('POST', self.path, body, {k: v for k, v in self.headers.items() if k.lower() != 'host'})
                    response = target.getresponse()
                    data = response.read()
                    status = response.status
                    target.close()
                    with balancer.lock:
                        balancer.served[backend] += 1
                except OSError as error:
                    with balancer.lock:
                        balancer.failures.append(f'{backend}: {error}')
                    status, data = 502, b'{}'
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        class Server(http.server.ThreadingHTTPServer):
            request_queue_size = 256
            daemon_threads = True

        self.server = Server(('127.0.0.1', port()), Handler)
        self.url = f'http://127.0.0.1:{self.server.server_address[1]}'
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        for backend in backends:
            threading.Thread(target=self.probe, args=(backend,), daemon=True).start()

    def probe(self, backend):
        while self.running:
            try:
                with urllib.request.urlopen(backend + '/health', timeout=1) as r:
                    ok = r.status == 200
            except (OSError, urllib.error.HTTPError):
                ok = False
            with self.lock:
                self.healthy[backend] = ok
            time.sleep(0.1)

    def pick(self):
        with self.lock:
            live = [b for b in self.backends if self.healthy[b]] or self.backends
            self.turn += 1
            return live[self.turn % len(live)]

    def close(self):
        self.running = False
        self.server.shutdown()


set_limits('workshop', {}, 'enterprise')
drain = {'SHUTDOWN_DRAIN_DELAY_MS': '1500', 'SHUTDOWN_TIMEOUT_SECS': '20', 'RATE_LIMITS': 'observe'}
baseline_leases = budget_lease_ids()
first = start('shutdown-first', drain)
first_leases = budget_lease_ids() - baseline_leases
second = start('shutdown-second', drain)
second_leases = budget_lease_ids() - baseline_leases - first_leases
balancer = Balancer([first[2], second[2]])
try:
    assert live_replicas() == 2
    assert len(first_leases) == 1 and len(second_leases) == 1, (first_leases, second_leases)
    stop_at = time.monotonic() + 7
    statuses = []
    lock = threading.Lock()

    def shopper():
        while time.monotonic() < stop_at:
            try:
                status = call(balancer.url, '/store-api/product', {}, {'x-tenant': 'workshop'})[0]
            except OSError as error:
                status = f'client error: {error}'
            with lock:
                statuses.append(status)

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        futures = [pool.submit(shopper) for _ in range(8)]
        time.sleep(2)
        before = balancer.served[first[2]]
        first[0].terminate()
        code = first[0].wait(timeout=40)
        for future in futures:
            future.result()
    log = first[3].read_text()
    assert code == 0, code
    for line in ('shutdown_draining delay_ms=1500', 'shutdown_requests_drained', 'shutdown_complete'):
        assert line in log, line
    assert before > 0 and balancer.served[second[2]] > 0, balancer.served
    assert not balancer.failures, balancer.failures[:5]
    assert statuses and set(statuses) == {200}, {s: statuses.count(s) for s in set(statuses)}
    assert live_replicas() == 1, 'the stopped replica released its registration'
    remaining_leases = budget_lease_ids()
    # Check the stopped replica's exact lease ID so unrelated expiring leases from earlier suites cannot flake.
    assert first_leases.isdisjoint(remaining_leases), (first_leases, remaining_leases)
    assert second_leases <= remaining_leases, (second_leases, remaining_leases)
    check(f'graceful shutdown under load: {len(statuses)} requests, 0 failed; SIGTERM replica drained and released its leases')
finally:
    balancer.close()
    first[1].close()
    if first[0].poll() is None:
        stop(first[0])
    close(second)
    sql("DELETE FROM tenant_rate_limits WHERE tenant IN ('workshop','atelier') OR tenant LIKE 'rates-%';")
print(f'PASS capacity limits ({len(checks)} checks)')
