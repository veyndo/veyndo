#!/usr/bin/env python3
"""Exercise fresh locked installations, disallowed references, replica readiness and expansion.

Run after building the application with DATABASE_URL pointing to a loopback PostgreSQL
test cluster. Requires psql and CREATE DATABASE. Only databases created here are removed.
"""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
from urllib.error import HTTPError
from urllib.parse import unquote, urlsplit
from urllib.request import Request, urlopen
import uuid

from runtime import ROOT, stop


def postgres_command(url, tool, *options):
    # The integration runner starts PostgreSQL in Docker. Use its matching client
    # for dumps as well as queries. Standalone local runs use native clients.
    parsed = urlsplit(url)
    container = os.environ.get('TEST_DB_CONTAINER')
    if container and not os.getenv('TEST_PSQL'):
        return ['docker', 'exec', '-i', container, tool, '-U', unquote(parsed.username or 'postgres'),
                '-d', parsed.path.lstrip('/'), *options]
    override = 'PG_DUMP' if tool == 'pg_dump' else 'TEST_PSQL'
    return [os.environ.get(override) or tool, *options]


def sql(url, statement, *, reject=None):
    command = postgres_command(url, 'psql', '-XAtq', '-v', 'ON_ERROR_STOP=1')
    parsed = urlsplit(url)
    connection = dict(os.environ, PGDATABASE=parsed.path.lstrip('/'), PGHOST=parsed.hostname,
                      PGPORT=str(parsed.port or 5432))
    if parsed.username:
        connection['PGUSER'] = unquote(parsed.username)
    if parsed.password:
        connection['PGPASSWORD'] = unquote(parsed.password)
    # A busy shared test server can reject the connection before receiving
    # a statement. Never replay an operation if execution could have started.
    until = time.monotonic() + 60
    while True:
        result = subprocess.run(command, env=connection, input=statement,
                                text=True, capture_output=True, timeout=90)
        if ('FATAL:  sorry, too many clients already' not in result.stderr
                or time.monotonic() > until):
            break
        time.sleep(2)
    if reject:
        assert result.returncode and reject in result.stderr, result.stderr[:400]
    elif result.returncode:
        raise AssertionError(result.stderr[:400])
    return result.stdout.strip()


@contextmanager
def database():
    base = os.environ['DATABASE_URL']
    url = urlsplit(base)
    if url.hostname not in ('127.0.0.1', 'localhost', '::1'):
        raise ValueError('Use an isolated local PostgreSQL test cluster')
    name = 'module_isolation_' + uuid.uuid4().hex
    sql(base, 'CREATE DATABASE ' + name)
    try:
        yield url._replace(path='/' + name).geturl()
    finally:
        sql(base, 'DROP DATABASE ' + name + ' WITH (FORCE)')


def project(binary, catalog, owners, folder):
    name = '-'.join(owners)
    spec = folder / (name + '.json')
    lock = folder / (name + '.lock.json')
    spec.write_text(json.dumps({'format': 1, 'capabilities': [
        {'provider': k, 'id': catalog[k]['id'], 'version': '=' + catalog[k]['version']} for k in owners]}))
    lock.write_bytes(subprocess.check_output([binary, '--project-lock', spec], cwd=ROOT))
    # Recompute the transitive requirements independently. An optional provider
    # silently added by the resolver would otherwise make isolation tests pass.
    required = set(owners)
    pending = list(owners)
    while pending:
        owner = pending.pop()
        for provider, kind in catalog[owner]['bindings'].items():
            if kind == 'required' and provider not in required:
                required.add(provider)
                pending.append(provider)
    installed = set(json.loads(lock.read_text())['lock']['selected']['modules'])
    assert installed == required, (owners, installed ^ required)
    return lock


def request(base, path, body=None, headers=None, status=200):
    req = Request(base + path, headers={'Content-Type': 'application/json', **(headers or {})},
                  data=None if body is None else json.dumps(body).encode())
    try:
        response = urlopen(req, timeout=30)
    except HTTPError as exc:
        response = exc
    with response:
        payload = response.read()
        if response.status != status:
            raise AssertionError((path, response.status, payload[:260]))
        return json.loads(payload) if status == 200 else None


def migrate(binary, lock, env):
    subprocess.run([binary, '--serve-project', lock], env={**env, 'BOOTSTRAP_MODE': 'migrate'},
                   cwd=ROOT, timeout=300, check=True, stdout=subprocess.DEVNULL)


