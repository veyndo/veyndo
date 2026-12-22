"""One synthetic shop for experiment suites: consenting visitors, real checkouts, captures and refunds over HTTP, and a clock the suite moves.

The payment provider is the local contract fixture. The server accepts `live` providers over public HTTPS only, so a suite
cannot capture through one: `confirmed_live` marks finished fixture captures as confirmed live payments with one statement.
Orders, amounts, captures and refunds are the server's own; only that mark and the dates are the suite's.
"""
import concurrent.futures
import copy
import json
import os
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing.app_approval import consent
from testing.database import psql
from testing.native_tools import response
from testing.payment_merchant_fixture import Fixture
from testing.runtime import ROOT

APP = 'experiment_fixture'
CARD = 'experiment-fixture-card'
SIMULATED = 'demo-card'
PASSWORD = 'Synthetic-experiment-2026!'
COMMERCE = '/api/merchant/commerce'
ADDRESS = {'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
           'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
LIVE = """UPDATE payment_attempts p SET environment='live',capture_confirmed_at=o.created_at FROM orders o
    WHERE p.tenant=:'shop' AND p.environment='contract-fixture' AND (p.capture_id IS NOT NULL OR p.state='cancelled') AND o.tenant=p.tenant AND o.id=p.order_id;"""
# Visitors act side by side, as they do in a shop.
VISITORS = concurrent.futures.ThreadPoolExecutor(max_workers=8)


def key():
    return uuid.uuid4().hex


def together(act, items):
    """Runs `act` for every item side by side; the first failure stops the suite."""
    return list(VISITORS.map(act, items))


def until(probe, what, seconds=60):
    """Waits until `probe` holds and returns its value."""
    end = time.monotonic() + seconds
    while True:
        value = probe()
        if value:
            return value
        if time.monotonic() > end:
            raise AssertionError(what() if callable(what) else what)
        time.sleep(.25)


class Provider(Fixture):
    """The neutral payment provider with its card method only."""

    def answer(self, path, b):
        status, answer = super().answer(path, b)
        return status, {**answer, 'methods': ['card']} if 'methods' in answer else answer


class Model:
    """A local OpenAI-wire fixture that answers with the proposal the suite set; no model runs."""

    def __init__(self):
        self.value = {}
        # What a synthetic customer of a scenario answers.
        self.scenario = {}
        # What the planner told the model last.
        self.told = ''
        # While it is not set, every request waits for its answer.
        self.free = threading.Event()
        self.free.set()
        self.waiting = 0
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                fixture.told = body.get('instructions', '')
                fixture.waiting += 1
                fixture.free.wait(120)
                fixture.waiting -= 1
                said = fixture.scenario if 'customer-scenario' in body.get('instructions', '') else {
                    'summary': 'Synthetic proposal', 'changes': [], 'experience': None, 'expected_experience_revision': None, **fixture.value}
                answer = response(body, {'tool_calls': []}, 'openai') if body.get('tools') else {
                    'status': 'completed', 'usage': {'input_tokens': 10, 'output_tokens': 20},
                    'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': json.dumps(said)}]}]}
                raw = json.dumps(answer).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    @property
    def url(self):
        return f'http://127.0.0.1:{self.server.server_address[1]}/v1'


