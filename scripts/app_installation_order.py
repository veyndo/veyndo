#!/usr/bin/env python3
"""Installations beside everything that locks the same shop and package: one forced interleaving of an upgrade, an event delivery and a key
change, then parallel installs, upgrades, private installs and releases. Nothing answers 500 and PostgreSQL resolves no deadlock."""
import concurrent.futures, contextlib, copy, json, os, socket, subprocess, threading, time, urllib.error, urllib.request, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from testing.app_approval import consent, pin
from testing.database import psql, target
from testing.runtime import ROOT, serve, stop

suffix = uuid.uuid4().hex[:10]
delivered = []


class Service(BaseHTTPRequestHandler):
    def do_POST(self):
        delivered.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(b'{"ok":true}')

    def log_message(self, *_):
        pass


def sql(statement):
    done = subprocess.run(psql(*target(), '-qAt', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True, capture_output=True)
    assert done.returncode == 0, done.stderr
    return done.stdout.strip()


def until(predicate, what, seconds=15):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(.05)
    raise AssertionError(what)


def deadlocks():
    # A backend reports its counters after its transaction; one second covers the reporting interval.
    time.sleep(1.2)
    return int(sql('SELECT pg_stat_force_next_flush(); SELECT deadlocks FROM pg_stat_database WHERE datname=current_database()').splitlines()[-1])


def waits(query):
    """Whether a server connection waits for a lock in a statement with this text."""
    return sql(f"SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '{query}'") != '0'


@contextlib.contextmanager
def held(statement):
    """Another transaction that ran `statement` and stays open."""
    session = subprocess.Popen(psql(*target(), '-qAt', '-v', 'ON_ERROR_STOP=1'), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    session.stdin.write(f"BEGIN; {statement}; SELECT 'held';\n")
    session.stdin.flush()
    assert session.stdout.readline().strip() == 'held'
    try:
        yield
    finally:
        session.stdin.write('ROLLBACK;\n')
        session.stdin.close()
        session.wait(10)


fixture = ThreadingHTTPServer(('127.0.0.1', 0), Service)
threading.Thread(target=fixture.serve_forever, daemon=True).start()
source = json.loads((ROOT / 'extensions/apps/assistant-examples/integration.json').read_text())
source.update(events=['order.placed'], permissions=['data.read', 'data.write', 'admin.slot', 'service.call', 'events:order.placed'])
APPS = [f'locked_{n}' for n in range(5)]
VERSIONS = ['1.0.0', '1.1.0', '1.2.0', '1.3.0']
url, services = f'http://127.0.0.1:{fixture.server_port}', {}


def package(app, version):
    return {**copy.deepcopy(source), 'id': app, 'version': version}


for app in APPS:
    services[app] = {'url': url, 'token': 'fixture-event-token'}
    for version in VERSIONS:
        pin(services, app, package(app, version))
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    base = f'http://127.0.0.1:{probe.getsockname()[1]}'
env = {**os.environ, 'APP_SERVICES': json.dumps(services), 'TENANT_CONCURRENCY': '32', 'PROCESS_ROLE': 'all', 'BOOTSTRAP_MODE': 'serve',
       'DB_POOL_MAX': '16', 'BASE_URL': base, 'BIND_ADDR': base.removeprefix('http://')}
(ROOT / 'artifacts').mkdir(exist_ok=True)
log = (ROOT / 'artifacts/app-installation-order.log').open('w')
server = None


def call(path, body=None, h=None, status=(200,)):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(h or {})})
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            code, value = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        code, value = error.code, json.load(error)
    assert code in status, (path, code, status, value)
    return value


def shop(name):
    user = call('/api/auth/register', {'workspaceId': f'{name}-{suffix}', 'name': name, 'email': f'{name}-{suffix}@example.test',
                                       'password': 'Synthetic-locks-2026!'})
    return {'Authorization': 'Bearer ' + user['token'], 'x-tenant': user['workspace']}


approvals = {(app, version): consent({'manifest': package(app, version)}) for app in APPS for version in VERSIONS}
install = lambda h, app, version, status=(200,): call('/api/apps', approvals[app, version], h, status)
# A new key for other software locks the shop row, as every membership and lifecycle change does.
new_key = lambda h, name: call('/api/workspace/integrations', {'name': name, 'permissions': ['apps.read'], 'expiresInDays': 1}, h)


