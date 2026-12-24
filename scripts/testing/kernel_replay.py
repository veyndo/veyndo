"""Rebuilds the kernel rows of a shop from its history into empty tables and compares every row with the stored one.

The SQL is written apart from `crates/kernel/src/store/replay.rs`, so an error there does not hide here: columns come
from `kernel_state_events`, obligation states from walking the graph with the attestations, balances and revisions
from the ledger entries, what a mandate has bound from its reservations (with a period: in the current one), and closed readings from the recorded closes.
"""
import json
import subprocess

from testing.database import psql, target

ENTITIES = {
    "principal": "kernel_principals",
    "mandate": "kernel_mandates",
    "mandate_spend": "kernel_mandate_spend",
    "mandate_approval": "kernel_mandate_approvals",
    "resource_pool": "kernel_resource_pools",
    "allocation": "kernel_allocations",
    "evaluator": "kernel_evaluator_registry",
    "model_lock": "kernel_model_locks",
    "offer": "kernel_offers",
    "quote": "kernel_quotes",
    "agreement": "kernel_agreements",
    "amendment": "kernel_amendments",
    "agreement_terms": "kernel_agreement_terms",
    "obligation": "kernel_obligations",
    "ledger_account": "kernel_ledger_accounts",
    "effect": "kernel_outbox_effects",
}

# The column that names a row where it is not `id`.
NAMES = {"kernel_agreement_terms": "amendment_id"}

OBLIGATIONS = """
UPDATE rebuilt_kernel_obligations SET state = 'pending' WHERE state <> 'cancelled';
DO $walk$ BEGIN
  LOOP
    UPDATE rebuilt_kernel_obligations o SET state = CASE WHEN EXISTS (
        SELECT 1 FROM kernel_attestations a WHERE a.tenant = o.tenant AND a.obligation_id = o.id AND a.satisfies
      ) THEN 'satisfied' ELSE 'ready' END
    WHERE o.state = 'pending' AND NOT EXISTS (
        SELECT 1 FROM kernel_obligation_edges e JOIN rebuilt_kernel_obligations b ON b.tenant = e.tenant AND b.id = e.from_node_id
        WHERE e.tenant = o.tenant AND e.to_node_id = o.id AND b.state NOT IN ('satisfied', 'cancelled'));
    EXIT WHEN NOT FOUND;
  END LOOP;
END $walk$;
"""

MANDATES = """
UPDATE rebuilt_kernel_mandates m SET spent_minor = (
  SELECT COALESCE(SUM(s.amount_minor), 0) FROM rebuilt_kernel_mandate_spend s
  WHERE s.tenant = m.tenant AND s.mandate_id = m.id AND s.unit = m.budget_unit)
WHERE m.budget_period IS NULL;
UPDATE rebuilt_kernel_mandates SET spent_minor = 0 WHERE budget_period IS NOT NULL;
"""

# What every limit with a period has bound in the current one: from the rebuilt rows, and as the shop is told. An amount
# that was given back leaves the period it was counted in, whenever that happened.
LIMITS = """
INSERT INTO compared SELECT 'limits_per_period', count(*), count(*) FILTER (WHERE n.rebuilt = n.told),
  COALESCE(jsonb_agg(n.id) FILTER (WHERE n.rebuilt IS DISTINCT FROM n.told), '[]')
FROM (SELECT m.id, kernel_mandate_bound(m.tenant, m.id) AS told, (
    SELECT COALESCE(SUM(s.amount_minor), 0) FROM rebuilt_kernel_mandate_spend s
    LEFT JOIN rebuilt_kernel_mandate_spend o ON o.id = s.returns_id
    WHERE s.mandate_id = m.id AND s.unit = m.budget_unit
      AND to_char(COALESCE(o.recorded_at, s.recorded_at) AT TIME ZONE 'UTC', f.format) = to_char(economic_now() AT TIME ZONE 'UTC', f.format)
  ) AS rebuilt
  FROM rebuilt_kernel_mandates m CROSS JOIN LATERAL (SELECT CASE m.budget_period
    WHEN 'day' THEN 'YYYY-MM-DD' WHEN 'week' THEN 'IYYY-IW' WHEN 'month' THEN 'YYYY-MM' WHEN 'quarter' THEN 'YYYY-Q' ELSE 'YYYY' END AS format) f
  WHERE m.budget_period IS NOT NULL) n;
"""

ACCOUNTS = """
UPDATE rebuilt_kernel_ledger_accounts r SET
  balance_minor = (SELECT COALESCE(SUM(n.debit_minor - n.credit_minor), 0) FROM kernel_ledger_entries n WHERE n.tenant = r.tenant AND n.account_id = r.id),
  revision = 1 + (SELECT count(DISTINCT n.transaction_id) FROM kernel_ledger_entries n WHERE n.tenant = r.tenant AND n.account_id = r.id);
"""

