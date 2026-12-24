#!/usr/bin/env python3
"""The migration job on the database of a shop with many orders, while the previous release goes on selling.

The previous release writes a sample of real orders over HTTP. Their rows, with the carts, agreements, obligations and ledger entries behind
them, are copied under other identifiers until the shop has `--orders` of them. Then the new binary migrates this database beside the same
buyers and merchant as in `schema_upgrade_load`. A step that keeps a table to itself for as long as it reads old rows or builds an index shows
here: with a small shop it is over before anybody waits.

The run fails when the job does not end, when a request waits longer than `LIMIT` or gets no answer, when a copied row has no opening event or
an agreement no name, and when the schema is not the one of a fresh installation. It prints how long the job took and its longest migrations.
"""
import argparse
import time
import uuid
from pathlib import Path

from schema_upgrade import build, previous_release
from schema_upgrade_load import Job, passed, same_schema, within_limit
from testing.installation import Installation
from testing.runtime import ROOT
from testing.selling_shop import SellingShop, told

# The longest a client may wait here. The divided migrations stay below half a second; undivided ones, which built an index on 40,000 agreements
# while they kept the table to themselves, let an order wait 5.7 s.
LIMIT = 3.0
# What an order leaves behind and a migration of the kernel reads or indexes.
COPIED = ('carts', 'kernel_agreements', 'kernel_ledger_accounts', 'kernel_ledger_entries', 'kernel_ledger_transactions', 'kernel_obligation_edges',
          'kernel_obligations', 'kernel_principals', 'kernel_quotes', 'order_activity', 'order_inventory_reservations', 'orders')
# The kinds of the kernel's history that these rows open.
OPENED = {'kernel_agreements': 'agreement', 'kernel_ledger_accounts': 'ledger_account', 'kernel_obligations': 'obligation',
          'kernel_principals': 'principal', 'kernel_quotes': 'quote'}


def enlarge(host, shop, copies):
    """Every identifier of a row, also inside its documents, ends with the number of the copy, so the rows of one copy belong together."""
    host.sql(r"""CREATE FUNCTION public.copy_of(value text, copy int) RETURNS text LANGUAGE sql IMMUTABLE PARALLEL SAFE AS $f$
      SELECT regexp_replace(regexp_replace(value,
        '([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{6})[0-9a-f]{6}', '\1' || lpad(to_hex(copy), 6, '0'), 'g'),
        '(?<![0-9a-f])([0-9a-f]{26,58})[0-9a-f]{6}(?![0-9a-f])', '\1' || lpad(to_hex(copy), 6, '0'), 'g') $f$;""")
    for table in COPIED:
        columns = [line.split('|') for line in host.sql(f"""SELECT a.attname, t.typname FROM pg_attribute a JOIN pg_type t ON t.oid = a.atttypid
            LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
            WHERE a.attrelid = 'public.{table}'::regclass AND a.attnum > 0 AND NOT a.attisdropped AND a.attgenerated = '' AND a.attidentity = ''
              AND coalesce(pg_get_expr(d.adbin, d.adrelid), '') NOT LIKE 'nextval%' ORDER BY a.attnum""").splitlines()]

        def value(name, kind):
            if name == 'tenant' or kind not in ('text', 'uuid', 'jsonb', '_text'):
                return f's."{name}"'
            return f'copy_of(s."{name}"::text, i)::{"text[]" if kind == "_text" else kind}'
        host.sql(f"""SET session_replication_role = replica;
            INSERT INTO {table}({', '.join(f'"{name}"' for name, _ in columns)})
            SELECT {', '.join(value(*column) for column in columns)} FROM {table} s, generate_series(1, {copies}) i WHERE s.tenant = '{shop.id}';""")
    host.sql('DROP FUNCTION public.copy_of(text, int); ANALYZE;')


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--binary', default=str(ROOT / 'target/debug/veyndo'))
    parser.add_argument('--orders', type=int, default=40_000)
    chosen = parser.parse_args()
    host = Installation('upgrade_large', '44' * 32, binary=build(previous_release()), DB_POOL_MAX='16')
    shop = None
    try:
        host.install()
        shop = SellingShop(host, 'large-' + uuid.uuid4().hex[:8])
        shop.buy()
        shop.open()
        time.sleep(15)
        shop.close()
        time.sleep(3)
        host.stop()
        enlarge(host, shop, chosen.orders // len(shop.orders))
        rows = {table: int(host.sql(f'SELECT count(*) FROM {table}')) for table in COPIED}
        size = host.sql(f"SELECT pg_size_pretty(pg_database_size('{host.database}'))")
        print(f'The shop has {rows["orders"]} orders and {rows["kernel_obligations"]} obligations; the database has {size}', flush=True)

        host.start()
        shop.done.clear()
        shop.open()
        begun = time.monotonic()
        time.sleep(10)
        print('MEASURED before the job:', told(shop.between(begun, time.monotonic())), flush=True)
        begun, started, bought = time.monotonic(), time.time(), len(shop.orders)
        job = Job(host, Path(chosen.binary), 'large', 300)
        code = job.ended()
        assert code == 0, job.log()[-3000:]
        time.sleep(3)
        shop.close()
        within_limit(shop, begun, 'the upgrade of a large shop', LIMIT)
        passed(f'The job took {job.took:.0f} s and gave way {len(job.gave_way())} times; the previous release sold {len(shop.orders) - bought} orders meanwhile')

        applied = [line.split('|') for line in host.sql(
            f'SELECT version, extract(epoch FROM applied_at) FROM commerce_migrations WHERE applied_at >= to_timestamp({started}) ORDER BY applied_at').splitlines()]
        moments = [started] + [float(at) for _, at in applied]
        longest = sorted(((later - before, version) for (version, _), before, later in zip(applied, moments, moments[1:])), reverse=True)[:5]
        print('MEASURED until recorded:', ', '.join(f'{version} {seconds:.1f} s' for seconds, version in longest), flush=True)

        for table, kind in OPENED.items():
            missing = host.sql(f"""SELECT count(*) FROM {table} r WHERE r.created_at < to_timestamp({started}) AND NOT EXISTS (
                SELECT 1 FROM kernel_state_events e WHERE e.tenant = r.tenant AND e.entity_kind = '{kind}' AND e.entity_id = r.id)""")
            assert missing == '0', (table, missing)
        twice = host.sql("""SELECT count(*) FROM (SELECT 1 FROM kernel_state_events WHERE event_type = 'baseline'
            GROUP BY tenant, entity_kind, entity_id HAVING count(*) > 1) t""")
        nameless = host.sql("""SELECT count(*) FROM kernel_agreements a WHERE NOT EXISTS (SELECT 1 FROM kernel_agreement_names n
            WHERE n.tenant = a.tenant AND n.agreement_id = a.id AND n.model_id = split_part(a.model_lock_id, '@', 1))""")
        assert (twice, nameless) == ('0', '0'), (twice, nameless)
        passed('Every row from before the upgrade has one opening event, and every agreement its names, also one made during the upgrade')
        same_schema(host.database, host.roles.values())
        passed('The schema equals the fresh installation')
    finally:
        if shop:
            shop.done.set()
        host.remove()


if __name__ == '__main__':
    main()
