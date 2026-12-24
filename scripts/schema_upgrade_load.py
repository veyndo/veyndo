#!/usr/bin/env python3
"""The migration job beside a shop that is selling: the previous release serves with restricted logins while the new binary migrates its
database, several clients send carts, orders, payments, product edits and stock changes over HTTP the whole time, and other sessions hold
transactions open on tables the job needs.

The job gives its place in the queue of a table up after two seconds at most, so no request waits longer than `LIMIT`. The run measures every
request and prints the longest wait, the answers that were errors at first and how often the job gave way. A plain `LOCK TABLE` without a limit
shows first that the measurement notices a queue. Then follow a job killed inside a concurrent index build and between two steps, a session that
waits for the job while the job waits for it, a lock that is never released, a job killed while it waits in a transaction, and a job that gets
through a held table, a held fence and a held grant, and a setup beside a provisioning. At the end the schema equals the fresh installation, every order, payment and stock change
a client was told about is in the database once, and the new release delivers, completes and books every order. It also goes on while every
table gets a new column, as the next upgrade may add one.

A second database shows that each migration of several steps can be started again after every one of its steps.
"""
import argparse
import difflib
import hashlib
import os
import re
import signal
import subprocess
import sys
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from schema_baseline import REFERENCE  # noqa: E402
from schema_upgrade import Server, build, git, previous_release, schema_only  # noqa: E402
from testing.database import client  # noqa: E402
from testing.installation import Installation, container, psql_run, until  # noqa: E402
from testing.runtime import ROOT, artifact_path  # noqa: E402
from testing.selling_shop import SellingShop, told, troubles  # noqa: E402

# The longest a client may wait for one answer while a job runs. The job stands in a queue for at most 2 s; the rest is what a request
# takes on a busy machine, or a second attempt that meets the same request.
LIMIT = 6.0
# How long the uncontrolled lock of the negative control waits; longer than LIMIT, shorter than the 10 s a request waits for a lock.
UNLIMITED = 8.0
SETUP_LOCK = 7193511
checks = []


def passed(text):
    checks.append(text)
    print('PASS', text, flush=True)