class Visitor:
    """One cart session of the storefront."""

    def __init__(self, shop, choices):
        self.shop, self.session, self.order, self.arm = shop, key(), None, None
        self.h = dict(shop.door)
        self.h['sw-context-token'] = shop.call('/store-api/checkout/cart', {'session': self.session}, self.h)['token']
        self.choose(choices)

    def choose(self, choices):
        policy = self.shop.call('/store-api/legal', h=self.h)['policyVersion']
        self.shop.call('/store-api/privacy/consent', {'policyVersion': policy, 'choices': choices}, self.h, 'PUT')

    def experience(self):
        """What the storefront shows this visitor."""
        shown = self.shop.call('/api/experience', {'session': self.session}, self.h)
        self.arm = shown.get('arm')
        return shown

    def looks_at(self, product):
        self.shop.call('/store-api/behavior/events', {'eventId': key(), 'kind': 'product_view', 'productId': product,
                                                      'surface': 'product', 'viewport': 'mobile'}, self.h)

    def orders(self, product, method=CARD):
        """Buys one piece at the storefront; the payment is still open."""
        self.shop.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': product, 'quantity': 1}]}, self.h)
        cart = self.shop.call('/store-api/checkout/cart', h=self.h)
        selected = {**cart['checkout'], 'paymentMethodId': method, 'customerEmail': 'fixture@example.test',
                    'address': ADDRESS, 'billingAddress': ADDRESS}
        self.shop.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': selected}, self.h, 'PUT')
        self.order = self.shop.placed({**self.h, 'Idempotency-Key': key()})
        return self


