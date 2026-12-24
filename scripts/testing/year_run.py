"""A shop with private sandboxes in which a year of its offer is run, and what the year suites ask it.

The short suite and the full one use the same steps with other sizes. Nothing here computes an expected result; that is the
work of `expected_year`.
"""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
import signal
import statistics
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid
from testing import expected_year as rules
from testing import published_sale as sale
from testing.database import psql
from testing.runtime import artifact_path, free_port, serve, stop

MODEL, POOL = 'machine-rental', 'machines'
# What the live shop writes on its own while a suite runs: its search index, and the count of the requests the suite sent it.
OWN_WORK = {'embedding_jobs', 'embedding_generations', 'embedding_turns', 'knowledge_index_status', 'memberships',
            'channel_metrics', 'channel_metrics_hourly'}


def rental(call, shop, machines, usage):
    """Publishes the offer of a year: one machine for a time, and its hours billed by the month."""
    for product, price in (('machine_month', 90), ('machine_usage', 0)):
        call('/api/merchant/products', {
            'id': product, 'revision': 0, 'extra': {}, 'translations': {'en': {'name': product, 'description': 'Synthetic'}},
            'catalog': {'active': True, 'parentId': None, 'productNumber': product, 'options': {}, 'categoryIds': []},
            'commerce': {'price': price, 'taxRate': 19, 'stock': 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 1, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}, shop)
    call(sale.COMMERCE + 'capacity/pools', {'resourceKey': POOL, 'totalCapacity': machines, 'unit': 'machine'}, shop)
    meter = {**sale.part(sale.USAGE, 'machine_usage', tariff={'unit': 'hour', **usage}), 'billingPeriods': {'usage-meter': 'month'}}
    sale.publish(call, shop, MODEL, [sale.part(sale.LOAN, 'machine_month', POOL), meter])


def stated(lines, values, key='name'):
    """Lines of an example with a person's own values; the range of a line grows to hold its value."""
    for line in lines:
        if line[key] in values:
            value = values[line[key]]
            line.update(value=value, low=min(value, line['low']), high=max(value, line['high']), source={'kind': 'stated', 'note': 'Synthetic suite'})
    return lines


class Provider(BaseHTTPRequestHandler):
    """A model provider that writes down that it was asked. A year asks none."""
    asked = []

    def log_message(self, *args):
        pass

    def do_POST(self):
        self.asked.append(self.path)
        self.send_response(500)
        self.end_headers()


class Shop:
    """One server on the database of the suite, with its owner and the owner's sandboxes."""

    def __init__(self, binary=None, log='simulated-year-server.log'):
        provider = ThreadingHTTPServer(('127.0.0.1', 0), Provider)
        threading.Thread(target=provider.serve_forever, daemon=True).start()
        self.base = f'http://127.0.0.1:{free_port()}'
        self.env = {**os.environ, 'DB_POOL_MAX': '6', 'DB_POOL_MIN': '0', 'OPENAI_API_KEY': 'synthetic-year-provider',
                    'OPENAI_BASE_URL': f'http://127.0.0.1:{provider.server_address[1]}/v1', 'PROCESS_ROLE': 'all',
                    'BIND_ADDR': self.base.removeprefix('http://'), 'BOOTSTRAP_MODE': 'serve'}
        self.binary, self.log, self.server, self.live = binary, artifact_path(log).open('w'), None, None
        self.sent_to_live, self.counted_before, self.inferred_before = 0, None, None

    def start(self):
        if self.counted_before is None:
            self.counted_before, self.inferred_before = self.counted(), self.inferred()
        self.server = serve(self.env, self.base, self.log, binary=self.binary)

    def kill(self):
        """The machine goes away: nothing is finished or given back."""
        self.server.send_signal(signal.SIGKILL)
        self.server.wait()

    def close(self):
        stop(self.server)
        self.log.close()

    def send(self, path, body=None, headers=None, method=None):
        self.sent_to_live += (headers or {}).get('x-tenant') == 'workshop'
        request = urllib.request.Request(self.base + path, data=None if body is None else json.dumps(body).encode(),
                                         headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return response.status, json.load(response)
        except urllib.error.HTTPError as error:
            return error.code, json.load(error)

    def call(self, path, body=None, headers=None, expected=200, method=None):
        status, value = self.send(path, body, headers, method)
        assert status == expected, (path, status, expected, value)
        return value

    def tool(self, name, arguments, headers):
        answer = self.call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, headers)
        assert not answer['result'].get('isError'), answer
        return answer['result']['structuredContent']

    def psql(self, statement):
        return subprocess.run(psql(self.env['DB_CONTAINER'], 'commerce', self.env['TEST_DATABASE'], '-XqAt', '-v', 'ON_ERROR_STOP=1'),
                              input=f"BEGIN; SELECT set_config('rac.system','on',true); {statement}; COMMIT;", text=True, capture_output=True)

    def sql(self, statement):
        done = self.psql(statement)
        assert done.returncode == 0, done.stderr
        return done.stdout.strip().splitlines()[-1]

    def person(self, name, role='owner', rights='null'):
        suffix = uuid.uuid4().hex[:10]
        made = self.call('/api/auth/register', {'name': name, 'email': f'{name}-{suffix}@example.test', 'password': 'Synthetic-Year-2026!', 'workspaceId': f'{name}-{suffix}'})
        self.sql(f"INSERT INTO memberships(tenant,user_id,role,permissions) VALUES('workshop','{made['user']['id']}','{role}','{rights}')")
        return {'Authorization': 'Bearer ' + made['token'], 'x-tenant': 'workshop'}

    def variant(self, name, machines, usage):
        """A private sandbox that rents machines and bills their use by the month."""
        shop = {**self.live, 'x-tenant': self.call('/api/environments', {'name': name}, self.live)['id']}
        rental(self.call, shop, machines, usage)
        return shop

    def rows(self, tenant):
        """The number and digest of a shop's rows in every table that belongs to shops."""
        tables = json.loads(self.sql("SELECT json_agg(c.table_name ORDER BY c.table_name) FROM information_schema.columns c JOIN information_schema.tables t USING(table_schema,table_name) WHERE c.table_schema='public' AND c.column_name='tenant' AND t.table_type='BASE TABLE'"))
        parts = [f"SELECT '{name}' AS name,count(*)::text||' '||md5(coalesce(string_agg(r::text,chr(10) ORDER BY r::text),'')) AS state FROM \"{name}\" r WHERE tenant='{tenant}'" for name in tables]
        return json.loads(self.sql('SELECT json_object_agg(name,state) FROM (' + ' UNION ALL '.join(parts) + ') s'))

    def counted(self):
        """How many requests to the live shop have ever been counted."""
        return int(self.sql("SELECT coalesce(sum(calls),0) FROM channel_metrics WHERE tenant='workshop'"))

    def inferred(self):
        """How many calls of a model the installation has ever counted, for all its shops."""
        return int(self.sql('SELECT coalesce(sum(attempts),0) FROM tenant_ai_usage'))

    def left_alone(self, before, but=()):
        """The live shop is as it was: no other row changed, and since the first start it counted no request that the suite did not send itself and no
        call of a model."""
        after = {name: state for name, state in self.rows('workshop').items() if before.get(name) != state}
        assert set(after) <= OWN_WORK | set(but), after
        counted = self.counted() - self.counted_before
        assert counted <= self.sent_to_live, (counted, self.sent_to_live)
        assert (Provider.asked, self.inferred()) == ([], self.inferred_before), (Provider.asked, self.inferred(), self.inferred_before)

    def wish(self, shop, start, days, seed, values, model=MODEL, shares=None):
        """What a person asks for: the offer of the sandbox, the example sheet and, where buyers choose, how they do, with their own values."""
        plan = self.call('/api/agent/scenario-years', headers=shop)
        [found] = plan['offers']
        assert found['offer']['model'] == model + '@1.0.0', plan
        chosen = {'shares': stated(found['shares'], shares, 'part')} if shares else {}
        return {'requestId': uuid.uuid4().hex, 'title': 'Synthetic year', 'offer': found['offer']['offer'], 'startDate': start, 'days': days,
                'seed': seed, 'assumptions': stated([*plan['assumptions'], *found['assumptions']], values), **chosen}

    def begin(self, shop, wish):
        return self.call('/api/agent/scenario-years', wish, shop)['id']

    def run(self, shop, year):
        return self.call('/api/agent/scenarios/' + year, headers=shop)['runs'][0]

    def over(self, shop, year, patience):
        until = time.monotonic() + patience
        while time.monotonic() < until:
            run = self.run(shop, year)
            if run['state'] not in ('queued', 'running'):
                return run
            time.sleep(.5)
        raise AssertionError(run)

    def report(self, shop, year, patience=1_800):
        run = self.over(shop, year, patience)
        assert run['state'] == 'ready', (run['state'], run['error'])
        return run['preview']['scenario']

    def evidence(self, shop, year, figure=None, part=None):
        """Every booking behind a figure, or all of them, page by page."""
        found, after = [], 0
        while after is not None:
            query = f'?after={after}' + (f'&figure={figure}' if figure else '') + (f'&part={part}' if part else '')
            page = self.call(f'/api/agent/scenario-years/{year}/evidence{query}', headers=shop)
            found += page['bookings']
            after = page['next']
        assert len(found) == page['total'], (len(found), page['total'])
        return found


def differences(report, found, stock=()):
    """Where a year is not what the rules say for its arrivals. An empty list is the proof; the list of arrivals and the `stock` the goods
    began with are the only input."""
    offer, calendar = report['offer'], report['calendar']
    made = rules.bookings([one['arrival'] for one in found], offer, stock)
    wrong = [(one['arrival']['number'], key, rules.recorded(one).get(key), made[one['arrival']['number']].get(key))
             for one in found for key in made[one['arrival']['number']].keys() | rules.recorded(one).keys()
             if rules.recorded(one).get(key) != made[one['arrival']['number']].get(key)]
    counted = {figure['name']: (figure['value'], figure['at']) for figure in report['figures']}
    expected = rules.figures(made, offer, calendar)
    wrong += [('figure', name, counted.get(name), expected.get(name)) for name in sorted(counted.keys() | expected.keys()) if counted.get(name) != expected.get(name)]
    of_parts = {(one['part'], one['way']): {figure['name']: (figure['value'], figure['at']) for figure in one['figures']} for one in report['parts']}
    expected = rules.by_part(made, offer, calendar)
    wrong += [('part', part, of_parts.get(part), expected.get(part)) for part in sorted(of_parts.keys() | expected.keys()) if of_parts.get(part) != expected.get(part)]
    return wrong


def stored(shop, tenant):
    """What the database of the shop holds after a year, counted there and not from the report of the run."""
    return json.loads(shop.sql(f"""SELECT json_build_object(
        'ordered',(SELECT count(*) FROM orders WHERE tenant='{tenant}'),
        'orderedMinor',(SELECT coalesce(sum((data->'cart'->'price'->>'totalMinor')::bigint),0) FROM orders WHERE tenant='{tenant}'),
        'paid',(SELECT count(*) FROM orders WHERE tenant='{tenant}' AND data->'payment'->>'state'='paid'),
        'bills',(SELECT count(*) FROM usage_period_ratings WHERE tenant='{tenant}'),
        'billedMinor',(SELECT coalesce(sum(total_minor),0) FROM usage_period_ratings WHERE tenant='{tenant}'),
        'lateReturns',(SELECT count(*) FROM kernel_obligations WHERE tenant='{tenant}' AND overdue_at IS NOT NULL),
        'open',(SELECT count(*) FROM kernel_obligations WHERE tenant='{tenant}' AND state IN ('ready','pending')),
        'closed',(SELECT count(*) FROM order_rentals WHERE tenant='{tenant}' AND state='closed'))"""))


def answer_times(shop, seconds):
    """How long a visitor of the live shop waits for a new cart, in milliseconds, one request after the other."""
    times, until = [], time.monotonic() + seconds
    while time.monotonic() < until:
        begun = time.monotonic()
        shop.call('/store-api/checkout/cart', {}, {'x-tenant': 'workshop'})
        times.append((time.monotonic() - begun) * 1_000)
        time.sleep(.02)
    times.sort()
    return {'requests': len(times), 'median': round(statistics.median(times), 1), 'p95': round(times[int(len(times) * .95)], 1)}


@contextmanager
def watched(shop):
    """Samples how many connections of the server work at the same moment and how many years run."""
    samples, over = [], threading.Event()

    def sample():
        question = """SELECT (SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND state<>'idle'),
            (SELECT count(*) FROM tasks WHERE run_state='running' AND run_until>now() AND run_request->'scenario'->>'kind'='year') \\watch 0.1\n"""
        command = psql(shop.env['DB_CONTAINER'], 'commerce', shop.env['TEST_DATABASE'], '-XqAt', '-c', "SELECT set_config('rac.system','on',false)", '-f', '-')
        reader = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        reader.stdin.write(question)
        reader.stdin.flush()
        for line in reader.stdout:
            if '|' in line:
                samples.append(tuple(map(int, line.split('|'))))
            if over.is_set():
                break
        reader.kill()

    thread = threading.Thread(target=sample, daemon=True)
    thread.start()
    try:
        yield samples
    finally:
        over.set()
        thread.join(timeout=5)
