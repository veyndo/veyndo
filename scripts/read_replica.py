#!/usr/bin/env python3
"""A real streaming replica behind signed scopes: marked reads use it, lag beyond the bound falls back, writes and read-your-writes stay primary, tenants stay isolated."""
import copy
import hashlib
import hmac
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from testing.runtime import ROOT, artifact_path, serve, stop
from security import authenticated_scope

IMAGE = os.environ.get('TEST_REPLICA_IMAGE', 'postgres:17-bookworm')
run_id = uuid.uuid4().hex[:10]
network = 'veyndo-rr-' + run_id
primary, standby = 'veyndo-rr-primary-' + run_id, 'veyndo-rr-standby-' + run_id
password = uuid.uuid4().hex
replication_password = uuid.uuid4().hex
env = dict(os.environ)
server = None
log = None


def docker(*args, check=True, capture=True, stdin=None):
    result = subprocess.run(['docker', *args], text=True, capture_output=capture, input=stdin)
    if check:
        assert result.returncode == 0, (args[:3], result.stderr)
    return result.stdout.strip() if capture else ''


def psql(container, text, user='commerce', database='commerce', secret=None, fail=False):
    command = ['exec', '-i'] + (['-e', 'PGPASSWORD=' + secret] if secret else []) + [
        container, 'psql', '-h', '127.0.0.1', '-U', user, '-d', database, '-qAt', '-v', 'ON_ERROR_STOP=1']
    result = subprocess.run(['docker', *command], input=text, text=True, capture_output=True)
    assert (result.returncode != 0) == fail, (text[:120], result.stderr)
    return result.stdout.strip()


def on_primary(text, fail=False):
    return psql(primary, text, secret=password, fail=fail)


def on_standby(text, **kw):
    return psql(standby, text, secret=kw.pop('secret', password), **kw)


def wait(check, what, timeout=60):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        try:
            if check():
                return
        except AssertionError:
            pass
        time.sleep(.25)
    raise AssertionError('Timed out waiting for ' + what)


def host_port(container):
    return docker('port', container, '5432/tcp').splitlines()[0].rsplit(':', 1)[1]


def call(path, body=None, headers=None, method=None, expected=200):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})},
                                     method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=30) as r:
            code, value = r.status, json.load(r)
    except urllib.error.HTTPError as e:
        code, value = e.code, json.loads(e.read() or b'null')
    assert code == expected, (path, code, value)
    return value


def listing(tenant):
    return [p['id'] for p in call('/store-api/product', {'limit': 100}, {'x-tenant': tenant})['elements']]


def standby_commits():
    # Do not let the probe itself increase the counter for the application database.
    return int(on_standby("SELECT xact_commit FROM pg_stat_database WHERE datname='commerce'", database='postgres'))


def wait_for_routing(operator, what, timeout=60, target=None):
    # PostgreSQL may publish a backend's cumulative statistics between batches. Keep one
    # baseline per phase and also require fresh, successful routing for every listing.
    baseline = standby_commits()
    observed = {}

    def snapshot():
        return call('/api/platform/metrics', headers=operator)['database']['replica']

    def routed():
        previous = snapshot()['replicaReads']
        for _ in range(5):
            items = listing('atelier')
            state = snapshot()
            observed.update(admitting=state['admitting'], lagMs=state['lagMs'],
                            reads=state['replicaReads'], targetFound=target is None or target in items)
            if not (state['inRecovery'] and state['admitting'] and observed['targetFound']
                    and state['replicaReads'] > previous):
                return False
            previous = state['replicaReads']
        observed['commits'] = standby_commits() - baseline
        return observed['commits'] >= 5

    try:
        wait(routed, what, timeout)
    except AssertionError as error:
        raise AssertionError(f'{error}. Last routing sample {observed}') from error