READINGS = """
CREATE TEMP TABLE rebuilt_kernel_meter_readings (LIKE kernel_meter_readings) ON COMMIT DROP;
INSERT INTO rebuilt_kernel_meter_readings SELECT (jsonb_populate_record(m, jsonb_build_object('period_closed', EXISTS (
    SELECT 1 FROM kernel_state_events e WHERE e.tenant = m.tenant AND e.entity_kind = 'meter_period'
      AND e.payload->>'agreement_id' = m.agreement_id AND e.payload->>'period_key' = m.period_key)))).*
FROM kernel_meter_readings m WHERE m.tenant = :'shop';
"""


# A price rule without a schema of its units holds the JSON value null, which a record made from JSON turns into no value.
LOOSER = {'kernel_evaluator_registry': "ALTER TABLE rebuilt_kernel_evaluator_registry ALTER COLUMN unit_schema DROP NOT NULL;\n"}
EVALUATORS = "UPDATE rebuilt_kernel_evaluator_registry SET unit_schema = 'null'::jsonb WHERE unit_schema IS NULL;"


def compare(table):
    """Rows in the table, rows rebuilt, and rows that exist on one side only."""
    name = NAMES.get(table, "id")
    return (
        f"INSERT INTO compared SELECT '{table}', (SELECT count(*) FROM {table} WHERE tenant = :'shop'), "
        f"(SELECT count(*) FROM rebuilt_{table}), "
        f"(SELECT COALESCE(jsonb_agg(d.name), '[]') FROM (SELECT DISTINCT x.{name} AS name FROM ("
        f"(SELECT * FROM {table} WHERE tenant = :'shop' EXCEPT SELECT * FROM rebuilt_{table}) UNION ALL "
        f"(SELECT * FROM rebuilt_{table} EXCEPT SELECT * FROM {table} WHERE tenant = :'shop')) x) d);\n"
    )


def rebuild(tenant):
    """`{table: {"stored", "rebuilt", "different"}}` for one shop; `different` lists the ids of unequal rows."""
    sql = [
        "BEGIN ISOLATION LEVEL REPEATABLE READ;",
        "SELECT set_config('rac.tenant', :'shop', true) \\gset",
        "CREATE TEMP TABLE compared (name text, stored bigint, rebuilt bigint, different jsonb) ON COMMIT DROP;",
    ]
    for kind, table in ENTITIES.items():
        sql.append(
            f"CREATE TEMP TABLE rebuilt_{table} (LIKE {table}) ON COMMIT DROP;\n"
            f"{LOOSER.get(table, '')}"
            f"INSERT INTO rebuilt_{table} SELECT (jsonb_populate_record(NULL::{table}, h.fields)).* FROM ("
            f"SELECT jsonb_object_agg(f.key, f.value ORDER BY e.seq) AS fields FROM kernel_state_events e "
            f"CROSS JOIN LATERAL jsonb_each(e.payload) f WHERE e.tenant = :'shop' AND e.entity_kind = '{kind}' "
            f"GROUP BY e.entity_id) h;"
        )
    sql += [EVALUATORS, MANDATES, OBLIGATIONS, ACCOUNTS, READINGS]
    sql += [compare(table) for table in [*ENTITIES.values(), "kernel_meter_readings"]]
    sql.append(LIMITS)
    # Money: every transaction balances per unit.
    sql.append(
        "INSERT INTO compared SELECT 'unbalanced_transactions', count(*), count(*), COALESCE(jsonb_agg(u.transaction_id), '[]') FROM ("
        "SELECT transaction_id FROM kernel_ledger_entries WHERE tenant = :'shop' GROUP BY transaction_id, unit "
        "HAVING SUM(debit_minor) <> SUM(credit_minor)) u;"
    )
    sql.append(
        "SELECT jsonb_object_agg(name, jsonb_build_object('stored', stored, 'rebuilt', rebuilt, 'different', different)) FROM compared;"
    )
    sql.append("ROLLBACK;")
    result = subprocess.run(
        psql(*target(), "-qAt", "-v", "ON_ERROR_STOP=1", "-v", f"shop={tenant}"),
        input="\n".join(sql), text=True, capture_output=True,
    )
    assert result.returncode == 0, result.stderr
    return json.loads(result.stdout.strip().splitlines()[-1])


def differences(report):
    return {name: row for name, row in report.items() if row["different"] or row["stored"] != row["rebuilt"]}
