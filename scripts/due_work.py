#!/usr/bin/env python3
"""What time makes due, done by worker processes over PostgreSQL and seen over HTTP: two workers close every billing period exactly once, a killed worker loses nothing, a busy shop holds up nobody, a step that stops shows its backlog, late obligations are marked once, and nothing is billed that is not owed; synthetic data only."""
from datetime import datetime, timedelta, timezone
import json
import os
import pathlib
import subprocess
import sys
import threading
import time
import uuid

import agreed_terms as base
from agreed_terms import SUFFIX, check, metered_plan, request, sql
from owed_flows import items, move, owed, publish, withdraw
from testing.database import psql, target
from testing.kernel_replay import differences, rebuild
from testing.late_service import late_service
from testing.published_sale import COMMERCE
from testing.runtime import ROOT, artifact_path, serve, stop
from testing.usage_agreement import bind, publish_tariff

WORKER = 'shop:worker'
TARIFF = {'unit': 'reading', 'baseMinor': 2900, 'includedUnits': 1000, 'minorPerUnit': 2}
TODAY = datetime.now(timezone.utc).date()


def day(back):
    return (TODAY - timedelta(days=back)).isoformat()


def until(what, probe, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = probe()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError(what)


class Worker:
    """A worker process of its own; it answers no HTTP."""

    started = 0
    processes = []

    def __init__(self):
        Worker.started += 1
        self.log = artifact_path(f'due-worker-{Worker.started}.log').open('w')
        env = {**base.ENV, 'PROCESS_ROLE': 'memory-worker', 'DB_POOL_MAX': '6'}
        self.process = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=env, stdout=self.log, stderr=self.log)
        Worker.processes.append(self.process)

    def kill(self):
        self.process.kill()
        self.process.wait(timeout=10)
        self.log.close()

    def stop(self):
        stop(self.process)
        self.log.close()