class Shop:
    """A shop registered through the ordinary sign-up, with one product and an onboarded fixture provider."""

    def __init__(self, base, provider, name):
        self.base, self.provider = base, provider
        self.id = f'{name}-{key()[:10]}'
        self.email = self.id + '@example.test'
        self.password = PASSWORD
        made = self.call('/api/auth/register', {'workspaceId': self.id, 'workspaceName': 'Experiment shop', 'name': 'Owner',
                                                'email': self.email, 'password': PASSWORD})
        self.h = {'x-tenant': self.id, 'Authorization': 'Bearer ' + made['token']}
        # How a visitor reaches the storefront.
        self.door = {'x-tenant': self.id}
        manifest = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
        manifest['id'] = APP
        card = copy.deepcopy(manifest['paymentProvider']['methods'][0])
        card.pop('delegatedCredentials', None)
        card.update(id='card', checkout='redirect', intent='capture', currencies=['EUR'], capabilities=['capture', 'refund', 'void', 'details'])
        manifest['paymentProvider']['methods'] = [card]
        self.call('/api/apps', consent({'manifest': manifest}), self.h)
        self.call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE',
                                                              'requestKey': key(), 'approve': True}, self.h)
        settings = self.call(COMMERCE, h=self.h)
        for method in settings['data']['payments']:
            if method['id'] in (CARD, SIMULATED):
                method['active'] = True
        self.call(COMMERCE, {'data': settings['data'], 'revision': settings['revision']}, self.h, 'PUT')
        self.product = str(uuid.uuid4())
        self.call('/api/merchant/products', {
            'id': self.product, 'revision': 0,
            'catalog': {'active': True, 'parentId': None, 'productNumber': 'EXP-' + self.product[:8], 'options': {}, 'categoryIds': []},
            'commerce': {'price': 25.0, 'taxRate': 19, 'stock': 5000, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {'en': {'name': 'Experiment goods', 'description': 'Synthetic'}}}, self.h)

    def answer(self, path, body=None, h=None, method=None):
        request = urllib.request.Request(self.base + path, data=None if body is None else json.dumps(body).encode(),
                                         headers={'Content-Type': 'application/json', **(h or {})},
                                         method=method or ('GET' if body is None else 'POST'))
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return answer.status, answer.read()
        except urllib.error.HTTPError as error:
            with error:
                return error.code, error.read()

    def call(self, path, body=None, h=None, method=None, expected=200):
        status, raw = self.answer(path, body, h, method)
        assert status == expected, (path, status, expected, raw[:900])
        return json.loads(raw) if raw else None

    def placed(self, h):
        """Places the order; a product many buy at once answers 503, and the same key may ask again."""
        for _ in range(20):
            status, answer = self.answer('/store-api/checkout/order', {}, h)
            if status != 503:
                break
            time.sleep(.5)
        assert status == 200, (status, answer)
        return json.loads(answer)['id']

    def member(self, name):
        """Another employee who may read, write and approve in the shop's workspace."""
        role, email = 'experiment_colleague', f'{name}-{self.id}@example.test'
        self.call(f'/api/workspace/roles/{role}', {'revision': 0, 'data': {'name': {'en-GB': role}, 'active': True, 'permissions': [
            'settings.read', 'settings.write', 'knowledge.read', 'orders.read', 'orders.write', 'b2b.manage']}}, self.h, 'PUT')
        invited = self.call('/api/workspace/invitations', {'role': role, 'email': email}, self.h)
        made = self.call('/api/auth/accept', {'name': name, 'password': PASSWORD, 'invitationToken': invited['token']})
        return {'x-tenant': self.id, 'Authorization': 'Bearer ' + made['token']}

    def sandbox(self, name):
        """The same shop as a private sandbox."""
        stage = copy.copy(self)
        stage.id = self.call('/api/environments', {'name': name}, self.h)['id']
        # Only the merchant enters the storefront of a private sandbox.
        stage.h = stage.door = {**self.h, 'x-tenant': stage.id}
        return stage

    def sql(self, statement, **values):
        """One statement as the owner of this isolated test database; `:'shop'` names the shop."""
        named = [part for name, value in {'shop': self.id, **values}.items() for part in ('-v', f'{name}={value}')]
        return subprocess.run(psql(os.environ['TEST_DB_CONTAINER'], 'commerce', os.environ['TEST_DATABASE'], '-XqAt', '-v', 'ON_ERROR_STOP=1', *named),
                              input=statement, text=True, check=True, stdout=subprocess.PIPE).stdout.strip()

    def intelligence(self, name, body=None, expected=200):
        return self.call('/api/intelligence/' + name, body or {}, self.h, expected=expected)

    def report(self, experiment):
        return self.intelligence('experiment.report', {'id': experiment})

    def mode(self):
        """The shop's own layout setting."""
        return self.sql("SELECT coalesce(data->>'mode','balanced') FROM experiences WHERE tenant=:'shop';")

    def visitors(self, count, **choices):
        """`count` new visitors who agreed to be counted."""
        return together(lambda _: Visitor(self, choices or {'personalization': True}), range(count))

    def assigned(self, minimum, first=0):
        """Visitors until both arms have `minimum`; returns the control and the tested arm."""
        arms = [[], []]
        wanted = max(first, 2 * minimum)
        while min(map(len, arms)) < minimum:
            for visitor in self.come(self.visitors(wanted)):
                arms[visitor.arm].append(visitor)
            wanted = max(4, 2 * (minimum - min(map(len, arms))))
        return arms

    @staticmethod
    def come(visitors):
        """Every visitor opens the storefront."""
        together(lambda v: v.experience(), visitors)
        return visitors

    def paid(self, visitors, method=CARD):
        """Every visitor buys; the provider approves and the server captures each payment."""
        together(lambda v: v.orders(self.product, method), visitors)
        if method != CARD:
            return visitors
        orders = ','.join(f"'{v.order}'" for v in visitors)

        def states():
            return dict(line.split('|') for line in self.sql(
                f"SELECT id||'|'||state FROM payment_attempts WHERE tenant=:'shop' AND order_id IN ({orders});").splitlines())

        attempts = until(lambda: (s := states()) and len(s) == len(visitors) and set(s.values()) == {'ready'} and s, states, 180)
        held = dict(line.split('|') for line in self.sql(
            f"SELECT order_id||'|'||id FROM payment_attempts WHERE tenant=:'shop' AND order_id IN ({orders});").splitlines())
        for attempt in attempts:
            self.provider.reference[attempt] = 'approved'
        together(lambda v: self.call(f'/store-api/payments/{held[v.order]}/reconcile', {}, {**v.h, 'Idempotency-Key': key()}), visitors)
        until(lambda: set(states().values()) == {'captured'}, states, 180)
        return visitors

    def closes(self, visitors):
        """Every visitor orders and nobody pays; the merchant closes the payments."""
        together(lambda v: v.orders(self.product), visitors)

        def one(visitor):
            read = "SELECT id||'|'||state FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'placed';"
            attempt = until(lambda: (r := self.sql(read, placed=visitor.order).split('|'))[1] == 'ready' and r[0], 'payment ready')
            self.call(f'/api/payments/{attempt}/cancel', {'approve': True}, {**self.h, 'Idempotency-Key': key()})
            until(lambda: self.sql(read, placed=visitor.order).endswith('|cancelled'), 'payment closed')
        together(one, visitors)
        self.confirmed_live()

    def refund(self, visitors, minor=None):
        """The merchant refunds these orders, in full or `minor` each. The fixture provider books them, so they count again after `confirmed_live`."""
        orders = ','.join(f"'{v.order}'" for v in visitors)
        self.sql(f"UPDATE payment_attempts SET environment='contract-fixture' WHERE tenant=:'shop' AND order_id IN ({orders});")

        def one(visitor):
            attempt, amount = self.sql("SELECT id||'|'||amount_minor FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'placed';", placed=visitor.order).split('|')
            back = minor or int(amount)
            self.call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': back}, {**self.h, 'Idempotency-Key': key()})
            until(lambda: self.sql("SELECT refunded_minor FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'placed';", placed=visitor.order) == str(back), 'refund booked')
        together(one, visitors)

    def confirmed_live(self):
        """Marks every finished fixture payment as a live one, confirmed with its order; see the module comment."""
        self.sql(LIVE)

    def later(self, experiment, days):
        """Moves an experiment, its visitors and their orders `days` into the past, and confirms their captures there.

        One transaction, because the worker reads a run out as soon as its period is over. The server keeps the moment
        a capture was confirmed, so it cannot be moved afterwards.
        """
        self.sql(f"""BEGIN;
            UPDATE orders o SET created_at=o.created_at-make_interval(days=>:days) FROM intelligence_assignments x WHERE o.tenant=:'shop' AND x.tenant=o.tenant AND x.cart_id=o.cart_id AND x.experiment_id=:'experiment';
            UPDATE intelligence_assignments SET created_at=created_at-make_interval(days=>:days) WHERE tenant=:'shop' AND experiment_id=:'experiment';
            UPDATE intelligence_experiments SET started_at=started_at-make_interval(days=>:days),ends_at=ends_at-make_interval(days=>:days) WHERE tenant=:'shop' AND id=:'experiment';
            {LIVE}
            COMMIT;""", experiment=experiment, days=days)

    def asks(self, message):
        """One sentence in the AI workspace; returns the queued run."""
        queued = self.call('/api/agent/chat', {'message': message, 'background': True, 'requestId': key(), 'inference': {'provider': 'openai'}}, self.h)
        return queued['run']['taskId']

    def proposal(self, model, value, message):
        """The answer to one sentence; returns the prepared run and what the merchant reviews."""
        model.value = value
        run = self.asks(message)
        status = until(lambda: (s := self.call(f'/api/agent/runs/{run}', h=self.h))['state'] not in ('queued', 'running') and s, 'the proposal is prepared', 90)
        assert status['state'] == 'ready', status
        return run, status['preview']

    def approve(self, run):
        """The merchant approves a prepared run."""
        return self.call(f'/api/agent/tasks/{run}/apply', {'approve': True}, self.h)

    def sets_layout(self, model, mode):
        """A person changes the shop's layout through the AI workspace."""
        revision = int(self.sql("SELECT revision FROM experiences WHERE tenant=:'shop';"))
        run, _ = self.proposal(model, {'experience': {'mode': mode, 'headline': 'Changed by the merchant'},
                                       'expected_experience_revision': revision}, f'Use the {mode} layout')
        assert self.approve(run)['applied']
        assert self.mode() == mode
