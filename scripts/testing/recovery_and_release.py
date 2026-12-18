"""Rehearse a full PostgreSQL backup and cold restore against two disposable local databases."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from urllib.parse import unquote, urlsplit
import uuid

from architecture_counterexamples import accept_external
from module_isolation import ROOT, database, migrate, postgres_command, replica, request, sql


def client(url):
    endpoint = urlsplit(url)
    env = dict(os.environ, PGHOST=endpoint.hostname, PGPORT=str(endpoint.port or 5432),
               PGDATABASE=endpoint.path[1:])
    if endpoint.username:
        env['PGUSER'] = unquote(endpoint.username)
    if endpoint.password:
        env['PGPASSWORD'] = unquote(endpoint.password)
    return env


def expire_and_reassign(base, url, merchant, shop):
    path = '/store-api/commerce/capacity'
    owner = {'x-tenant': shop, 'x-commerce-buyer-token': uuid.uuid4().hex}
    other = {**owner, 'x-commerce-buyer-token': uuid.uuid4().hex}
    request(base, '/api/merchant/commerce/capacity/pools',
            dict(resourceKey='studio', totalCapacity=2, unit='session'), merchant)
    slot = dict(resourceKey='studio', startsAt=2000000000, endsAt=2000000900, quantity=1)
    request(base, path + '/reserve', slot, owner)
    request(base, path + '/reserve', {**slot, 'startsAt': slot['endsAt'], 'endsAt': 2000001800}, owner)
    # Disjoint holds only consume one of two seats at any instant.
    span = {**slot, 'endsAt': 2000001800}
    request(base, path + '/reserve', span, other)
    request(base, path + '/reserve', span, other, status=409)
    sql(url, """SET rac.system='on'; UPDATE capacity_allocations
             SET created_at=now()-interval '16 minutes' WHERE resource_key='studio';""")
    assert request(base, path + '/studio', headers=other)['allocations'] == []
    request(base, path + '/reserve', {**span, 'quantity': 2}, other)
    print('PASS buyer holds expire and release peak capacity without a worker', flush=True)


def restore(binary):
    with tempfile.TemporaryDirectory() as work, database() as origin, database() as destination:
        lock = Path(work) / 'profile.lock.json'
        lock.write_bytes(subprocess.check_output([binary, '--profile-lock', ROOT / 'crates/host/profiles/rental.json']))
        env = dict(os.environ, DATABASE_URL=origin, SEED_DEMO='false', DB_POOL_MAX='4', DB_POOL_MIN='0',
                   RUST_LOG='error', APP_SERVICES='{}', ALLOW_PUBLIC_SIGNUP='true',
                   MERCHANT_TOKEN=uuid.uuid4().hex)
        for k in ('VEYNDO_PROJECTS_FILE', 'DATABASE_RUNTIME_URL', 'QDRANT_URL'):
            env.pop(k, None)
        migrate(binary, lock, env)
        with replica(binary, lock, env, 'http') as base:
            shop = 'dr-' + uuid.uuid4().hex[:12]
            user = request(base, '/api/auth/register', dict(workspaceId=shop, workspaceName='Recovery',
                           name='Operator', email='proof@example.test', password='Example-2030-only!'))
            merchant = {'x-tenant': shop, 'Authorization': 'Bearer ' + user['token']}
            expire_and_reassign(base, origin, merchant, shop)
            buyer, key, receipt = accept_external(base, merchant, shop, True)
        backup = Path(work) / 'backup.sql'
        start = time.monotonic()
        with backup.open('wb') as out:
            subprocess.run(postgres_command(origin, 'pg_dump', '--no-owner', '--no-privileges'),
                           env=client(origin), stdout=out, check=True)
        with backup.open('rb') as stream:
            subprocess.run(postgres_command(destination, 'psql', '-Xq', '-v', 'ON_ERROR_STOP=1', '--single-transaction'),
                           env=client(destination), stdin=stream, stdout=subprocess.DEVNULL, check=True)
        with replica(binary, lock, dict(env, DATABASE_URL=destination), 'http') as base:
            assert request(base, '/store-api/commerce/quotes/receipt', key, buyer) == receipt
            assert request(base, '/store-api/commerce/quotes/accept', key, buyer) == receipt
            assert sql(destination, "SET rac.system='on'; SELECT count(*) FROM business_model_agreements") == '1'
            print('PASS cold restore, exact receipt and single agreement after replay',
                  json.dumps(dict(bytes=backup.stat().st_size, elapsedMs=round((time.monotonic()-start)*1000))))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/veyndo')
    restore(parser.parse_args().binary.resolve())
