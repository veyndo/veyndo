#!/usr/bin/env python3
"""A host without company buying is installed from an empty database, sells, and gets company buying later.

The tables of company buying are held back in such an installation. Every later migration of that component waits with them and is applied, in its
order, when company buying is installed. Until then the setup says nothing about it and changes nothing when it runs again; the complete server refuses
to serve such a database before it is migrated. A setup that breaks off between the two is finished by the next one. In the end the schema is the one of
a complete new installation, the orders are what they were, and a purchasing unit spends within its budget. Synthetic data only.
"""
import json
import subprocess
import tempfile
import uuid
from pathlib import Path

from schema_upgrade_load import same_schema
from testing.business_records import Shop
from testing.installation import BINARY, Installation, detail
from testing.runtime import ROOT
from testing.spending import Desk, Shopper

PRICE = 2500


def passed(text):
    print('PASS', text, flush=True)


def shipped():
    """Every migration of company buying after its baseline, in order, from the files."""
    files = (ROOT / 'components/b2b/migrations').glob('[0-9]*.sql')
    return ['b2b/' + file.stem for file in sorted(files) if not file.stem.endswith('-baseline')]


def project(folder, *without):
    """The lock file of a host that leaves these modules out."""
    catalogue = json.loads(subprocess.check_output([BINARY, '--capability-contracts']))['capabilities']
    wanted = folder / 'wanted.json'
    wanted.write_text(json.dumps({'format': 1, 'capabilities': [entry['select'] for entry in catalogue.values() if entry['provider'] not in without]}))
    lock = folder / 'reduced.lock.json'
    lock.write_bytes(subprocess.check_output([BINARY, '--project-lock', wanted]))
    return lock


def recorded(host):
    return host.sql('SELECT version FROM commerce_migrations ORDER BY applied_at, version').splitlines()


def tables(host):
    return set(host.sql("SELECT relname FROM pg_class WHERE relnamespace='public'::regnamespace AND relkind='r' AND starts_with(relname,'b2b_')").splitlines())


def orders(host, shop):
    return host.sql(f"SELECT to_jsonb(o) FROM orders o WHERE tenant='{shop.id}' ORDER BY id")


def pay(shop, order):
    path = '/api/merchant/orders/' + order
    found = shop.req(path, headers=shop.owner)
    return shop.req(path + '/transition', {'kind': 'payment', 'state': 'paid', 'revision': found['revision']}, headers=shop.owner)


def sells_without(host, waiting):
    """A new host without company buying sells, and its setup runs again without a change."""
    known = recorded(host)
    assert not tables(host) and not set(known) & {*waiting, 'b2b/0001-baseline'}, (tables(host), known)
    others = {f"{file.parts[-3]}/{file.stem}" for file in ROOT.glob('components/*/migrations/0*.sql')
              if int(file.stem[:4]) > 1 and file.parts[-3] != 'b2b'}
    assert others <= set(known), others - set(known)
    shop = Shop(host.call, 'reduced-' + uuid.uuid4().hex[:8])
    pencil = shop.product('Pencil')
    first = shop.order([{'referencedId': pencil, 'quantity': 2}], 'without-company-buying')
    assert pay(shop, first)['payment']['state'] == 'paid'
    status, _, _ = host.send('/api/b2b/companies', {}, shop.owner)
    assert status in (403, 404, 405), status
    host.stop()
    host.job()
    assert recorded(host) == known
    host.start()
    second = shop.order([{'referencedId': pencil, 'quantity': 1}], 'after-the-second-setup')
    passed(f'A host without company buying is installed on an empty database and sells: orders {first[:8]} and {second[:8]}; {len(waiting)} migrations '
           f'wait with the tables they change ({", ".join(waiting)}), and running the setup again changes nothing')
    return shop, pencil


def gets_company_buying(host, shop, waiting):
    """The complete setup adds the tables and what waited with them, also after it broke off in between."""
    before = orders(host, shop)
    host.stop()
    host.project = None
    early = subprocess.run([BINARY], cwd=ROOT, capture_output=True, text=True, timeout=60, env={
        **host.env, 'BOOTSTRAP_MODE': 'serve', 'DATABASE_URL': host.url('system'), 'DATABASE_RUNTIME_URL': host.url('system'),
        'DATABASE_TENANT_URL': host.url('tenant'), 'DB_RLS_REQUIRED': 'true', 'DB_SCOPE_REQUIRED': 'true'})
    assert early.returncode and 'Schema not ready' in early.stderr, early.stderr[-600:]
    host.sql(f"ALTER TABLE commerce_migrations ADD CONSTRAINT fixture_stop CHECK (version <> '{waiting[-1]}')")
    try:
        host.job()
    except AssertionError as stopped:
        assert 'fixture_stop' in str(stopped) or waiting[-1] in str(stopped), stopped
    else:
        raise AssertionError('The setup went on after a migration that cannot be recorded')
    finally:
        host.sql('ALTER TABLE commerce_migrations DROP CONSTRAINT fixture_stop')
    assert tables(host) and set(waiting[:-1]) <= set(recorded(host)) and waiting[-1] not in recorded(host), recorded(host)
    assert orders(host, shop) == before
    host.job()
    late = [version for version in recorded(host) if version in waiting]
    assert late == waiting, late
    assert orders(host, shop) == before
    passed('The complete server refuses the database until it is migrated; the setup then adds the tables and applies what waited in its order, '
           'and a run that broke off in between is finished by the next one. The orders are unchanged')


def buys_for_a_company(host, shop, pencil):
    host.start()
    desk = Desk(host.base, shop.owner)
    ada = Shopper(desk, 'ada')
    desk.unit('east', budgetMinor=2 * PRICE)
    desk.employ('east', ada)
    status, placed = ada.order(ada.cart(pencil, 2, 'east'))
    assert status == 200 and desk.order(placed['id'])['b2b']['unitId'] == 'east', (status, placed)
    status, answer = ada.order(ada.cart(pencil, 1, 'east'))
    assert status == 409 and 'budget exceeded' in detail(answer), (status, answer)
    assert ada.cart(pencil, unit='east').company['spentMinor'] == 2 * PRICE
    passed('An employee buys for a purchasing unit up to its budget, and the next purchase is refused')


def main():
    waiting = shipped()
    assert waiting, 'company buying has no migration after its baseline'
    with tempfile.TemporaryDirectory() as folder:
        host = Installation('reduced_installation', '55' * 32)
        host.project = project(Path(folder), 'b2b')
        try:
            host.install()
            shop, pencil = sells_without(host, waiting)
            gets_company_buying(host, shop, waiting)
            same_schema(host.database, host.roles.values())
            passed('The schema equals the one of a complete new installation')
            buys_for_a_company(host, shop, pencil)
        finally:
            host.remove()


if __name__ == '__main__':
    main()
