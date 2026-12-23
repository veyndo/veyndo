#!/usr/bin/env python3
"""The classes of tables refuse what nobody decided: a new table, a hidden row, a column that is not there, a worker that forgets a moving shop."""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from move_tables import problems  # noqa: E402

SCHEMA = """CREATE TABLE public.tenants (id text NOT NULL, status text);
CREATE TABLE public.vouchers (tenant text NOT NULL, id bigint, left_minor bigint);
CREATE TABLE public.voucher_uses (voucher bigint, at timestamptz);
CREATE TABLE public.voucher_queue (tenant text, id bigint);
"""
POLICY = "CREATE POLICY core_tenant_scope ON public.vouchers USING ((tenant = current_setting('rac.tenant'::text, true)));\n"
GOOD = {
    'moves': {'tenants': {}, 'vouchers': {'numbers': {'id': 'vouchers'}, 'why': 'The number comes from a shared counter.'},
              'voucher_uses': {'through': {'column': 'voucher', 'table': 'vouchers', 'key': 'id'}, 'why': 'It names its shop through the voucher.'}},
    'stays': {'voucher_queue': 'Queue of this installation; the target fills its own.'},
    'global': {'commerce_migrations': 'The schema of this installation itself.'},
}
CLAIM = 'fn claim() { query("SELECT id FROM %s WHERE state=\'due\'%s FOR UPDATE SKIP LOCKED"); }\n'


def refused(root, words, **changes):
    found = problems(root, {**GOOD, **changes})
    assert any(words in line for line in found), (words, found)


with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    migrations = root / 'components/shop/migrations'
    migrations.mkdir(parents=True)
    (migrations / '0001-baseline.sql').write_text(SCHEMA)
    reference = root / 'fixtures/schema/reference.sql'
    reference.parent.mkdir(parents=True)
    reference.write_text(SCHEMA + POLICY)
    source = root / 'components/shop/src'
    source.mkdir()
    worker = source / 'worker.rs'
    worker.write_text(CLAIM % ('voucher_queue', ''))
    assert problems(root, GOOD) == [], problems(root, GOOD)
    moves = GOOD['moves']
    refused(root, 'voucher_queue has no class', stays={})
    refused(root, 'voucher_queue has two classes', moves={**moves, 'voucher_queue': {}})
    refused(root, 'other has a class but no migration', moves={**moves, 'other': {}})
    refused(root, 'say why its rows do not move', stays={'voucher_queue': 'a queue'})
    refused(root, 'names no shop', moves={**moves, 'voucher_uses': {}})
    refused(root, 'names no column of a table that moves', moves={**moves, 'voucher_uses': {**moves['voucher_uses'], 'through': {'column': 'voucher', 'table': 'voucher_queue', 'key': 'id'}}})
    refused(root, 'say why it does not simply arrive', moves={**moves, 'vouchers': {'numbers': {'id': 'vouchers'}}})
    refused(root, 'vouchers has no column gone', moves={**moves, 'vouchers': {**moves['vouchers'], 'here': {'gone': None}}})
    refused(root, 'unknown options', moves={**moves, 'vouchers': {**moves['vouchers'], 'skip': True}})
    worker.write_text(CLAIM % ('vouchers', ''))
    refused(root, 'worker.rs picks work of any shop in vouchers')
    for admitted in (' AND public.veyndo_shop_open(tenant)', ' AND tenant=$1', ' AND tenant=ANY($1)'):
        worker.write_text(CLAIM % ('vouchers', admitted))
        assert problems(root, GOOD) == [], (admitted, problems(root, GOOD))
    reference.write_text(SCHEMA + POLICY + "CREATE POLICY own ON public.vouchers USING ((user_id = current_setting('rac.actor'::text, true)));\n")
    refused(root, 'hides rows of other people')
print('PASS classes of tables')