@contextmanager
def replica(binary, lock, env, role='all'):
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        address = '127.0.0.1:' + str(sock.getsockname()[1])
    base = 'http://' + address
    with tempfile.TemporaryFile(mode='w+') as log:
        child = subprocess.Popen([binary, '--serve-project', lock], cwd=ROOT, stderr=log, stdout=log,
                                 env={**env, 'BIND_ADDR': address, 'PROCESS_ROLE': role, 'BOOTSTRAP_MODE': 'serve'})
        try:
            until = time.monotonic() + 90
            while child.poll() is None and time.monotonic() < until:
                try:
                    request(base, '/health')
                    break
                except OSError:
                    time.sleep(.15)
            else:
                log.seek(0)
                raise AssertionError('No serving replica: ' + log.read()[-700:])
            yield base
        finally:
            stop(child)
        log.seek(0)
        data = log.read()
        assert 'does not exist' not in data and 'worker status=500' not in data, data[-700:]


def module_not_installed_no_schema_or_worker(url, lock):
    profile = json.loads(lock.read_text())['lock']['selected']
    expected = set(profile['tables']) - {'veyndo_authority', 'seed_versions'}
    actual = set(sql(url, "SELECT tablename FROM pg_tables WHERE schemaname='public'").splitlines())
    assert actual == expected | {'commerce_migrations'}, (profile['modules'], actual ^ (expected | {'commerce_migrations'}))
    # The foundation reserves every lane on tenant creation, including disabled ones.
    # Only an actually scheduled lane can advance the dispatch sequence.
    checkpoints = set(sql(url, "SET rac.system='on'; SELECT DISTINCT subscriber FROM outbox_checkpoints WHERE served_order > 0").splitlines())
    for module, subscriber in [('marketing', 'flows'), ('intelligence', 'cognition'), ('apps', 'apps')]:
        assert module in profile['modules'] or subscriber not in checkpoints, (module, checkpoints)


def foreign_write_fails(url):
    sql(url, """SET rac.system='on';
        INSERT INTO hosted_frontends(alias,tenant,channel,origin,experience_alias,app_id)
        VALUES('preview','moduletest','default','https://fixture.example.test','preview','uninstalled')""",
        reject='off_hosted_frontends_app_fk')
    assert sql(url, "SET rac.system='on'; SELECT count(*) FROM hosted_frontends") == '0'


def cart_cycle(binary, lock, env, primary):
    account = request(primary, '/api/auth/register',
                      {'workspaceId': 'moduletest', 'name': 'Module Test', 'email': 'fixture@example.test',
                       'password': 'Module-Fixture-Only-2026!'})
    assert account['workspace'] == 'moduletest'
    headers = {'x-tenant': 'moduletest'}
    cart = request(primary, '/store-api/checkout/cart', {'session': uuid.uuid4().hex}, headers)
    assert cart['token']
    with replica(binary, lock, env, 'http') as second:
        current = request(second, '/store-api/checkout/cart', headers={**headers, 'sw-context-token': cart['token']})
        assert current['token'] == cart['token']
        request(second, '/api/automation', headers={**headers, 'Authorization': 'Bearer ' + account['token']},
                status=404)
    foreign_write_fails(env['DATABASE_URL'])
    return cart['token']


def scope_grants(url):
    # Transactional role creation leaves no logins behind, even on assertion failure.
    nonce = uuid.uuid4().hex
    system, tenant = 'iso_system_' + nonce, 'iso_tenant_' + nonce
    proof = sql(url, f"""BEGIN;
        CREATE ROLE {system} LOGIN NOINHERIT;
        CREATE ROLE {tenant} LOGIN NOINHERIT;
        SELECT public.veyndo_configure_scope('{system}', '{tenant}');
        SELECT public.veyndo_activate_scope();
        SELECT has_table_privilege('{tenant}', 'public.outbox', 'INSERT')
            AND has_table_privilege('{tenant}', 'public.commerce_migrations', 'SELECT')
            AND NOT has_table_privilege('{tenant}', 'public.commerce_migrations', 'UPDATE')
            AND NOT has_database_privilege('{tenant}', current_database(), 'TEMP')
            AND CASE WHEN to_regclass('public.merchant_users') IS NULL THEN true
                     ELSE has_column_privilege('{tenant}', 'public.merchant_users', 'email', 'SELECT')
                      AND NOT has_table_privilege('{tenant}', 'public.merchant_users', 'SELECT') END;
        ROLLBACK;""")
    assert proof == 't', proof


