#!/usr/bin/env python3
"""Economic code asks one clock: `public.economic_now()` in SQL and `veyndo_core::economic_time` in Rust.

What a shop owes, holds, taxes and bills follows the calendar of the shop, and a private sandbox can have a clock of its own
(docs/adr/0004-economic-time.md). A direct clock call in that code, in a column default of a table of value or in a function of
the database would put one moment back on the system clock. This check fails on every such call that is not listed below with
its number and its reason; a listed call that is gone fails as well, so the lists stay true."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REFERENCE = 'fixtures/schema/reference.sql'
CLOCK = re.compile(r"(?i)(?<![\w.:])(?:pg_catalog\.)?(?:now|clock_timestamp|statement_timestamp|transaction_timestamp|timeofday)\(\)"
                   r"|\b(?:current_date|current_time(?:stamp)?|localtime(?:stamp)?)\b"
                   r"|\b(?:Utc|Local|SystemTime|OffsetDateTime)::now(?:_utc|_local)?\b"
                   r"|'(?:now|today|tomorrow|yesterday)'\s*::")
# Where holds, due dates, agreements, periods, tax dates, subscriptions, offers and quotes are decided.
ECONOMIC = ['crates/kernel/src', 'components/orders/src', 'components/inventory/src', 'components/checkout/src', 'components/b2b/src',
            'components/shipping/src', 'components/pricing/src', 'components/payments/src/domain/subscriptions.rs',
            'components/payments/src/domain/renewals.rs', 'components/payments/src/service/subscriptions.rs',
            'components/payments/src/store/subscriptions.rs', 'components/payments/src/store/settlement_splits.rs',
            'components/marketing/src/store/promotions.rs', 'components/marketing/src/store/facts.rs',
            'components/customers/src/store/rule_customers.rs', 'components/intelligence/src/service/scenarios',
            'src/modular_commerce.rs', 'src/modular_commerce', 'src/commerce', 'src/ports', 'src/payments/subscriptions.rs',
            'src/catalog_routes.rs', 'components/studio/src/store/reports.rs', 'components/intelligence/src/store/signals.rs',
            'components/intelligence/src/store/overview.sql']
CHANGED = 'when the row was written, for a person who looks at the record'
# File, number of direct calls, and why these stay on the system clock.
REAL = {
    'components/checkout/src/http/buyer_identity.rs': (4, 'the lifetime of a signed ticket'),
    'components/checkout/src/store/cart_signals.rs': (2, 'visits are counted on the day the visitor came'),
    'components/checkout/src/store/carts.rs': (1, 'completed carts are packed one day after they were written'),
    'components/checkout/src/store/handoffs.rs': (10, 'the lifetime of a signed ticket'),
    'components/customers/src/store/rule_customers.rs': (2, 'people sign in in real time'),
    'components/intelligence/src/store/signals.rs': (1, 'agent runs happen in real time'),
    'components/orders/src/store/customer_orders.rs': (1, 'when personal data was erased'),
    'components/orders/src/store/references.rs': (5, 'the operator counts the orders of live shops'),
    'components/orders/src/store/write_authority.rs': (1, CHANGED),
    'components/payments/src/store/settlement_splits.rs': (2, CHANGED),
    'components/payments/src/store/subscriptions.rs': (5, CHANGED),
    'components/pricing/src/service/price_job_worker.rs': (1, 'when a job of the shared worker took its prices'),
    'components/pricing/src/service/rates.rs': (1, 'exchange rates come from the real world and go stale there'),
    'components/pricing/src/types/currency.rs': (1, 'exchange rates come from the real world and go stale there'),
    'crates/kernel/src/store.rs': (3, 'the state of an effect in the outbox'),
    'crates/kernel/src/store/authority.rs': (8, 'approvals and mandates bind a person or an agent in real time'),
    'crates/kernel/src/store/deadlines.rs': (1, 'the shared worker looks for work of the shops on the system clock'),
    'crates/kernel/src/store/terms.rs': (2, 'the time that passed inside the transaction, to order terms written in one second'),
    'src/modular_commerce.rs': (1, 'how long a compilation took'),
}
# Column of a table of value whose default is the system clock, and why.
COLUMNS = {
    'agent_link_purchases': 'purchases of a personal agent count within real days',
    'agent_payment_approvals': 'approvals bind a person or an agent in real time',
    'agent_payments': 'a credential to pay with lives in real time',
    'b2b_approvals.created_at': 'approvals bind a person in real time',
    'capacity_pools.updated_at': CHANGED,
    'kernel_mandate_approvals': 'approvals bind a person or an agent in real time',
    'kernel_mandate_spend': 'the limits of a mandate count within real days',
    'kernel_mandates': 'a mandate binds a person or an agent in real time',
    'kernel_offers.created_at': 'when an offer version was published; no term is counted from it',
    'kernel_outbox_effects': 'the state of an effect in the outbox',
    'kernel_resource_pools.created_at': CHANGED,
    'order_settlement_splits.updated_at': CHANGED,
    'payment_attempts': 'a payment provider answers in real time',
    'payment_disputes': 'a payment provider sets the deadlines of a dispute in real time',
    'payment_jobs': 'a job of the shared worker',
    'payment_subscription_cycles.updated_at': CHANGED,
    'payment_subscriptions.updated_at': CHANGED,
    'products.created_at': 'when a product was entered; the newest come first',
}
# Tables that hold no value and decide when something happened to one that does.
HISTORY = ['kernel_agreement_acts', 'kernel_state_events', 'order_receipts']
# Functions of the database that read the system clock, and why.
FUNCTIONS = {
    'app_record_project': CHANGED, 'app_storage_accounting': CHANGED, 'order_document_accounting': CHANGED,
    'claim_resource_lease': 'a lease', 'cognitive_products_changed': 'the queue of the index', 'queue_vector_index': 'the queue of the index',
    'cognitive_relation_write': CHANGED, 'cognitive_source_changed': 'the queue of the index', 'intelligence_capture_clock': CHANGED,
    'economic_now': 'the source of economic time', 'sandbox_time': 'the source of economic time',
    'order_totals_rebuild_batch': 'progress of a rebuild', 'order_totals_rebuild_start': 'progress of a rebuild',
    'storefront_listing_rebuild': 'progress of a rebuild', 'veyndo_authenticated_scope': 'the lifetime of a signed ticket',
    'veyndo_move_leases': 'a lease', 'veyndo_rotate_scope_key': 'the lifetime of a key',
    'veyndo_shop_access': 'keys and mandates end in real time',
}


def source(path):
    """A source file without its comments and without its unit tests."""
    text = path.read_text()
    if path.suffix == '.sql':
        return re.sub(r'(?m)--.*$', '', text)
    return re.sub(r'(?m)^\s*//.*$', '', re.split(r'(?m)^#\[cfg\(test\)\]\nmod ', text)[0])


def files(root):
    for place in ECONOMIC:
        path = root / place
        found = sorted(path.rglob('*')) if path.is_dir() else [path] if path.is_file() else []
        yield from (file for file in found if file.suffix in ('.rs', '.sql') and file.stem != 'tests')


def defaults(schema):
    """`table.column` of every default that reads a clock directly."""
    for table, body in re.findall(r'(?ms)^CREATE TABLE public\.(\w+) \((.*?)^\);', schema):
        for line in body.splitlines():
            column = re.match(r'\s+"?(\w+)"? .*?\bDEFAULT\b(.*)', line)
            if column and CLOCK.search(column.group(2)):
                yield table, column.group(1)


def functions(schema):
    """Name of every function of the database that reads a clock directly."""
    for name, _, body in re.findall(r'(?ms)^CREATE FUNCTION public\.(\w+)\(.*?\bAS (\$\w*\$)(.*?)\2;', schema):
        if CLOCK.search(re.sub(r'(?m)--.*$', '', body)):
            yield name


def problems(root, real=None, columns=None, known=None):
    """Direct clock calls the lists do not name, and entries that name none any more."""
    real, columns, known = (listed if given is None else given for listed, given in ((REAL, real), (COLUMNS, columns), (FUNCTIONS, known)))
    wrong, seen = [], {}
    for path in files(root):
        calls = CLOCK.findall(source(path))
        if calls:
            seen[str(path.relative_to(root))] = len(calls)
    for file in sorted({*seen, *real}):
        found, (listed, _) = seen.get(file, 0), real.get(file, (0, ''))
        if found > listed:
            wrong.append(f'{file} asks the system clock {found} times and {listed} are listed: economic code asks public.economic_now() or veyndo_core::economic_time')
        elif found < listed:
            wrong.append(f'{file} asks the system clock {found} times and {listed} are listed: correct the list in scripts/economic_time.py')
    schema = (root / REFERENCE).read_text()
    value = {*json.loads((root / 'value-tables.json').read_text())['carries'], *HISTORY}
    used = set()
    for table, column in defaults(schema):
        reasons = {table, f'{table}.{column}'} & set(columns)
        used |= reasons
        if table in value and not reasons:
            wrong.append(f'{table}.{column} defaults to the system clock: use public.economic_now() or give the reason in scripts/economic_time.py')
    read = set(functions(schema))
    for name in sorted(read - set(known)):
        wrong.append(f'function {name} reads the system clock: use public.economic_now() or give the reason in scripts/economic_time.py')
    for name in sorted({*columns} - used | {*known} - read):
        wrong.append(f'{name} does not read the system clock any more: correct the list in scripts/economic_time.py')
    return wrong


def main():
    wrong = problems(ROOT)
    if wrong:
        raise SystemExit('\n'.join(wrong))
    print(f'PASS economic time: {sum(1 for _ in files(ROOT))} files ask one clock; {sum(count for count, _ in REAL.values())} calls in {len(REAL)} files, '
          f'{len(COLUMNS)} defaults and {len(FUNCTIONS)} functions stay on the system clock for a reason')


if __name__ == '__main__':
    main()