def event(h, app):
    """A committed order event with its due delivery, as the outbox worker leaves it."""
    data = json.dumps({'orderId': str(uuid.uuid4()), 'totalMinor': 1500, 'currency': 'EUR'})
    return sql(f"WITH added AS (INSERT INTO outbox(tenant,kind,data) VALUES('{h['x-tenant']}','order.placed','{data}') RETURNING id) "
               f"INSERT INTO app_deliveries(tenant,app,event_id) SELECT '{h['x-tenant']}','{app}',id FROM added RETURNING event_id")


def forced():
    """The upgrade holds its package while the delivery holds the shop row and waits for that package."""
    h, app = shop('forced'), APPS[0]
    install(h, app, '1.0.0')
    before = deadlocks()
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        # The version row of the upgrade is taken by an open transaction, so the upgrade stops after it changed its package.
        with held(f"INSERT INTO app_versions(tenant,app,version,digest,manifest) VALUES('{h['x-tenant']}','{app}','1.1.0','held','{{}}')"):
            upgrade = pool.submit(install, h, app, '1.1.0')
            until(lambda: waits('INSERT INTO app_versions%'), 'the upgrade never reached its version row')
            number = event(h, app)
            until(lambda: waits('SELECT manifest FROM app_packages%FOR SHARE'), 'the delivery never waited for the package')
            key = pool.submit(new_key, h, 'During the upgrade')
            until(lambda: waits('SELECT id FROM tenants%'), 'the key change never waited for the shop')
        assert upgrade.result(30)['version'] == '1.1.0' and key.result(30)['key']
    until(lambda: sql(f"SELECT state FROM app_deliveries WHERE event_id={number} AND app='{app}'") == 'delivered', 'the delivery was lost')
    assert deadlocks() == before, 'PostgreSQL had to resolve a deadlock'
    print('PASS an upgrade, the delivery that waits for it and a key change of the same shop all finish', flush=True)


def parallel():
    """Installs and upgrades of several apps in two shops and a private environment, beside deliveries, key changes and releases."""
    shops = [shop('left'), shop('right')]
    stage = call('/api/environments', {'name': 'Parallel'}, shops[0])['id']
    private = {**shops[0], 'x-tenant': stage}
    before, started = deadlocks(), time.monotonic()

    def release(app):
        """Publishes the private app; a selection that changed meanwhile is refused, never broken."""
        diff = call(f'/api/environments/{stage}/diff', h=shops[0])['changes']
        chosen = [{'key': c['key'], 'digest': c['digest']} for c in diff if c['key'] == 'app:' + app]
        if chosen:
            call(f'/api/environments/{stage}/release', {'approve': True, 'selections': chosen}, shops[0], (200, 409))

    count = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
        for version in VERSIONS:
            work = []
            for n, app in enumerate(APPS):
                for h in (*shops, private):
                    # The live shop may already run what a release brought; an older version is then refused.
                    work.append(pool.submit(install, h, app, version, (200, 409)))
                    if version != VERSIONS[0] and h is not private:
                        work.append(pool.submit(event, h, app))
                    if n % 2 == 0:
                        work.append(pool.submit(new_key, h if h is not private else shops[0], f'{app} {version} {n}'))
                work.append(pool.submit(release, app))
            for job in work:
                job.result(120)
                count += 1
    assert deadlocks() == before, 'PostgreSQL had to resolve a deadlock'
    for h in (shops[1], private):
        installed = {p['id']: p['version'] for p in call('/api/apps', h=h)['packages'] if p['id'] in APPS}
        assert installed == {app: VERSIONS[-1] for app in APPS}, installed
    until(lambda: sql(f"SELECT count(*) FROM app_deliveries WHERE tenant='{shops[1]['x-tenant']}' AND state<>'delivered'") == '0', 'a delivery was lost', 60)
    print(f'PASS {count} parallel installs, upgrades, deliveries, key changes and releases in {time.monotonic() - started:.1f}s without a deadlock', flush=True)


try:
    server = serve(env, base, log)
    forced()
    parallel()
finally:
    if server:
        stop(server)
    log.close()
    fixture.shutdown()
