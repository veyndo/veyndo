"""Compares the kernel ledger of a shop's orders with their payment ledger, read in one statement at any moment.

Payment ledger: `payment_attempts` with their capture receipts, refunds and `payment_disputes`; for an order without an
attempt, the payment its own document shows. Withdrawals of an order say what the buyer does not owe any more and what
goes back. Kernel ledger: what the order's agreement booked, by account. All are written in one transaction, so they
agree in every snapshot, also while jobs are still running.
"""
import json
import subprocess

from testing.database import psql, target
from testing.kernel_replay import differences, rebuild

BOOKS = """
SELECT COALESCE(jsonb_agg(to_jsonb(books) ORDER BY books.created_at), '[]') FROM (
  SELECT o.id AS "order", o.created_at, o.data->>'state' AS state, (o.data->'money'->>'minor')::bigint AS total,
    o.data->'payment'->>'state' AS payment, o.data ? 'historicalImport' AS historical,
    CASE WHEN p.id IS NULL THEN CASE WHEN o.data->'payment'->>'state' IN ('paid','captured','partially_refunded','refunded')
        THEN COALESCE((o.data->'payment'->>'capturedMinor')::bigint, (o.data->'money'->>'minor')::bigint - r.credited) ELSE 0 END
      WHEN jsonb_typeof(p.provider_context->'captureReceipts') = 'object' AND p.provider_context->'captureReceipts' <> '{}'
        THEN (SELECT sum((r.value->>'amountMinor')::bigint) FROM jsonb_each(p.provider_context->'captureReceipts') r)
      WHEN p.capture_id IS NULL THEN 0
      ELSE COALESCE((p.provider_context->>'capturedAmountMinor')::bigint, p.amount_minor) END AS captured,
    COALESCE(p.refunded_minor, (o.data->'payment'->>'refundedMinor')::bigint, 0) AS refunded, r.credited, r.owed,
    COALESCE(d.withdrawn, 0) AS withdrawn, COALESCE(d.reinstated, 0) AS reinstated, COALESCE(d.lost, 0) AS lost,
    a.id AS agreement,
    COALESCE((SELECT jsonb_object_agg(l.account_kind, l.balance) FROM (SELECT c.account_kind, sum(e.debit_minor - e.credit_minor) AS balance
      FROM kernel_ledger_transactions t JOIN kernel_ledger_entries e ON e.tenant = t.tenant AND e.transaction_id = t.id
      JOIN kernel_ledger_accounts c ON c.tenant = e.tenant AND c.id = e.account_id
      WHERE t.tenant = o.tenant AND t.agreement_id = a.id AND e.unit NOT LIKE 'DEPOSIT_%' GROUP BY c.account_kind) l), '{}') AS accounts,
    COALESCE((SELECT jsonb_object_agg(n.node_key, n.state) FROM kernel_obligations n WHERE n.tenant = o.tenant AND n.agreement_id = a.id), '{}') AS obligations
  FROM orders o
  LEFT JOIN payment_attempts p ON p.tenant = o.tenant AND p.order_id = o.id
  CROSS JOIN LATERAL (SELECT COALESCE(sum((back.value->>'creditMinor')::bigint), 0)::bigint AS credited,
      COALESCE(sum((back.value->>'refundMinor')::bigint), 0)::bigint AS owed
    FROM jsonb_array_elements(COALESCE(o.data->'returns', '[]')) back) r
  LEFT JOIN LATERAL (SELECT sum(withdrawn_minor)::bigint AS withdrawn, sum(reinstated_minor)::bigint AS reinstated,
      sum(CASE WHEN status = 'lost' THEN withdrawn_minor - reinstated_minor ELSE 0 END)::bigint AS lost
    FROM payment_disputes WHERE tenant = o.tenant AND attempt_id = p.id) d ON true
  LEFT JOIN kernel_agreements a ON a.tenant = o.tenant AND a.idempotency_key = 'checkout:order:' || o.id
  WHERE o.tenant = :'shop' AND (:'orders' = '' AND p.id IS NOT NULL AND o.created_at >= COALESCE(NULLIF(:'since', '')::timestamptz, '-infinity')
    OR o.id = ANY(string_to_array(:'orders', ',')))) books;
"""


def query(sql, **values):
    """The single value of a statement; `values` become psql variables."""
    options = [part for name, value in values.items() for part in ('-v', f'{name}={value}')]
    result = subprocess.run(psql(*target(), '-qAt', '-v', 'ON_ERROR_STOP=1', *options), input=sql, text=True, capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


def books(shop, orders=(), since=''):
    """The two ledgers of the named orders, or of every order with a payment attempt since `since`."""
    rows = json.loads(query(BOOKS, shop=shop, orders=','.join(orders), since=since))
    assert not orders or {row['order'] for row in rows} == set(orders), (orders, rows)
    return rows


def expected(row):
    """The kernel balances the payment ledger of an order implies."""
    if row['historical']:
        # Paid, delivered and settled before the shop came here: only its amount is carried over.
        return {'opening': row['total'], 'revenue': -row['total'], 'receivable': 0, 'cash': 0}
    cash = row['captured'] - row['refunded'] - row['withdrawn'] + row['reinstated']
    ended = row['state'] in ('cancelled', 'expired', 'payment_review')
    # A lost dispute paid the buyer what a withdrawal still owed: that part is a refund, only the rest is a loss.
    paid_by_loss = min(row['lost'], max(0, row['owed'] - row['refunded']))
    balances = {
        'cash': cash,
        'disputed': row['withdrawn'] - row['reinstated'] - row['lost'],
        'dispute_losses': row['lost'] - paid_by_loss,
        'refunds': row['refunded'] + paid_by_loss,
        # An ended order owes nothing any more; what was paid anyway and not refunded is the buyer's money.
        'receivable': None if ended else row['total'] - row['credited'] - row['captured'],
    }
    return {kind: value for kind, value in balances.items() if value is not None}


def check(shop, orders=(), since='', minimum=1):
    """Both ledgers agree for every order, every agreement balances, and history rebuilds the kernel rows."""
    rows = books(shop, orders, since)
    assert len(rows) >= minimum, f'{len(rows)} orders to compare, expected at least {minimum}'
    for row in rows:
        assert row['agreement'], ('order without an agreement', row)
        accounts = row['accounts']
        for kind, amount in expected(row).items():
            assert accounts.get(kind, 0) == amount, (kind, accounts.get(kind, 0), amount, row)
        assert sum(accounts.values()) == 0, ('unbalanced agreement', row)
        if row['state'] in ('cancelled', 'expired'):
            assert accounts.get('receivable', 0) <= 0, ('an ended order still has a receivable', row)
            assert not {'ready', 'pending'} & set(row['obligations'].values()), ('an ended order still owes something', row)
    different = differences(rebuild(shop))
    assert not different, ('history does not rebuild the stored kernel rows', different)
    return rows


def started():
    """The database clock, to compare only what a suite did itself."""
    return query('SELECT clock_timestamp()::text;')


def report(shop, since, what):
    rows = check(shop, since=since)
    count = lambda name: sum(1 for row in rows if row[name])
    print(f"PASS kernel ledger equals the {what} payment ledger for {len(rows)} orders "
          f"({count('captured')} captured, {count('refunded')} refunded, {count('withdrawn')} disputed); replay rebuilds every kernel row")
