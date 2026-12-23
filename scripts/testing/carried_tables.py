"""Everything of value one shop holds, by table: money, rights, bookings, stock and obligations, as `value-tables.json` names them. A suite reads
it before and after a change that may move none of it."""
import json

from .runtime import ROOT

# What a release itself publishes: the texts and prices of a product, the size of a pool, and whether an offer is on sale.
CONTENT = {'capacity_pools': ("'total_capacity'", "'revision'", "'updated_at'"), 'kernel_resource_pools': ("'total_capacity'", "'capacity'", "'revision'", "'updated_at'"),
           'kernel_offers': ("'active'",)}


def _rows(table):
    if table == 'products':
        return "jsonb_build_object('id',r.id,'stock',r.stock)"
    return 'to_jsonb(r)' + ''.join(f'-{column}' for column in CONTENT.get(table, ()))


def carried(sql, shop):
    """The rows of each table as a set of texts; `sql` runs a statement as the administrator."""
    known = json.loads((ROOT / 'value-tables.json').read_text())['carries']
    owned = set(sql("SELECT table_name FROM information_schema.columns WHERE table_schema='public' AND column_name='tenant'").split())
    assert set(known) <= owned, set(known) - owned
    found = {table: set() for table in known}
    parts = [f"SELECT jsonb_build_array('{table}',{_rows(table)}) FROM {table} r WHERE tenant='{shop}'" for table in known]
    for line in sql(' UNION ALL '.join(parts)).splitlines():
        table, row = json.loads(line)
        found[table].add(json.dumps(row, sort_keys=True))
    return found


def moved(before, after):
    """The tables that hold something else now. An offer that comes back does so under a new number; the earlier numbers stay as they were."""
    return sorted(table for table in before if (not before[table] <= after[table] if table == 'kernel_offers' else before[table] != after[table]))
