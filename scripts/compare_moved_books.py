#!/usr/bin/env python3
"""Compares what a shop owes and holds in two databases with plain SQL, without any code of the application.

Run it after a shop has arrived and before it is opened, when neither side can change it any more:

    BOOKS_SOURCE=postgres://… BOOKS_TARGET=postgres://… compare_moved_books.py SHOP

Both logins have to see every row (the administrator of the database, not the login of the application). `PSQL` names the client,
`psql` if it is not set. It needs Python and psql, nothing else. Every difference is printed; the exit code is 1 when there is one.
"""
import json
import os
import shlex
import subprocess
import sys

BOOKS = {
    'balances': """SELECT account_id, unit, sum(debit_minor) - sum(credit_minor) FROM kernel_ledger_entries WHERE tenant = :'shop' GROUP BY 1, 2""",
    'ledger entries': """SELECT id, account_id, debit_minor, credit_minor, unit FROM kernel_ledger_entries WHERE tenant = :'shop'""",
    'open obligations': """SELECT id, agreement_id, node_key, state, debtor_party, creditor_party, due_at FROM kernel_obligations
                           WHERE tenant = :'shop' AND state NOT IN ('satisfied', 'cancelled')""",
    'held resources': """SELECT id, pool_id, quantity, state, slot_start, slot_end FROM kernel_allocations WHERE tenant = :'shop' AND state <> 'released'""",
    'booked times': """SELECT id, resource_key, quantity, state, starts_at, ends_at FROM capacity_allocations WHERE tenant = :'shop'""",
    'rentals and deposits': """SELECT id, order_id, state, deposit_minor, deposit_captured_minor FROM order_rentals WHERE tenant = :'shop'""",
    'partner shares': """SELECT order_id, gross_minor, shares, released_parties, refunded_minor, owed_back FROM order_settlement_splits WHERE tenant = :'shop'""",
    'partner repayments': """SELECT id, order_id, party_id, amount_minor, currency, reference, set_off_against, recorded_by, recorded_at
                             FROM order_settlement_repayments WHERE tenant = :'shop'""",
    'payments': """SELECT id, order_id, state, amount_minor, refunded_minor, provider_order, capture_id FROM payment_attempts WHERE tenant = :'shop'""",
    'payment requests': """SELECT id, attempt_id, operation, state FROM payment_jobs WHERE tenant = :'shop'""",
    'unbilled usage': """SELECT agreement_id, period_key, sum(quantity) FROM kernel_meter_readings WHERE tenant = :'shop' AND NOT period_closed GROUP BY 1, 2""",
}


def read(url, shop):
    """`{book: its rows, each as one line}`; the connection only reads."""
    text = "SET default_transaction_read_only = on; SET timezone = 'UTC';\n" + '\n'.join(
        f"SELECT jsonb_build_object('book', '{book}', 'rows', coalesce(jsonb_agg(to_jsonb(b)), '[]')) FROM ({query}) b;" for book, query in BOOKS.items())
    run = subprocess.run([*shlex.split(os.environ.get('PSQL', 'psql')), '-d', url, '-XqAt', '-v', 'ON_ERROR_STOP=1', '-v', 'shop=' + shop],
                         input=text, capture_output=True, text=True)
    if run.returncode:
        raise SystemExit(run.stderr)
    books = {}
    for line in run.stdout.splitlines():
        found = json.loads(line)
        books[found['book']] = sorted(json.dumps(row, sort_keys=True) for row in found['rows'])
    return books


def main():
    if len(sys.argv) != 2 or sys.argv[1].startswith('-'):
        raise SystemExit(__doc__)
    source, target = (read(os.environ[side], sys.argv[1]) for side in ('BOOKS_SOURCE', 'BOOKS_TARGET'))
    if not source['balances'] and not source['open obligations']:
        raise SystemExit(f'The source holds no books of {sys.argv[1]}')
    wrong = 0
    for book, rows in source.items():
        missing, added = set(rows) - set(target[book]), set(target[book]) - set(rows)
        for sign, found in (('only at the source', missing), ('only at the target', added)):
            for row in sorted(found):
                print(f'DIFFERENT {book}, {sign}: {row}')
        wrong += len(missing) + len(added)
        print(f'{book}: {len(rows)} at the source, {len(target[book])} at the target, {"equal" if not missing | added else "DIFFERENT"}')
    raise SystemExit(1 if wrong else 0)


if __name__ == '__main__':
    main()