def old_and_new_schema_live_upgrade(binary, catalog, folder, env, old, signed):
    url = env['DATABASE_URL']
    # Audit is the only consumer of this installation. The three absent modules
    # must neither claim a batch nor block delivery of an event indefinitely.
    mask = sql(url, """SET rac.system='on';
        INSERT INTO tenants(id, name) VALUES ('before', 'Before');
        INSERT INTO outbox(tenant, kind, data) VALUES ('before', 'test.isolation', '{}')
        RETURNING subscriber_mask;""")
    assert mask == '7', mask
    until = time.monotonic() + 30
    while sql(url, """SET rac.system='on'; SELECT count(*) FROM outbox e JOIN projections p
        ON p.event_id=e.id AND p.tenant=e.tenant WHERE e.tenant='before'
        AND e.subscriber_mask=15 AND e.delivered_at IS NOT NULL""") != '1':
        if time.monotonic() > until:
            raise AssertionError('Core audit delivery stalled without optional subscribers')
        time.sleep(.25)
    expanded = project(binary, catalog, ['identity'], folder)
    migrate(binary, expanded, env)
    if signed:
        scope_grants(url)
    with replica(binary, expanded, env, 'http') as new:
        request(old, '/health')
        request(new, '/health')
        proof = sql(url, """SET rac.system='on';
            INSERT INTO tenants(id, name) VALUES ('after', 'After');
            SELECT t.id, count(r.id) FROM tenants t LEFT JOIN workspace_roles r
                ON r.tenant=t.id AND r.builtin AND r.id IN ('owner','admin','editor','viewer')
            GROUP BY t.id ORDER BY t.id""")
        roles = dict(row.split('|') for row in proof.splitlines())
        assert {'before', 'after'} <= roles.keys() and set(roles.values()) == {'4'}, proof


def run(binary, owners, signed=False):
    catalog = json.loads(subprocess.check_output([binary, '--module-contracts'], cwd=ROOT))
    targets = owners or sorted(name for name, row in catalog.items() if row['migrations'])
    for owner in targets:
        with tempfile.TemporaryDirectory() as tmp, database() as url:
            folder = Path(tmp)
            # Connectors can also run as an external service. Here we exercise their
            # installation on the same host as the core HTTP process.
            requested = ['core', owner] if owner == 'connectors' else [owner]
            lock = project(binary, catalog, requested, folder)
            env = dict(os.environ, DATABASE_URL=url, SEED_DEMO='false', APP_SERVICES='{}',
                       MERCHANT_TOKEN='synthetic-module-isolation-' + uuid.uuid4().hex,
                       DB_POOL_MAX='4', DB_POOL_MIN='0', ALLOW_PUBLIC_SIGNUP='true', RUST_LOG='error')
            for key in ('DATABASE_RUNTIME_URL', 'VEYNDO_PROJECTS_FILE', 'APP_WORKER_ENABLED', 'QDRANT_URL'):
                env.pop(key, None)
            migrate(binary, lock, env)
            if signed:
                scope_grants(url)
            with replica(binary, lock, env) as primary:
                if owner == 'checkout':
                    token = cart_cycle(binary, lock, env, primary)
                module_not_installed_no_schema_or_worker(url, lock)
                if owner == 'core':
                    old_and_new_schema_live_upgrade(binary, catalog, folder, env, primary, signed)
                    module_not_installed_no_schema_or_worker(url, folder / 'identity.lock.json')
            if owner == 'checkout':
                expanded = project(binary, catalog, ['checkout', 'marketing', 'apps'], folder)
                migrate(binary, expanded, env)
                with replica(binary, expanded, env, 'http') as after:
                    cart = request(after, '/store-api/checkout/cart',
                                   headers={'x-tenant': 'moduletest', 'sw-context-token': token})
                    assert cart['token'] == token
                assert sql(url, "SELECT count(*) FROM pg_constraint WHERE conname='hosted_frontends_app_fk'") == '1'
                assert sql(url, "SELECT count(*) FROM pg_constraint WHERE conname='off_hosted_frontends_app_fk'") == '0'
            print('PASS', owner, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/veyndo')
    parser.add_argument('--signed-roles', action='store_true',
                        help='test restricted scope grants in rolled-back transactions (requires CREATEROLE)')
    parser.add_argument('owners', nargs='*')
    args = parser.parse_args()
    run(args.binary.resolve(), args.owners, args.signed_roles or bool(os.getenv('TEST_DB_CONTAINER')))