class Held:
    """A database session that keeps a lock until it is released."""

    def __init__(self, statement):
        self.name = f'held-{uuid.uuid4().hex[:8]}'
        self.session = subprocess.Popen(psql(*target(), '-XqAt', '-v', 'ON_ERROR_STOP=1'), text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.session.stdin.write(f"SET application_name='{self.name}';BEGIN;{statement};\nSELECT 'held';\n")
        self.session.stdin.flush()
        while self.session.stdout.readline().strip() != 'held':
            assert self.session.poll() is None, statement

    def waits(self):
        """Whether another session waits for this one."""
        return sql(f"SELECT count(*) FROM pg_stat_activity w WHERE EXISTS (SELECT 1 FROM pg_stat_activity h WHERE h.application_name='{self.name}' "
                   "AND h.pid = ANY(pg_blocking_pids(w.pid)))") != '0'

    def release(self):
        self.session.stdin.write('ROLLBACK;\n')
        self.session.stdin.close()
        self.session.wait(timeout=10)


def offer_usage(shop, plan):
    return publish_tariff(request, shop.auth, plan, TARIFF, period='day')


def owe(shop, agreement, days):
    """The time since `days` days ago has passed without anybody closing a period; a day is closed one day after its end."""
    sql(f"UPDATE kernel_billing_schedule SET period_key='{day(days)}', close_at=now()-interval '1 day', available_at=now() "
        f"WHERE tenant='{shop.tenant}' AND agreement_id='{kernel_id(shop, agreement)}'")


def kernel_id(shop, agreement):
    return shop.projection(agreement)['agreement']['id']


def closes(shop):
    """`{(agreement, period): [(actor, total)]}` from the history of the shop."""
    rows = json.loads(sql(f"SELECT coalesce(jsonb_agg(jsonb_build_array(agreement_id, payload->>'period_key', actor, (payload->>'total_minor')::bigint)), '[]') "
                          f"FROM kernel_state_events WHERE tenant='{shop.tenant}' AND event_type='meter.closed'"))
    found = {}
    for agreement, period, actor, total in rows:
        found.setdefault((agreement, period.rsplit(':', 1)[-1]), []).append((actor, total))
    return found


def records(shop):
    """The closed periods as the Studio lists them."""
    path, rows = COMMERCE + 'records/usage?state=rated&limit=100', []
    page = request(path, headers=shop.auth)
    rows += page['elements']
    assert page['total'] == len(rows), page['total']
    return rows


def events(shop, kind):
    return json.loads(sql(f"SELECT coalesce(jsonb_agg(data ORDER BY id), '[]') FROM outbox WHERE tenant='{shop.tenant}' AND kind='{kind}'"))


def waiting(shop):
    return int(sql(f"SELECT count(*) FROM kernel_billing_schedule WHERE tenant='{shop.tenant}' AND close_at <= now()"))


def verify_exactly_once(shop):
    """Two workers start on the same backlog of twelve agreements with three open days each."""
    published = offer_usage(shop, 'usage-plan')
    agreements = [f'meter-{n}-{SUFFIX}' for n in range(12)]
    for number, agreement in enumerate(agreements):
        bind(request, shop.auth, agreement, 'usage-plan', published)
    planned = json.loads(sql(f"SELECT jsonb_agg(DISTINCT period_key) FROM kernel_billing_schedule WHERE tenant='{shop.tenant}'"))
    terms = shop.projection(agreements[0])['agreed']['terms'][0]['terms']
    assert planned == [day(0)] and terms['billing'] == {'interval': 'day', 'closeAfterSecs': 86400}, (planned, terms)
    check('An agreement on a plan billed by day states its billing interval and has its first period planned')

    for number, agreement in enumerate(agreements):
        owe(shop, agreement, 4)
        for back in (4, 3, 2):
            shop.measure(agreement, day(back), 1000 + number * back)
    # A member closed one of the days before the shop did; the worker leaves that bill as it is.
    assert shop.close(agreements[0], day(3))['kernelTotalMinor'] == 2900
    workers = [Worker(), Worker()]
    try:
        until('The backlog was not closed', lambda: waiting(shop) == 0)
    finally:
        for worker in workers:
            worker.stop()
    names = {kernel_id(shop, agreement): number for number, agreement in enumerate(agreements)}
    done = closes(shop)
    assert len(done) == 36, len(done)
    members = 0
    for (agreement, period), bills in done.items():
        back = (TODAY - datetime.fromisoformat(period).date()).days
        assert len(bills) == 1 and bills[0][1] == 2900 + 2 * names[agreement] * back, (agreement, period, bills)
        members += bills[0][0] != WORKER
    assert members == 1, done
    receivable = int(sql(f"SELECT sum(debit_minor) FROM kernel_ledger_entries WHERE tenant='{shop.tenant}' AND debit_minor > 0"))
    assert receivable == sum(bills[0][1] for bills in done.values()), receivable
    told = events(shop, 'usage.period_closed')
    assert len(told) == 36 and sorted(event['closedBy'] for event in told) == ['member'] + ['shop'] * 35, told
    assert {(event['agreementId'], event['periodKey'].rsplit(':', 1)[-1]) for event in told} == set(done)
    listed = records(shop)
    assert sorted(row['closedBy'] for row in listed) == ['member'] + ['shop'] * 35, listed
    assert [row['subscriptionId'] for row in listed if row['closedBy'] == 'member'] == agreements[:1], listed
    assert all(event['totalMinor'] == done[event['agreementId'], event['periodKey'].rsplit(':', 1)[-1]][0][1] for event in told)
    assert not differences(rebuild(shop.tenant)), differences(rebuild(shop.tenant))
    check('Two workers close 35 due periods of 12 agreements exactly once with the agreed amounts; the ledger, the events, the list of the shop and the history agree, and the period a member closed stays theirs')
    return agreements


def verify_crash(shop, agreement):
    """A worker dies while it writes the bill of a period, and one dies after that, when it plans the next period."""
    before, kernel = closes(shop), kernel_id(shop, agreement)
    booked = sql(f"SELECT count(*) FROM kernel_ledger_transactions WHERE tenant='{shop.tenant}'")
    shop.measure(agreement, day(1), 1500)
    owe(shop, agreement, 1)
    # The bill ends with its event; the plan can be taken but not written while somebody shares its table.
    for table in ('outbox', 'kernel_billing_schedule'):
        held = Held(f'LOCK TABLE {table} IN SHARE MODE')
        worker = Worker()
        until(f'The worker never reached {table}', held.waits)
        worker.kill()
        held.release()
        until('The session of the killed worker is still open', lambda: sql(
            "SELECT count(*) FROM pg_locks WHERE relation='kernel_billing_schedule'::regclass AND mode='RowShareLock'") == '0')
        plan = sql(f"SELECT period_key FROM kernel_billing_schedule WHERE tenant='{shop.tenant}' AND agreement_id='{kernel}' AND close_at <= now()")
        assert closes(shop) == before and plan == day(1), (table, plan, closes(shop))
        assert sql(f"SELECT count(*) FROM kernel_ledger_transactions WHERE tenant='{shop.tenant}'") == booked, table
    worker = Worker()
    try:
        until('The period of the killed worker was not closed', lambda: waiting(shop) == 0)
    finally:
        worker.stop()
    assert closes(shop) == {**before, (kernel, day(1)): [(WORKER, 2900 + 2 * 500)]}, closes(shop)
    assert not differences(rebuild(shop.tenant))
    check('A worker killed while it writes a bill or between the bill and the next plan leaves nothing half done; the next one closes the period once')


def work_off(shop, what):
    """Close everything that is due, each period at the first attempt."""
    def closed():
        failed = sql(f"SELECT string_agg(period_key||': '||last_error, '; ') FROM kernel_billing_schedule WHERE tenant='{shop.tenant}' AND attempts > 0")
        assert not failed, (what, failed)
        return waiting(shop) == 0

    worker = Worker()
    try:
        until(what, closed)
    finally:
        worker.stop()


def verify_keys(shop):
    """Usage goes only where a bill will find it."""
    published = offer_usage(shop, 'usage-plan')
    bind(request, shop.auth, 'by-day', 'usage-plan', published)
    reading = {'subscriptionId': 'by-day', 'source': 'meter-1', 'meterUnit': 'reading', 'quantity': 5000}
    record = lambda period, expected: request(COMMERCE + 'metering/record', {**reading, 'externalEventId': str(uuid.uuid4()), 'periodKey': period}, shop.auth, expected)
    for other in (day(0)[:7], 'today'):
        assert 'billed by day' in json.dumps(record(other, 400)), other
        assert 'billed by day' in json.dumps(shop.close('by-day', other, 400)), other
    owe(shop, 'by-day', 2)
    record(day(2), 200)
    work_off(shop, 'The day was not closed')
    # Nobody measured anything on the earlier day, and it is over for the agreement all the same.
    for late in (day(2), day(3)):
        assert 'is closed' in json.dumps(record(late, 409)), late
    assert closes(shop) == {(kernel_id(shop, 'by-day'), day(2)): [(WORKER, 2900 + 2 * 4000)]}, closes(shop)
    check('An agreement billed by day takes usage and closes only for days it still bills, so no usage waits for a bill that never comes')


def subscribe(shop, order, name):
    """A subscription the order started. Only its name matters here, so its payment contract is left out."""
    sql("SET session_replication_role=replica; INSERT INTO payment_subscriptions(tenant,id,customer_id,instrument_id,consent_id,initial_order_id,"
        "initial_attempt_id,product_id,plan,status,amount_minor,currency,currency_scale,interval_unit,interval_count,current_period_start,current_period_end) "
        f"VALUES('{shop.tenant}','{name}','c','i','k','{order}','{name}','p','{{}}','active',100,'EUR',2,'month',1,now(),now()+interval '1 month')")


def verify_several_meters(shop):
    """Readings of an order's subscriptions arrive while the shop closes its periods."""
    sku = shop.product(119.0)
    order = shop.buy([metered_plan(shop, sku, 'water', '1.0.0', 2, period='day')], 'meters')['id']
    meters = ('meter-a', 'meter-b', 'meter-c')
    for meter in meters:
        subscribe(shop, order, meter)
    owe(shop, order, 9)
    for back in range(9, 1, -1):
        for meter in meters[:2]:
            shop.measure(meter, day(back), 10)
    over, refused, taken = threading.Event(), [], []

    def feed(meter, source):
        number = 0
        while not over.is_set():
            number += 1
            try:
                request(COMMERCE + 'metering/record', {'subscriptionId': meter, 'externalEventId': f'{source}-{number}', 'source': 'meter-1',
                                                      'meterUnit': 'reading', 'quantity': 1, 'periodKey': day(0)}, shop.auth)
                taken.append(meter)
            except AssertionError as problem:
                refused.append(problem.args[0])

    feeders = [threading.Thread(target=feed, args=(meters[n % 2], n)) for n in range(4)]
    for feeder in feeders:
        feeder.start()
    try:
        work_off(shop, 'The readings of another subscription stopped the close')
    finally:
        over.set()
        for feeder in feeders:
            feeder.join()
    assert taken and not refused, refused[:3]
    bills = closes(shop)
    assert len(bills) == 8 and all(sorted(found) == [(WORKER, 2900)] * 2 for found in bills.values()), bills
    late = {'subscriptionId': meters[2], 'externalEventId': 'first', 'source': 'meter-1', 'meterUnit': 'reading', 'quantity': 1, 'periodKey': day(3)}
    assert 'is closed' in json.dumps(request(COMMERCE + 'metering/record', late, shop.auth, 409))
    check(f'While {len(taken)} readings arrive for two subscriptions of an order, the shop closes 8 days for both at the first attempt and refuses none of the readings')


def verify_owed_only(shop):
    """A cancelled order costs nothing it did not use, and a meter that waits for the goods costs nothing before."""
    line = metered_plan(shop, shop.product(119.0), 'water', '1.0.0', 2, period='day')
    unused, used = (shop.buy([line], label)['id'] for label in ('unused', 'used'))
    shop.measure(used, day(0), 1500)
    for order in (unused, used):
        move(shop, order, 'order', 'cancelled')
        owe(shop, order, 0)
    work_off(shop, 'The day of the cancellation was not worked off')
    assert closes(shop) == {(kernel_id(shop, used), day(0)): [(WORKER, 2900 + 2 * 500)]}, closes(shop)
    planned = json.loads(sql(f"SELECT coalesce(jsonb_agg(agreement_id), '[]') FROM kernel_billing_schedule WHERE tenant='{shop.tenant}'"))
    assert kernel_id(shop, unused) not in planned, planned
    check('An order cancelled without usage is billed nothing and has no further period; usage measured before the cancellation is billed')

    # The withdrawn order runs on until its money is back.
    unused, used = (shop.buy([line], label)['id'] for label in ('left', 'left-used'))
    shop.measure(used, day(0), 1500)
    for order in (unused, used):
        move(shop, order, 'payment', 'paid')
        withdraw(shop, order)
        assert request(f'/api/merchant/orders/{order}', headers=shop.auth)['state'] == 'placed'
        owe(shop, order, 0)
    work_off(shop, 'The day of the withdrawal was not worked off')
    bills = {order: closes(shop).get((kernel_id(shop, order), day(0))) for order in (unused, used)}
    assert bills == {unused: None, used: [(WORKER, 2900 + 2 * 500)]}, bills
    planned = json.loads(sql(f"SELECT coalesce(jsonb_agg(agreement_id), '[]') FROM kernel_billing_schedule WHERE tenant='{shop.tenant}'"))
    assert kernel_id(shop, unused) not in planned, planned
    check('An order whose whole contract was withdrawn costs nothing it did not use and has no further period, also while its money is still out')

    goods, meter = shop.product(25.0), shop.product(10.0)
    parts = [{'id': 'physical-goods', 'version': '1.0.0', 'products': {'goods-delivery': goods}},
             {'id': 'usage-billing', 'version': '1.0.0', 'products': {'usage-meter': meter}, 'tariffs': {'usage-meter': TARIFF},
              'billingPeriods': {'usage-meter': 'day'}}]
    device = publish(shop, 'device', parts, [{'kind': 'depends_on', 'from': 'physical-goods', 'to': 'usage-billing'}])
    order = shop.buy(items(shop, device), 'device')['id']
    agreement = kernel_id(shop, order)
    assert owed(shop, order)['usage-billing:usage-meter'] == 'pending', owed(shop, order)
    owe(shop, order, 3)
    work_off(shop, 'The days before the delivery were not passed')
    assert not [period for owner, period in closes(shop) if owner == agreement], closes(shop)
    assert sql(f"SELECT period_key FROM kernel_billing_schedule WHERE tenant='{shop.tenant}' AND agreement_id='{agreement}'") == day(1)
    move(shop, order, 'payment', 'paid')
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    owe(shop, order, 1)
    work_off(shop, 'The day before the delivery was not passed')
    owe(shop, order, 0)
    work_off(shop, 'The day of the delivery was not closed')
    assert [(period, bills) for (owner, period), bills in closes(shop).items() if owner == agreement] == [(day(0), [(WORKER, 2900)])], closes(shop)
    check('A meter that waits for the delivery is billed from the day of the delivery on; the days before cost nothing')


def verify_turns_and_backlog(busy, other, operator):
    """Somebody works on every agreement of one shop; the other shops are served all the same, and the shop sees what waits."""
    for shop, count in ((busy, 30), (other, 1)):
        published = offer_usage(shop, 'usage-plan')
        for number in range(count):
            bind(request, shop.auth, f'plan-{number}', 'usage-plan', published)
            owe(shop, f'plan-{number}', 1)
    held = Held(f"SELECT 1 FROM kernel_agreements WHERE tenant='{busy.tenant}' FOR UPDATE")
    worker = Worker()
    started = time.monotonic()
    until('The other shop waited for the busy one', lambda: waiting(other) == 0, 30)
    passed = time.monotonic() - started
    assert not closes(busy) and waiting(busy) == 30, waiting(busy)
    check(f'A shop whose 30 agreements are all locked holds up no other: the other shop was served after {passed:.1f} s')

    until('No attempt was noted', lambda: sql(
        f"SELECT count(*) FROM kernel_billing_schedule WHERE tenant='{busy.tenant}' AND attempts > 0 AND last_error IS NOT NULL") != '0')
    health = request('/api/merchant/health', headers=busy.auth)
    assert health['due']['billingPeriods']['due'] == 30 and health['due']['billingPeriods']['oldestSeconds'] >= 86400, health['due']
    assert health['due']['billingError'], health['due']
    warning = next(item for item in health['warnings'] if item['kind'] == 'billingPeriods')
    assert warning['severity'] == 'critical', warning
    assert request('/api/merchant/health', headers=other.auth)['due']['billingPeriods']['due'] == 0
    backlogs = request('/api/platform/backlogs', headers=operator)
    assert backlogs['due']['billingPeriods']['due'] == 30, backlogs['due']
    metrics = request('/api/platform/outbox?format=prometheus', headers=operator)['text'].splitlines()
    assert 'veyndo_due_work_pending{step="billing_periods"} 30' in metrics, [line for line in metrics if 'due_work' in line]
    check('The stopped step shows its backlog, its age and the reason in the health of that shop only, in the operator backlogs and in the metrics')

    held.release()
    sql(f"UPDATE kernel_billing_schedule SET available_at=now() WHERE tenant='{busy.tenant}' AND close_at <= now()")
    try:
        until('The backlog was not worked off', lambda: waiting(busy) == 0)
    finally:
        worker.stop()
    assert len(closes(busy)) == 30 and all(len(bills) == 1 for bills in closes(busy).values())
    health = request('/api/merchant/health', headers=busy.auth)
    assert health['due']['billingPeriods']['due'] == 0 and not [w for w in health['warnings'] if w['kind'] == 'billingPeriods'], health
    check('Once the agreements are free the backlog is worked off and the warning is gone')


def verify_overdue(shop):
    """One obligation is due at once, one later and one waits for another."""
    made = late_service(shop, 2)
    # A due moment is a whole second and lies up to half a second after the commit.
    time.sleep(1)
    health = request('/api/merchant/health', headers=shop.auth)['due']['overdueMarks']
    assert health['due'] == 2, health
    workers = [Worker(), Worker()]
    try:
        until('Nobody marked the late obligations', lambda: len(events(shop, 'obligation.overdue')) >= 2)
        # The next pass of both finds nothing new.
        time.sleep(3)
    finally:
        for worker in workers:
            worker.stop()
    told = events(shop, 'obligation.overdue')
    assert sorted((event['agreementId'], event['nodeKey'], event['step'], event['orderId']) for event in told) == sorted(
        (agreement, 'perform', 'veyndo:service:perform', None) for agreement in made), told
    history = json.loads(sql(f"SELECT jsonb_agg(actor) FROM kernel_state_events WHERE tenant='{shop.tenant}' AND event_type='obligation.overdue'"))
    assert history == [WORKER, WORKER], history
    steps = {step['nodeKey']: step for step in request(f'{COMMERCE}orders/{made[0]}/obligations', headers=shop.auth)['obligations']}
    assert steps['perform']['overdueAt'] >= steps['perform']['dueAt'], steps['perform']
    assert [key for key, step in steps.items() if step['overdueAt']] == ['perform'], steps
    assert request('/api/merchant/health', headers=shop.auth)['due']['overdueMarks']['due'] == 0
    assert len(events(shop, 'agreement.committed')) == 2, events(shop, 'agreement.committed')
    assert not differences(rebuild(shop.tenant)), differences(rebuild(shop.tenant))
    check('Two workers mark an obligation overdue once, in the name of the shop, and only when it is its turn; the event names agreement and step')


def main():
    with artifact_path('due-work-server.log').open('w') as log:
        server = serve({**base.ENV, 'PROCESS_ROLE': 'http'}, base.BASE, log)
        try:
            shops = {label: base.Shop(f'due-{label}') for label in ('meters', 'keys', 'several', 'owed', 'busy', 'other', 'late')}
            account = request('/api/auth/register', {'name': 'Operator', 'email': f'due-operator-{SUFFIX}@example.test', 'password': 'Synthetic-terms-2026!',
                                                     'workspaceId': f'due-operator-{SUFFIX}', 'workspaceName': 'Operator'})
            container, _, database = target()
            subprocess.run([sys.executable, str(pathlib.Path(__file__).parent / 'platform_admin.py'), 'grant', '--email', account['user']['email'],
                            '--container', container, '--database', database], check=True)
            agreements = verify_exactly_once(shops['meters'])
            verify_crash(shops['meters'], agreements[0])
            verify_keys(shops['keys'])
            verify_several_meters(shops['several'])
            verify_owed_only(shops['owed'])
            verify_turns_and_backlog(shops['busy'], shops['other'], {'Authorization': 'Bearer ' + account['token']})
            verify_overdue(shops['late'])
        finally:
            # A check that fails leaves no worker running.
            for process in Worker.processes:
                if process.poll() is None:
                    stop(process)
            stop(server)


if __name__ == '__main__':
    main()