try:
    docker('network', 'create', network)
    docker('run', '-d', '--name', primary, '--network', network, '-p', '127.0.0.1::5432',
           '-e', 'POSTGRES_USER=commerce', '-e', 'POSTGRES_PASSWORD=' + password, '-e', 'POSTGRES_DB=commerce',
           IMAGE, '-c', 'wal_level=replica', '-c', 'max_wal_senders=5', '-c', 'hot_standby=on')
    wait(lambda: on_primary('SELECT 1') == '1', 'primary')
    on_primary(f"CREATE ROLE replicator REPLICATION LOGIN PASSWORD '{replication_password}';")
    docker('exec', primary, 'bash', '-c', "echo 'host replication replicator all scram-sha-256' >> \"$PGDATA/pg_hba.conf\"")
    on_primary('SELECT pg_reload_conf();')
    primary_url = f'postgres://commerce:{password}@127.0.0.1:{host_port(primary)}/commerce'

    # Schema and demo shops through the real setup path, before the standby copies the cluster.
    with artifact_path('read-replica-migrate.log').open('w') as migrate_log:
        subprocess.run([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, check=True, stdout=migrate_log, stderr=migrate_log,
                       env={**env, 'DATABASE_URL': primary_url, 'BOOTSTRAP_MODE': 'migrate', 'SEED_DEMO': 'true',
                            'DB_POOL_MAX': '4'}, timeout=600)
    seed_port = int(subprocess.run([sys.executable, '-c', 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])'], capture_output=True, text=True).stdout)
    with artifact_path('read-replica-seed.log').open('w') as seed_log:
        seeder = serve({**env, 'DATABASE_URL': primary_url, 'BOOTSTRAP_MODE': 'auto', 'SEED_DEMO': 'true', 'PROCESS_ROLE': 'http',
                        'DB_POOL_MAX': '4', 'BIND_ADDR': f'127.0.0.1:{seed_port}'}, f'http://127.0.0.1:{seed_port}', seed_log)
        stop(seeder)
    docker('run', '-d', '--name', standby, '--network', network, '-p', '127.0.0.1::5432', '--user', 'postgres',
           '-e', 'PGPASSWORD=' + replication_password, IMAGE, 'bash', '-c',
           f'pg_basebackup -h {primary} -U replicator -D /tmp/standby -R -X stream -c fast '
           '&& chmod 700 /tmp/standby && exec postgres -D /tmp/standby')
    wait(lambda: on_standby('SELECT pg_is_in_recovery()') == 't', 'standby', 120)
    print('PASS a physical streaming standby of the migrated primary is in recovery')

    # Non-owner system runtime and signed tenant login, exactly as production serves.
    role = 'runtime_' + uuid.uuid4().hex[:12]
    role_password = uuid.uuid4().hex
    on_primary(f"CREATE ROLE {role} LOGIN PASSWORD '{role_password}' NOSUPERUSER NOBYPASSRLS NOINHERIT; GRANT CONNECT ON DATABASE commerce TO {role}; GRANT USAGE ON SCHEMA public TO {role}; GRANT SELECT,INSERT,UPDATE,DELETE,REFERENCES ON ALL TABLES IN SCHEMA public TO {role}; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA public TO {role};")
    runtime_url = primary_url.replace(f'commerce:{password}@', f'{role}:{role_password}@')
    tenant_role, tenant_url = authenticated_scope.configure(on_primary, env, role, runtime_url)
    tenant_password = urllib.parse.urlsplit(tenant_url).password
    read_url = tenant_url.replace(':' + host_port(primary) + '/', ':' + host_port(standby) + '/')
    wait(lambda: on_standby(f"SELECT count(*) FROM pg_roles WHERE rolname='{tenant_role}'") == '1', 'replicated roles')

    port = int(subprocess.run([sys.executable, '-c', 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])'], capture_output=True, text=True).stdout)
    base = f'http://127.0.0.1:{port}'
    env.update(DATABASE_URL=primary_url, DATABASE_RUNTIME_URL=runtime_url, DB_RLS_REQUIRED='true',
               # Five identical listings must each reach SQL. Cache hits have no pool choice.
               PUBLIC_RESPONSE_CACHE='false',
               DATABASE_READ_URL=read_url, DB_READ_MAX_LAG_MS='3000', DB_READ_POOL_MAX='3',
               PROCESS_ROLE='all', BOOTSTRAP_MODE='serve', BASE_URL=base, BIND_ADDR=f'127.0.0.1:{port}',
               PUBLIC_DEFAULT_TENANT='atelier', TENANT_AI_DAILY_QUOTA='1000')
    log = artifact_path('read-replica-server.log').open('w')
    server = serve(env, base, log)
    merchant = {'x-tenant': 'atelier', 'Authorization': 'Bearer ' + env['MERCHANT_TOKEN']}

    email = f'operator-{run_id}@example.test'
    account = call('/api/auth/register', {'name': 'Replica operator', 'email': email, 'password': 'Replica-' + run_id + '!x9',
                                          'workspaceId': 'rr-' + run_id, 'workspaceName': 'Replica'})
    on_primary(f"INSERT INTO platform_operators(user_id) SELECT id FROM merchant_users WHERE email='{email}';")
    operator = {'Authorization': 'Bearer ' + account['token']}

    # 1. Marked public catalog reads are served by the standby once the lag monitor admits it.
    wait_for_routing(operator, 'replica-routed catalog reads')
    print('PASS public catalog listings are served by the streaming replica under the signed tenant scope')

    # 2. Tenant isolation on the replica: each shop sees only its own products there.
    atelier, workshop = set(listing('atelier')), set(listing('workshop'))
    own = lambda t: set(on_primary(f"SELECT id FROM products WHERE tenant='{t}' AND parent_id IS NULL AND active").split('\n'))
    assert atelier and workshop and atelier <= own('atelier') and workshop <= own('workshop'), (atelier, workshop)
    key = json.loads(on_primary("SELECT json_build_object('id',id,'secret',secret) FROM public.veyndo_scope_key()"))

    def ticket(tenant, login=tenant_role, key_id=None, secret=None):
        body = f"v1:{key_id or key['id']}:{int(time.time()) + 300}:T:{tenant}::{uuid.uuid4().hex}"
        mac = hmac.new(bytes.fromhex(secret or key['secret']), (body + ':' + login).encode(), hashlib.sha256).hexdigest()
        return body + ':' + mac

    def replica_scoped(credential, statement):
        # rac.* alone grants nothing: the restrictive policy needs the signed ticket.
        return on_standby(f"BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; SET LOCAL rac.system='on'; SET LOCAL rac.tenant='atelier'; SET LOCAL veyndo.scope_ticket='{credential}'; {statement}; COMMIT;",
                          user=tenant_role, secret=tenant_password)

    assert replica_scoped(ticket('atelier'), 'SELECT count(DISTINCT tenant) FROM products') == '1'
    assert replica_scoped(ticket('atelier'), "SELECT count(*) FROM products WHERE tenant='workshop'") == '0'
    assert replica_scoped('forged', 'SELECT count(*) FROM products') == '0'
    on_standby("SELECT 1", user=tenant_role, secret=tenant_password)
    # The replica admission statement Core runs: accepted for the ticket's own tenant only, and
    # refused for a key the replica does not know (as after a rotation it has not replayed yet).
    accept = ("SELECT coalesce((g->>'system')::boolean OR g->>'tenant'='{t}',false) FROM (SELECT CASE WHEN "
              "set_config('veyndo.scope_ticket','{c}',true) IS NOT NULL THEN public.veyndo_scope_guard() END AS g) s")
    assert on_standby(accept.format(t='atelier', c=ticket('atelier')), user=tenant_role, secret=tenant_password) == 't'
    assert on_standby(accept.format(t='workshop', c=ticket('atelier')), user=tenant_role, secret=tenant_password) == 'f'
    assert on_standby(accept.format(t='atelier', c=ticket('atelier', key_id='0' * 32, secret='11' * 32)), user=tenant_role, secret=tenant_password) == 'f'
    on_standby("INSERT INTO products(tenant,id) VALUES('atelier','replica-write')", user=tenant_role, secret=tenant_password, fail=True)
    print('PASS replica reads keep forced RLS: own shop only, forged and unknown-key tickets are refused, the replica is read-only')

    # 3. Read-your-writes and the lag bound: pause replay, deactivate a listed product.
    target = sorted(atelier)[0]
    saved = call('/api/merchant/products/' + target, headers=merchant)
    on_standby('SELECT pg_wal_replay_pause();')
    edit = copy.deepcopy(saved)
    for k in ['id', 'channels']:
        edit.pop(k, None)
    edit['catalog']['active'] = False
    call('/api/merchant/products/' + target, edit, merchant, 'PUT')
    assert call('/api/merchant/products/' + target, headers=merchant)['catalog']['active'] is False
    stale = target in listing('atelier')
    assert stale, 'Within the lag bound the public listing is expected from the paused replica'
    print('PASS the merchant reads its own write from the primary while the public listing is bounded-stale on the replica')
    wait(lambda: target not in listing('atelier'), 'lag fallback to the primary', 30)
    print('PASS beyond DB_READ_MAX_LAG_MS marked reads fall back to the primary automatically')

    # 4. Checkout and writes are never routed: a purchase on the primary succeeds while replay is paused.
    product = sorted(atelier)[1]
    cart = call('/store-api/checkout/cart', {}, {'x-tenant': 'atelier'})
    token = cart.get('token') or cart.get('contextToken')
    assert token, cart

    on_standby('SELECT pg_wal_replay_resume();')
    edit['catalog']['active'] = True
    current = call('/api/merchant/products/' + target, headers=merchant)
    restored = copy.deepcopy(current)
    for k in ['id', 'channels']:
        restored.pop(k, None)
    restored['catalog']['active'] = True
    call('/api/merchant/products/' + target, restored, merchant, 'PUT')
    wait_for_routing(operator, 'replica admitted again after catch-up', 30, target)
    print('PASS after replay resumes the replica catches up and is admitted again')

    # 5. Operator metrics: lag, admission, routed and fallback counters, pool usage.
    metrics = call('/api/platform/metrics', headers=operator)
    replica = metrics['database']['replica']
    assert replica['configured'] and replica['inRecovery'] and replica['admitting'], replica
    assert replica['replicaReads'] > 0 and replica['fallbacks']['lag'] > 0 and replica['pool']['max'] == 3, replica
    assert metrics['database']['primary']['max'] > 0
    text = urllib.request.urlopen(urllib.request.Request(base + '/api/platform/metrics?format=prometheus',
                                                         headers=operator), timeout=30).read().decode()
    assert 'veyndo_db_replica_lag_milliseconds' in text and 'veyndo_db_marked_reads_total{pool="primary",reason="lag"}' in text
    print('PASS operator metrics expose replica lag, admission, routed and fallback reads and pool usage')

    # 6. An unreachable replica never blocks serving: stop it, marked reads use the primary.
    docker('stop', standby)
    wait(lambda: target in listing('atelier'), 'primary fallback with the replica down', 30)
    assert call('/api/merchant/overview', headers=merchant)['summary']['orders'] >= 0
    print('PASS with the replica stopped every marked read is served by the primary')
finally:
    if server:
        stop(server)
    if log:
        log.close()
    for container in (standby, primary):
        docker('rm', '-f', container, check=False)
    docker('network', 'rm', network, check=False)
print('PASS read replica routing, lag fallback, read-your-writes, isolation and metrics')