class Holder:
    """A session that keeps a transaction open, as a report or a forgotten console does."""

    def __init__(self, host, statement, login=None):
        url = host.url(login) if login else os.environ['DATABASE_URL'].rsplit('/', 1)[0] + '/' + host.database
        self.session = subprocess.Popen([*client(url), '-XqAt', '-v', 'ON_ERROR_STOP=1'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.tell('BEGIN; ' + statement + "; SELECT 'held:' || pg_backend_pid();")
        self.pid = int(self.answer('held:'))

    def tell(self, text):
        self.session.stdin.write(text + '\n')
        self.session.stdin.flush()

    def answer(self, mark):
        for line in self.session.stdout:
            if line.startswith(mark):
                return line.removeprefix(mark)
        raise AssertionError('The session was ended before it said ' + mark)

    def release(self):
        if self.session.poll() is None:
            self.session.communicate('ROLLBACK;\n', timeout=30)


class Job:
    """One run of the new binary's `BOOTSTRAP_MODE=migrate`, or of a command of the setup."""

    def __init__(self, host, binary, name, seconds, *command):
        self.path = artifact_path(f'schema-upgrade/load-{name}.log')
        self.begun = time.monotonic()
        with self.path.open('w') as log:
            self.process = subprocess.Popen([str(binary), *command], cwd=ROOT, env=host.job_env(BOOTSTRAP_LOCK_SECONDS=str(seconds)), stdout=log, stderr=log)

    def log(self):
        return self.path.read_text()

    def gave_way(self, what=''):
        return [line for line in self.log().splitlines() if line.startswith(what) and 'gave its place up' in line]

    def running(self, what, probe, seconds=120):
        def look():
            assert self.process.poll() is None, (what, self.log()[-3000:])
            return probe()
        return until(what, look, seconds)

    def kill(self):
        assert self.process.poll() is None, self.log()[-3000:]
        self.process.send_signal(signal.SIGKILL)
        self.process.wait()

    def ended(self, seconds=600):
        code = self.process.wait(timeout=seconds)
        self.took = time.monotonic() - self.begun
        return code


def recorded(host):
    return set(host.sql('SELECT version FROM commerce_migrations').splitlines())


def index_state(host, *names):
    """`{name: complete}` of the indexes that exist."""
    listed = ','.join(f"'{name}'" for name in names)
    found = host.sql(f'SELECT c.relname, i.indisvalid FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid WHERE c.relname IN ({listed})')
    return {name: valid == 't' for name, valid in (line.split('|') for line in found.splitlines())}


def waits_for(host, table):
    """The job stands in the queue of a table it wants for itself."""
    return host.sql(f"SELECT count(*) FROM pg_locks WHERE relation='{table}'::regclass AND mode='AccessExclusiveLock' AND NOT granted") == '1'


def rights(host):
    """What the logins of the serving release may do with each table, view and sequence."""
    names = ','.join(f"'{host.roles[role]}'" for role in ('runtime', 'tenant', 'connector'))
    return set(host.sql(f"""SELECT r.rolname,c.relname,string_agg(a.privilege_type,',' ORDER BY a.privilege_type) FROM pg_class c
        CROSS JOIN LATERAL aclexplode(c.relacl) a JOIN pg_roles r ON r.oid=a.grantee
        WHERE c.relnamespace='public'::regnamespace AND r.rolname IN ({names}) GROUP BY 1,2""").splitlines())


def session_gone(host):
    """A killed job leaves nothing behind that still holds or waits for a lock."""
    begun = time.monotonic()
    until('the session of the killed job to end', lambda: host.sql(
        f"SELECT count(*) FROM pg_locks l WHERE l.locktype='advisory' AND l.objid={SETUP_LOCK} AND l.database=(SELECT oid FROM pg_database "
        "WHERE datname=current_database())") == '0', 20)
    return time.monotonic() - begun


def within_limit(shop, begun, what, limit=LIMIT):
    """No request of a span waited longer than the limit, and every client got its answer."""
    samples = shop.between(begun, time.monotonic())
    longest = max(sample.took for sample in samples)
    print(f'MEASURED {what}: {told(samples)}', flush=True)
    for trouble, count in troubles(samples).most_common():
        print(f'  sent again {count} times: {trouble}', flush=True)
    assert longest <= limit, (what, longest)
    assert not shop.lost, shop.lost[:5]
    return longest


def without_a_limit(host, shop):
    """The negative control: the same queue without the limits of the job."""
    begun = time.monotonic()
    report = Holder(host, 'LOCK TABLE carts IN ACCESS SHARE MODE')
    change = subprocess.Popen([*client(os.environ['DATABASE_URL'].rsplit('/', 1)[0] + '/' + host.database), '-XqAt', '-c',
                               'BEGIN; LOCK TABLE carts IN ACCESS EXCLUSIVE MODE; ROLLBACK;'])
    time.sleep(UNLIMITED)
    report.release()
    assert change.wait(timeout=30) == 0
    shop.settled()
    samples = shop.between(begun, time.monotonic())
    longest = max(sample.took for sample in samples)
    print(f'MEASURED a lock without a limit: {told(samples)}', flush=True)
    assert longest > LIMIT, longest
    passed(f'Negative control: behind a table lock that waits without a limit a request waits {longest:.1f} s, more than the {LIMIT:.0f} s allowed here')


def killed_in_an_index_build(host, shop, binary):
    begun = time.monotonic()
    writer = Holder(host, 'LOCK TABLE order_entitlements IN ROW EXCLUSIVE MODE')
    try:
        job = Job(host, binary, 'killed-in-index', 120)
        job.running('the build of an index to wait for the open transaction', lambda: index_state(host, 'order_entitlements_page') == {'order_entitlements_page': False}
                    and 'order_entitlements' in job.log())
        said = [line for line in job.log().splitlines() if 'orders/0026-record-pages' in line][-1]
        assert re.search(r'step \d+ of \d+ waits for transactions older than its index on order_entitlements, behind process ' + str(writer.pid), said), said
        job.kill()
        let_go = session_gone(host)
    finally:
        writer.release()
    done, indexes = recorded(host), index_state(host, 'order_rentals_page', 'order_rentals_order', 'order_entitlements_page')
    assert 'inventory/0026-record-pages' in done and 'orders/0026-record-pages' not in done, sorted(done)[-5:]
    assert indexes == {'order_rentals_page': True, 'order_rentals_order': True, 'order_entitlements_page': False}, indexes
    within_limit(shop, begun, 'a job killed inside a concurrent index build')
    passed(f'A job killed with SIGKILL inside a concurrent build leaves its finished steps, one unfinished index and no session ({let_go:.1f} s later); '
           'the migration is not recorded')


def never_released(host, shop, binary):
    """The same job first meets a session that waits for it in turn: the job steps back, and builds its index anew."""
    begun, seconds = time.monotonic(), 25
    writer = Holder(host, 'LOCK TABLE usage_measurements IN ROW EXCLUSIVE MODE')
    report = Holder(host, 'SELECT count(*) FROM kernel_obligations', 'system')
    try:
        job = Job(host, binary, 'never-released', seconds)
        job.running('the build of an index to wait', lambda: 'behind process ' + str(writer.pid) in job.log())
        assert index_state(host, 'order_entitlements_page', 'usage_measurements_period_page') == {
            'order_entitlements_page': True, 'usage_measurements_period_page': False}
        writer.tell('LOCK TABLE usage_measurements IN SHARE MODE;')
        job.running('the job to step back', lambda: job.gave_way('Migration pricing/0027-usage-period-pages, step 2 of 2'))
        stepped_back = job.gave_way()[0]
        assert f'behind process {writer.pid}' in stepped_back and 'which waits for this setup in turn' in stepped_back, stepped_back
        assert index_state(host, 'usage_measurements_period_page') == {'usage_measurements_period_page': False}
        assert writer.session.poll() is None
        writer.release()
        code = job.ended()
        log, done = job.log(), recorded(host)
        assert code not in (0, 101) and code > 0 and 'panicked' not in log, (code, log[-2000:])
        *_, last = log.strip().splitlines()
        assert last.startswith(f'Setup stopped. Migration core/0029-kernel-deadlines, step 1 of 3 got no lock within the {seconds} s of BOOTSTRAP_LOCK_SECONDS.'), last
        assert re.search(rf'table kernel_obligations \(AccessExclusiveLock\), behind process {report.pid} \(idle in transaction, transaction open for \d+ s\)', last), last
        assert log.count('Setup stopped') == 1 and 'SELECT count' not in log, log[-2000:]
        assert job.took >= seconds - 5, (job.took, seconds)
        assert 'orders/0026-record-pages' in done and 'apps/0028-release-evidence' in done and 'core/0029-kernel-deadlines' not in done, sorted(done)[-5:]
        assert index_state(host, 'usage_measurements_period_page') == {'usage_measurements_period_page': True}
        bought = len(shop.orders)
        until('the previous release to sell on', lambda: len(shop.orders) > bought + 5)
    finally:
        writer.release()
        report.release()
    within_limit(shop, begun, 'a lock that is never released')
    passed('A job that builds an index steps back from a session that waits for it in turn, and builds the index anew')
    print('LOG', stepped_back, flush=True)
    passed(f'A lock that is never released ends the job after {job.took:.0f} s with exit code {code} and one sentence that names the migration, the table and the '
           'session; what it finished is recorded, the index the killed job left is complete, and the previous release goes on selling')
    print('LOG', last, flush=True)


def killed_while_waiting(host, shop, binary):
    begun = time.monotonic()
    report = Holder(host, 'SELECT count(*) FROM kernel_obligations', 'system')
    before = recorded(host)
    try:
        job = Job(host, binary, 'killed-while-waiting', 600)
        job.running('the job to give way', lambda: job.gave_way('Migration core/0029-kernel-deadlines'))
        # Inside the next attempt, so that a statement is under way when its client disappears.
        job.running('the job to stand in the queue again', lambda: waits_for(host, 'kernel_obligations'))
        job.kill()
        let_go = session_gone(host)
    finally:
        report.release()
    assert recorded(host) == before, recorded(host) - before
    assert host.sql("SELECT count(*) FROM information_schema.columns WHERE table_name='kernel_obligations' AND column_name='overdue_at'") == '0'
    within_limit(shop, begun, 'a job killed while it waits')
    passed(f'A job killed while its transaction waits leaves nothing of it, and its session is gone {let_go:.1f} s later')


def gets_through(host, shop, binary):
    """A table a migration changes, a table that gets its fence and a table that is granted are held in turn; each is let go once the job gave way.
    The job loses its second connection on the way. The session at the table that gets its fence takes the locks of a purchase, which locks its
    products first and writes them later: it must get the second one although the job stands in the queue."""
    begun = time.monotonic()
    first = 'Migration core/0029-kernel-deadlines', 'The shop fence of products', 'The grants of ' + host.roles['runtime']
    held = report, purchase, _ = [
        Holder(host, 'SELECT count(*) FROM kernel_obligations', 'system'),
        Holder(host, 'LOCK TABLE products IN ROW SHARE MODE'),
        Holder(host, f'GRANT SELECT ON public.languages TO {host.roles["connector"]}')]
    try:
        job = Job(host, binary, 'gets-through', 600)
        job.running('the job to give way', lambda: job.gave_way(first[0]))
        assert host.sql(f"""SELECT count(pg_terminate_backend(a.pid)) FROM pg_stat_activity a WHERE a.usename='{host.roles['owner']}'
            AND NOT EXISTS (SELECT 1 FROM pg_locks l WHERE l.pid=a.pid AND l.locktype='advisory' AND l.objid={SETUP_LOCK})""") == '1'
        for what, holder in zip(first, held):
            job.running(what + ' to give way twice', lambda what=what: len(job.gave_way(what)) >= 2)
            if holder is purchase:
                job.running('the job to stand in the queue again', lambda: waits_for(host, 'products'))
                purchase.tell("LOCK TABLE products IN ROW EXCLUSIVE MODE; SELECT 'may write';")
                purchase.answer('may write')
            early = rights(host)
            holder.release()
        assert f'table kernel_obligations (AccessExclusiveLock), behind process {report.pid}' in job.gave_way(first[0])[1], job.gave_way(first[0])
        assert job.ended() == 0, job.log()[-3000:]
        # The migrations gave each new table the rights the grants at the end give: neither a table nor a right is missing or added.
        assert early and early == rights(host), sorted(early ^ rights(host))[:10]
    finally:
        for holder in held:
            holder.release()
    retries = len(job.gave_way())
    assert 'Migration-only setup complete' in job.log() and f'gave way to the running release {retries} times' in job.log(), job.log()[-3000:]
    longest = within_limit(shop, begun, 'a job that gets through')
    passed(f'The job gets through a held table, a held fence and a held grant in {job.took:.0f} s: it gave its place up {retries} times and no request waited longer than {longest:.1f} s')
    passed('A purchase that has locked its product writes it while the job waits for that table, and a job that lost its second connection opens another one')
    for what in first:
        print('LOG', job.gave_way(what)[0], flush=True)


def same_schema(database, roles):
    kept = schema_only(container(), 'commerce', database, tuple(roles))
    reference = REFERENCE.read_text().split('\n\n-- rows\n', 1)[0].removeprefix('-- schema\n').strip()
    if kept != reference:
        diff = ''.join(difflib.unified_diff(reference.splitlines(True), kept.splitlines(True), 'fresh install', 'upgraded', n=1))
        artifact_path('schema-upgrade/load-schema.diff').write_text(diff)
        raise AssertionError('Upgraded schema differs from the fresh installation:\n' + diff[:8000])
    assert psql_run('SELECT count(*) FROM pg_index WHERE NOT indisvalid', database) == '0'


def complete(host, shop):
    """What the clients were told against what the database holds."""
    tenant = f"tenant='{shop.id}'"
    orders = dict(line.split('|') for line in host.sql(f"SELECT id, data->>'totalMinor' FROM orders WHERE {tenant}").splitlines())
    assert {id: int(total) for id, total in orders.items()} == shop.orders, (len(orders), len(shop.orders))
    paid = set(host.sql(f"SELECT id FROM orders WHERE {tenant} AND data->'payment'->>'state'='paid'").splitlines())
    assert paid == shop.paid == set(shop.orders), (len(paid), len(shop.paid), len(shop.orders))
    stock = {label: int(host.sql(f"SELECT stock FROM products WHERE {tenant} AND id='{sku}'")) for label, sku in shop.products.items()}
    expected = {label: count - shop.sold[label] + shop.counted[label] for label, count in shop.stock.items()}
    assert stock == expected, (stock, expected)
    assert float(host.sql(f"SELECT price_decimal FROM products WHERE {tenant} AND id='{shop.products['sign']}'")) == shop.price
    agreements = host.sql(f"SELECT idempotency_key FROM kernel_agreements WHERE {tenant} AND idempotency_key LIKE 'checkout:order:%'").splitlines()
    assert sorted(agreements) == sorted('checkout:order:' + order for order in shop.orders), (len(agreements), len(shop.orders))
    assert host.sql(f'SELECT count(*) FROM kernel_agreements a WHERE a.{tenant} AND NOT EXISTS (SELECT 1 FROM kernel_agreement_names n '
                    'WHERE n.tenant=a.tenant AND n.agreement_id=a.id)') == '0'
    passed(f'{len(orders)} orders over {sum(shop.orders.values()) / 100:.2f} EUR are there once, each paid and with its agreement, and the stock is what '
           f'was sold and counted: {sum(shop.sold.values())} pieces out, {sum(shop.counted.values())} in')


def one_after_the_other(host, binary):
    """A setup and a provisioning that meet at the same grants: PostgreSQL ends one of two sessions that change the rights on one table."""
    console = Holder(host, f'GRANT SELECT ON public.languages TO {host.roles["connector"]}')
    try:
        both = [Job(host, binary, 'one-setup', 60), Job(host, binary, 'one-provisioning', 60, '--provision')]
        both[0].running('both to wait', lambda: host.sql(
            "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND application_name<>'psql' AND wait_event_type='Lock' AND usename='" + host.roles['owner'] + "'") == '2')
        console.release()
        assert [job.ended() for job in both] == [0, 0], [job.log()[-600:] for job in both]
    finally:
        console.release()
    passed('A setup and a provisioning started together both finish, one after the other')


def waiting_events(host):
    """Committed events of the shop that no worker has handled yet."""
    return int(host.sql('SELECT count(*) FROM outbox WHERE delivered_at IS NULL AND dead_letter_at IS NULL AND available_at<=now()'))


def goes_on(host, shop, binary):
    """The new release takes over: it reads and sells, handles the events that wait, and brings every order to its end."""
    host.stop()
    said = Path(host.log.name).read_text()
    assert 'permission denied' not in said, re.findall('permission denied.*', said)[:3]
    events = waiting_events(host)
    host.binary = binary
    host.start()
    shop.done.clear()

    def trade():
        shop.buy()
        shop.close()
        assert host.call('/api/merchant/products?limit=5', headers=shop.owner)
        begun = time.monotonic()
        until('the new release to handle every event', lambda: waiting_events(host) == 0, 180)
        return time.monotonic() - begun
    took = trade()
    passed(f'The new release sells on and handles the {events} events the previous one left within {took:.0f} s')
    # What the next upgrade may do to this release: a new column on any table, while every connection keeps its prepared statements.
    host.sql("""DO $$ DECLARE t name; BEGIN
        FOR t IN SELECT relname FROM pg_class WHERE relnamespace='public'::regnamespace AND relkind='r' LOOP
            EXECUTE format('ALTER TABLE public.%I ADD COLUMN of_a_later_release text',t); COMMIT;
        END LOOP; END $$;""")
    for _ in range(3):
        trade()
    said = Path(host.log.name).read_text()[len(said):]
    assert 'cached plan must not change' not in said, re.findall(r'outbox_projection_failed.*|cached plan must not change.*', said)[:3]
    passed('The new release sells, lists products, handles events and asks for tasks while every table gets a new column, as the next upgrade may add one')

    def finish(order):
        for kind, state in (('order', 'in_progress'), ('delivery', 'shipped'), ('delivery', 'delivered'), ('order', 'completed')):
            seen = host.call('/api/merchant/orders/' + order, headers=shop.owner)
            seen = host.call(f'/api/merchant/orders/{order}/transition', {'kind': kind, 'state': state, 'revision': seen['revision']}, shop.owner)
        return seen['state'] == 'completed' and seen['workflow']['openObligations'] == [] and seen['money']['minor'] == shop.orders[order]
    with ThreadPoolExecutor(4) as people:
        assert all(people.map(finish, shop.orders))
    booked = host.sql(f"""SELECT c.account_kind, sum(e.debit_minor-e.credit_minor), count(DISTINCT x.agreement_id), count(*) FILTER (WHERE e.debit_minor>0)
        FROM kernel_ledger_transactions x JOIN kernel_ledger_entries e ON e.tenant=x.tenant AND e.transaction_id=x.id
        JOIN kernel_ledger_accounts c ON c.tenant=e.tenant AND c.id=e.account_id WHERE x.tenant='{shop.id}' GROUP BY 1 ORDER BY 1""").splitlines()
    total, orders = sum(shop.orders.values()), len(shop.orders)
    assert booked == [f'cash|{total}|{orders}|{orders}', f'receivable|0|{orders}|{orders}', f'revenue|-{total}|{orders}|0'], booked
    passed(f'The new release delivers and completes all {orders} orders, and the books hold {total / 100:.2f} EUR, one payment for each')


def started_again(binary):
    """Every migration of several steps on a database of its own, broken off after each step and begun from the first one. An index the step
    built is gone then, because the next setup begins by removing an unfinished one."""
    schema = (ROOT / 'src/migrations/schema.rs').read_text()
    trusted = "SET search_path=public; SET rac.system='on';"
    script, ledger, breaks, several = [trusted], [], 0, 0
    for version, path in re.findall(r'\(\s*"([^"]+)",\s*include_str!\("\.\./\.\./([^"]+)"\),?\s*\)', schema):
        source = (ROOT / path).read_text()
        ledger.append(f"('{version}','{hashlib.sha256(source.encode()).hexdigest()}')")
        if not source.startswith('-- veyndo:no-transaction'):
            script.append(f'BEGIN;\n{source}\nCOMMIT;')
            continue
        steps, several = re.split(r'^-- veyndo:step$', source, flags=re.M), several + 1
        for end in range(1, len(steps) + 1):
            script += steps[:end]
            breaks += 1
            if built := re.search(r'^CREATE (?:UNIQUE )?INDEX CONCURRENTLY (?:IF NOT EXISTS )?(\w+)', steps[end - 1], re.M):
                script.append(f'DROP INDEX public.{built[1]};')
        script += steps
    name = 'upgrade_again_' + uuid.uuid4().hex[:10]
    roles = name + '_runtime', name + '_connector'
    env = {**os.environ, 'DATABASE_URL': os.environ['DATABASE_URL'].rsplit('/', 1)[0] + '/' + name, 'DB_RUNTIME_ROLE': roles[0],
           'DB_CONNECTOR_LOGIN': roles[1], 'SEED_DEMO': 'false'}
    psql_run(f'CREATE DATABASE {name}; CREATE ROLE {roles[0]} NOLOGIN; CREATE ROLE {roles[1]} NOLOGIN;')
    try:
        psql_run('CREATE TABLE commerce_migrations(version text PRIMARY KEY,checksum text NOT NULL,applied_at timestamptz NOT NULL DEFAULT now());'
                 + '\n'.join(script) + f'\nINSERT INTO commerce_migrations(version,checksum) VALUES {",".join(ledger)};', name)
        # The binary compares the checksums, finds nothing left to apply, and adds the fences and grants.
        Server(binary, env, 'again').migrate()
        same_schema(name, roles)
    finally:
        psql_run(f'DROP DATABASE IF EXISTS {name} WITH (FORCE); DROP ROLE IF EXISTS {roles[0]}; DROP ROLE IF EXISTS {roles[1]};')
    passed(f'{several} migrations of several steps, broken off {breaks} times after one of their steps and begun again, reach the same schema')


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--binary', default=str(ROOT / 'target/debug/veyndo'))
    binary = Path(parser.parse_args().binary)
    commit = previous_release()
    print(f'Previous release: {commit[:12]} ({git("show", "-s", "--format=%s", commit)})', flush=True)
    started_again(binary)
    host = Installation('upgrade_load', '33' * 32, binary=build(commit), DB_POOL_MAX='16')
    shop = None
    try:
        host.install()
        shop = SellingShop(host, 'selling-' + uuid.uuid4().hex[:8])
        # The first order of a shop publishes its model; the previous release refuses one of two orders that both come first.
        shop.buy()
        shop.open()
        begun = time.monotonic()
        time.sleep(5)
        print('MEASURED before any job:', told(shop.between(begun, time.monotonic())), flush=True)
        without_a_limit(host, shop)
        until('the workers of the previous release to keep up', lambda: waiting_events(host) < 50)
        begun, bought = time.monotonic(), len(shop.orders)
        killed_in_an_index_build(host, shop, binary)
        never_released(host, shop, binary)
        killed_while_waiting(host, shop, binary)
        gets_through(host, shop, binary)
        one_after_the_other(host, binary)
        time.sleep(3)
        shop.close()
        within_limit(shop, begun, 'the whole upgrade')
        passed(f'The previous release sold {len(shop.orders) - bought} orders during the upgrade and after it; every request got its answer, at the latest when it was sent again')
        same_schema(host.database, host.roles.values())
        passed('The schema equals the fresh installation, and no index is unfinished')
        complete(host, shop)
        goes_on(host, shop, binary)
    finally:
        if shop:
            shop.done.set()
        host.remove()
    print(f'PASS schema upgrade under load from {commit[:12]}: {len(checks)} checks')


if __name__ == '__main__':
    main()
