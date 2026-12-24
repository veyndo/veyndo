#!/usr/bin/env python3
"""One order through every path, over HTTP and PostgreSQL: what happens to an order reaches its kernel agreement once.

Paths: the merchant's manual payment, the generic payment provider, PayPal, the simulated card, a renewal, a POS sale, an
external order and a historical import; then parcels, completion, other final states, steps the merchant confirms,
cancellation, rental, withdrawal, dispute and access that waits for its turn. Every
order ends with a kernel ledger that equals its payment ledger and rows that its history rebuilds. The provider answers
are local fixtures; the Stripe service runs the same ledger check in `stripe_payments.py`.
"""
import concurrent.futures
import copy
import hashlib
import hmac
import json
import os
import threading
import time
import urllib.error
import urllib.request
import uuid

from testing import kernel_ledger, published_sale
from testing.app_approval import consent
from testing.checkout_paypal_fixture import paypal_fixture
from testing.held_lock import Held, is_free
from testing.payment_merchant_fixture import Fixture
from testing.published_sale import ACCESS, GOODS, LOAN, SERVICE, SLOT, after, part
from testing.runtime import ROOT, artifact_path, serve, stop

BASE = os.environ['BASE_URL']
SUFFIX = uuid.uuid4().hex[:10]
SHOP = 'lifecycle-' + SUFFIX
PASSWORD = 'Synthetic-lifecycle-2026!'
SECRET = 'synthetic-lifecycle-provider-credential'
APP = 'lifecycle_fixture'
CARD, SPLIT = 'lifecycle-fixture-card', 'lifecycle-fixture-split'
MANUAL, SIMULATED, PAYPAL = 'bank-transfer', 'demo-card', 'paypal-sandbox'
RETAIL = ['allocate_stock', 'book_receivable', 'capture_payment', 'ship_parcel', 'attest_delivery']
COMMERCE = '/api/merchant/commerce'
PUBLIC = {'x-tenant': SHOP}
AH = {}
# Every order this suite placed.
ORDERS = []


def key():
    return uuid.uuid4().hex


def call(path, body=None, h=None, method=None, expected=200, raw=None):
    request = urllib.request.Request(BASE + path, data=raw or (None if body is None else json.dumps(body).encode()),
                                     headers={'Content-Type': 'application/json', **(h or {})},
                                     method=method or ('GET' if body is None and raw is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            status, raw = response.status, response.read()
    except urllib.error.HTTPError as error:
        with error:
            status, raw = error.code, error.read()
    assert status == expected, (path, status, expected, raw[:600])
    return json.loads(raw) if raw else None


def tool(name, arguments, path='/mcp', h=None):
    answer = call(path, {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, h or AH)
    return answer['result']


def until(probe, what, tries=200):
    for _ in range(tries):
        value = probe()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError(what)


def sql(statement, **values):
    return kernel_ledger.query(statement, shop=SHOP, **values)


def passed(text):
    print('PASS', text, flush=True)


class Provider(Fixture):
    """The neutral provider, which can also keep silent: it does what it is asked, and nobody hears about it."""

    def __init__(self, secret):
        super().__init__(secret)
        self.silent, self.captured = set(), set()
        # Attempts whose operations never reach the provider, and those it answers with a refusal.
        self.deaf, self.refusing = set(), set()
        # attemptId -> refunds made at the provider itself
        self.refunds = {}
        # attemptId -> what was collected of an authorization so far, and the authorizations that are used up
        self.parts, self.closed = {}, set()

    def answer(self, path, b):
        status, answer = super().answer(path, b)
        # This shop offers two card methods, no reader.
        return status, {**answer, 'methods': ['card', 'split']} if 'methods' in answer else answer

    def in_parts(self, b, answer):
        """An authorization that is collected in parts."""
        attempt, parts = b['attemptId'], self.parts.setdefault(b['attemptId'], [])
        if b['operation'] == 'capture' and all(part['requestKey'] != b['requestKey'] for part in parts):
            parts.append({'id': f'CAP-{attempt}-{len(parts)}', 'amountMinor': b['input']['amountMinor'], 'currency': 'EUR', 'requestKey': b['requestKey']})
            if b['input'].get('finalCapture'):
                self.closed.add(attempt)
        total = sum(part['amountMinor'] for part in parts)
        answer.update(status='authorized', authorizationId='AUTH-' + attempt, authorizedAmountMinor=b['amountMinor'])
        if parts:
            answer.update(status='captured' if total == b['amountMinor'] else 'partially_captured', captures=parts, settledAmountMinor=total,
                          captureId=parts[0]['id'], captureClosed=attempt in self.closed)
        return answer

    def execute(self, b):
        attempt, operation = b['attemptId'], b['operation']
        money = operation in ('capture', 'refund')
        if money and attempt in self.deaf:
            return 503, {'error': 'fixture never got the operation'}
        if money and attempt in self.refusing:
            return 422, {'error': 'fixture refuses the operation'}
        status, answer = super().execute(b)
        if operation == 'authorize' or attempt in self.parts and operation == 'capture':
            return status, self.in_parts(b, answer)
        if operation == 'capture':
            self.captured.add(attempt)
        if operation == 'refund':
            made = self.refunds.setdefault(attempt, [])
            if not any(r.get('requestKey') == b['requestKey'] for r in made):
                made.append({**answer['refund'], 'requestKey': b['requestKey']})
        if attempt in self.silent and operation in ('capture', 'refund', 'reconcile'):
            return 503, {'error': 'fixture lost the answer'}
        if operation == 'reconcile':
            if attempt in self.captured:
                answer.update(status='captured', captureId='CAP-' + attempt, settledAmountMinor=b['amountMinor'],
                              refunds=self.refunds.get(attempt, []))
            asked = b['input'].get('effect')
            if asked:
                done = attempt in self.captured if asked['operation'] == 'capture' else \
                    any(r.get('requestKey') == asked['requestKey'] for r in self.refunds.get(attempt, []))
                answer['effect'] = {'requestKey': asked['requestKey'], 'state': 'confirmed' if done else 'none'}
        return status, answer

    def sent(self, attempt, operation):
        """The request keys of every call of one operation, repeated ones included."""
        return [c['requestKey'] for c in self.calls if c.get('attemptId') == attempt and c['operation'] == operation]

    def captures(self, attempt):
        return len(set(self.sent(attempt, 'capture')))


class Order:
    """One order, its agreement and its books."""

    def __init__(self, id, h=None):
        self.id, self.h = id, h or PUBLIC
        ORDERS.append(id)

    def read(self):
        return call('/api/merchant/orders/' + self.id, h=AH)

    def attempt(self):
        return sql("SELECT id FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'order';", order=self.id)

    def payment(self):
        return sql("SELECT state FROM payment_attempts WHERE tenant=:'shop' AND order_id=:'order';", order=self.id)

    def move(self, kind, state, expected=200, revision=None, **more):
        body = {'kind': kind, 'state': state, 'revision': revision or self.read()['revision'], **more}
        return call(f'/api/merchant/orders/{self.id}/transition', body, AH, expected=expected)

    def kernel(self):
        return call(f'/api/merchant/orders/{self.id}/projection', h=AH)

    def states(self):
        return {node['nodeKey']: node['state'] for _, node in self.kernel()['obligations']}

    def balances(self):
        """The account balances that are not zero, by their short name."""
        return {a['accountKind']: a['balanceMinor'] for a in self.kernel()['ledgerAccounts'] if a['balanceMinor']}

    def facts(self, event):
        """The recorded evidence of one kind of event."""
        return [a['evidence'] for a in self.kernel()['attestations'] if a['attestationType'] == event]

    def posted(self, event):
        """How often one kind of money event was booked."""
        return int(sql("SELECT count(*) FROM kernel_ledger_transactions WHERE tenant=:'shop' AND idempotency_key LIKE :'key';",
                       key=f'order:{self.id}:{event}:%'))

    def everything(self):
        """The order, its payment, its events and every kernel row that belongs to it."""
        return json.loads(sql("""
            SELECT jsonb_build_object(
              'order', (SELECT to_jsonb(o) FROM orders o WHERE o.tenant = a.tenant AND o.id = :'order'),
              'payment', (SELECT to_jsonb(p) FROM payment_attempts p WHERE p.tenant = a.tenant AND p.order_id = :'order'),
              'events', (SELECT count(*) FROM outbox x WHERE x.tenant = a.tenant AND x.data->>'orderId' = :'order'),
              'agreement', to_jsonb(a),
              'obligations', (SELECT jsonb_agg(to_jsonb(n) ORDER BY n.id) FROM kernel_obligations n WHERE n.tenant = a.tenant AND n.agreement_id = a.id),
              'attestations', (SELECT count(*) FROM kernel_attestations t JOIN kernel_obligations n ON n.tenant = t.tenant AND n.id = t.obligation_id WHERE n.tenant = a.tenant AND n.agreement_id = a.id),
              'accounts', (SELECT jsonb_agg(to_jsonb(l) ORDER BY l.id) FROM kernel_ledger_accounts l WHERE l.tenant = a.tenant AND l.id LIKE '%:' || :'order' || ':%'),
              'transactions', (SELECT count(*) FROM kernel_ledger_transactions t WHERE t.tenant = a.tenant AND t.agreement_id = a.id))
            FROM kernel_agreements a WHERE a.tenant = :'shop' AND a.idempotency_key = 'checkout:order:' || :'order';""", order=self.id))

    def balanced(self):
        return kernel_ledger.check(SHOP, [self.id])[0]


def product(label, stock=50, number=None, parent=None):
    sku = str(uuid.uuid4())
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': parent, 'productNumber': number or 'LIFE-' + sku[:8], 'options': {'size': 'M'} if parent else {}, 'categoryIds': []},
        'commerce': {'price': 25.0, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                     'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'en': {'name': label, 'description': label}}}, AH)
    return sku


def stock(sku):
    return int(sql("SELECT stock FROM products WHERE tenant=:'shop' AND id=:'sku';", sku=sku))


CARRIERS = {}


def bought(profile, *when):
    """The line of a built-in model of the shop, for a time if it books one; one product per model carries its number."""
    if profile not in CARRIERS:
        CARRIERS[profile] = product('Lifecycle ' + profile, number=published_sale.number(profile))
    return published_sale.builtin_line(SHOP, profile, CARRIERS[profile], window=when or None)


ADDRESS = {'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
           'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}


def place(items, method, funding=None, customer=None):
    """Buy at the storefront and wait until the shop's own flows are done with the order."""
    h = dict(PUBLIC)
    cart = call('/store-api/checkout/cart', {'session': key()}, h)
    h['sw-context-token'] = cart['token']
    if customer:
        cart = call('/store-api/account/login', {'email': customer, 'password': PASSWORD}, h)
        h.update({'sw-context-token': cart['token'], 'x-customer-token': cart['customerToken']})
    lines = [i if isinstance(i, dict) else {'referencedId': i, 'quantity': 1} for i in items]
    cart = call('/store-api/checkout/cart/line-item', {'items': lines}, h)
    selected = {**cart['checkout'], 'paymentMethodId': method, 'customerEmail': customer or 'fixture@example.test',
                'address': ADDRESS, 'billingAddress': ADDRESS, **({'paymentFunding': funding} if funding else {})}
    call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': selected}, h, 'PUT')
    order = Order(call('/store-api/checkout/order', {}, {**h, 'Idempotency-Key': key()})['id'], h)
    quiet()
    return order


def quiet():
    """Every event of the shop reached its consumers and no flow is still at work."""
    until(lambda: sql("""SELECT (SELECT count(*) FROM outbox WHERE tenant=:'shop' AND delivered_at IS NULL AND dead_letter_at IS NULL)
        + (SELECT count(*) FROM flow_jobs WHERE tenant=:'shop' AND state IN ('queued','running'));""") == '0', 'events and flows done')


def collect(order, minor, final=False):
    """The shop collects a part of an authorization, at last with everything that stays uncollected released."""
    call(f'/api/payments/{order.attempt()}/capture', {'approve': True, 'amountMinor': minor, 'finalCapture': final}, {**AH, 'Idempotency-Key': key()})
    idle(order)


def paid(provider, items, funding=None, customer=None):
    """A captured order of the neutral provider."""
    order = place(items, CARD, funding, customer)
    until(lambda: order.payment() == 'ready', 'payment ready')
    approve(provider, order)
    until(lambda: order.payment() == 'captured', 'payment captured')
    return order


def approve(provider, order):
    provider.reference[order.attempt()] = 'approved'
    call(f'/store-api/payments/{order.attempt()}/reconcile', {}, {**order.h, 'Idempotency-Key': key()})


def reconcile(order):
    call(f'/api/payments/{order.attempt()}/reconcile', {'approve': True}, {**AH, 'Idempotency-Key': key()})


def captured_unheard(provider, order):
    """The provider captures the money, but its answer never arrives."""
    attempt = order.attempt()
    provider.silent.add(attempt)
    provider.reference[attempt] = 'approved'
    call(f'/store-api/payments/{attempt}/capture', {}, {**order.h, 'Idempotency-Key': key()})
    until(lambda: attempt in provider.captured, 'provider captured')
    idle(order)


def refund(order, minor, state):
    call(f'/api/payments/{order.attempt()}/refund', {'approve': True, 'amountMinor': minor}, {**AH, 'Idempotency-Key': key()})
    idle(order)
    until(lambda: order.payment() == state, 'refund booked')


def webhook(order, topic=None, event=None):
    """A signed provider notice; the same `event` is the same delivery."""
    attempt = order.attempt()
    notice = {'apiVersion': '1', 'provider': APP, 'adapterVersion': '1.0.0', 'tenant': SHOP, 'attemptId': attempt, 'environment': 'contract-fixture',
              'accountRef': f'acct-{SHOP}-default', 'reference': 'REF-' + attempt, 'eventId': event or key(), **({'topic': topic} if topic else {})}
    payload, stamp = json.dumps(notice).encode(), str(int(time.time()))
    signature = hmac.new(SECRET.encode(), stamp.encode() + b'.' + payload, hashlib.sha256).hexdigest()
    request = urllib.request.Request(BASE + f'/store-api/payment-providers/{APP}/webhooks', data=payload, method='POST', headers={
        'Content-Type': 'application/json', **PUBLIC, 'x-payment-timestamp': stamp, 'x-payment-signature': signature})
    with urllib.request.urlopen(request, timeout=30) as response:
        assert response.status == 200


def idle(order):
    """No payment work of the order is waiting or running."""
    until(lambda: sql("SELECT count(*) FROM payment_jobs WHERE tenant=:'shop' AND attempt_id=:'attempt' AND state IN ('queued','running');", attempt=order.attempt()) == '0', 'payment jobs done')


def names(steps):
    return 'openObligations: ' + ', '.join(steps)


def shown(order):
    """The open obligations the order screen lists."""
    return [o['nodeKey'] for o in order.read()['workflow']['openObligations']]


def fulfilment(goods):
    """Manual payment, two parcels and a completion that is refused the same way everywhere until nothing is open."""
    order = place([goods, 'notebook'], MANUAL)
    total = order.read()['money']['minor']
    assert order.states() == dict(zip(RETAIL, ['satisfied', 'satisfied', 'ready', 'pending', 'pending']))
    assert order.balances() == {'receivable': total, 'revenue': -total}
    order.move('order', 'in_progress')
    owed = RETAIL[2:]
    assert shown(order) == owed
    complete = next(a for a in order.read()['workflow']['actions'] if a['state'] == 'completed')
    assert complete['enabled'] is False and complete['reason'] == 'openObligations', complete

    before = order.everything()
    refused = order.move('order', 'completed', expected=409)['errors'][0]
    assert refused['detail'] == names(owed) and refused['pointer'] == '/openObligations', refused
    agent = tool('merchant.order.transition', {'id': order.id, 'revision': order.read()['revision'], 'kind': 'order', 'state': 'completed'})
    assert agent['isError'] and names(owed) in json.dumps(agent), agent
    assert order.everything() == before
    passed('an order with open obligations is not completed; HTTP and MCP name the same steps and the order screen lists them')

    split = order.read()
    call(f'/api/merchant/orders/{order.id}/deliveries/split', {'revision': split['revision'], 'deliveryIndex': 0, 'requestKey': key(),
                                                              'positions': [{'id': goods, 'quantity': 1}]}, AH)
    paying = {'requestKey': key(), 'revision': order.read()['revision']}
    first = order.move('payment', 'paid', **paying)
    assert order.move('payment', 'paid', **paying) == first
    assert order.balances() == {'cash': total, 'revenue': -total} and order.posted('capture') == 1
    assert order.states()['capture_payment'] == 'satisfied' and order.facts('payment.captured')[0]['source'] == 'merchant'
    order.move('payment', 'paid', expected=409)
    passed('a payment the merchant confirms is booked and attested once, also when the request is repeated')

    order.move('delivery', 'shipped', deliveryIndex=0, trackingCode='FIRST')
    assert order.states()['ship_parcel'] == 'ready', 'the second parcel is still here'
    order.move('delivery', 'shipped', deliveryIndex=1, trackingCode='SECOND')
    assert [f['trackingCode'] for f in order.facts('parcel.shipped')] == ['FIRST', 'SECOND']
    assert order.states()['ship_parcel'] == 'satisfied'
    order.move('delivery', 'delivered', deliveryIndex=1)
    assert shown(order) == ['attest_delivery']
    assert order.move('order', 'completed', expected=409)['errors'][0]['detail'] == names(['attest_delivery'])
    delivery = {'deliveryIndex': 0, 'requestKey': key(), 'revision': order.read()['revision']}
    done = order.move('delivery', 'delivered', **delivery)
    after = order.everything()
    # The same report again, and a new report of the same delivery.
    assert order.move('delivery', 'delivered', **delivery) == done
    order.move('delivery', 'delivered', expected=409, deliveryIndex=0)
    assert order.everything() == after and len(order.facts('parcel.delivered')) == 2
    assert order.states()['attest_delivery'] == 'satisfied' and shown(order) == []
    order.move('order', 'completed')
    assert order.read()['state'] == 'completed'
    order.balanced()
    passed('each parcel attests its shipping and its delivery once, the step settles with the last parcel, and then the order completes')


def refused_flow(goods):
    """A flow that completes an unpaid order gets the refusal of the other interfaces."""
    label = {locale: 'Complete at once' for locale in ('en', 'de', 'fr', 'es')}
    steps = [{'kind': 'action', 'id': state, 'action': 'action.set.order.state', 'config': {'kind': 'order', 'state': state}, 'next': following}
             for state, following in (('in_progress', 'completed'), ('completed', None))]
    flow = {'name': label, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'}, 'action': 'pipeline',
            'instruction': label, 'locale': 'en-GB', 'pipeline': {'entry': 'in_progress', 'nodes': steps}}
    saved = call('/api/automation/flows/complete_at_once', {'revision': 0, 'data': flow}, AH, 'PUT')
    order = place([goods], MANUAL)
    job = json.loads(sql("SELECT to_jsonb(j) FROM flow_jobs j WHERE tenant=:'shop' AND flow='complete_at_once';"))
    assert job['state'] == 'failed' and names(RETAIL[2:]) in job['error'], job
    assert order.read()['state'] == 'in_progress' and order.states()['ship_parcel'] == 'pending'
    call('/api/automation/flows/complete_at_once', {'revision': saved['revision'], 'data': {**flow, 'active': False}}, AH, 'PUT')
    order.balanced()
    passed('a flow that completes an order with open obligations fails with the same answer')


def final_state(goods):
    """A final state the shop added is reached like completion: only without open obligations."""
    machine = call('/api/merchant/order-state-machine', h=AH)
    names_of = lambda text: {locale: text for locale in ('en', 'de', 'fr', 'es')}
    machine['data']['states'].append({'id': 'archived', 'label': names_of('Archived'), 'terminal': True})
    machine['data']['transitions'].append({'id': 'archive', 'from': 'in_progress', 'to': 'archived', 'label': names_of('Archive')})
    call('/api/merchant/order-state-machine', {'revision': machine['revision'], 'data': machine['data']}, AH, 'PUT')
    order = place([goods], MANUAL)
    order.move('order', 'in_progress')
    archive = next(a for a in order.read()['workflow']['actions'] if a['state'] == 'archived')
    assert archive['enabled'] is False and archive['reason'] == 'openObligations', archive
    before = order.everything()
    assert order.move('order', 'archived', expected=409)['errors'][0]['detail'] == names(RETAIL[2:])
    assert order.everything() == before
    order.move('payment', 'paid')
    for state in ('shipped', 'delivered'):
        order.move('delivery', state)
    assert order.move('order', 'archived')['state'] == 'archived' and shown(order) == []
    order.balanced()
    passed('a final state the shop added is refused with the open steps as well, and reached without them')


def confirmed():
    """Steps no payment or parcel settles are confirmed from the order screen, and then the order completes."""
    order = place([bought(SLOT, 7000, 8000), bought(SERVICE), bought(LOAN, 7000, 8000)], MANUAL)
    order.move('order', 'in_progress')
    order.move('payment', 'paid')
    for index, _ in enumerate(order.read()['deliveries']):
        for state in ('shipped', 'delivered'):
            order.move('delivery', state, deliveryIndex=index)
    seen = []
    while steps := order.read()['workflow']['openObligations']:
        assert order.move('order', 'completed', expected=409)['errors'][0]['detail'] == names(shown(order))
        waiting = [s['nodeKey'] for s in steps if s['state'] == 'pending' and 'confirm' in s]
        assert not waiting, waiting
        step = next(s for s in steps if 'confirm' in s)
        seen.append((step['nodeKey'], step['confirm'].get('action')))
        if step['confirm']['kind'] == 'rental':
            call(COMMERCE + '/rentals/transition', {k: step['confirm'][k] for k in ('id', 'action', 'revision')}, AH)
        else:
            agreement = call(f'{COMMERCE}/agreements/{order.id}', h=AH)
            revision = agreement.get('revision', agreement['settlementRevision'])
            settle = {'agreementId': order.id, 'revision': revision, 'obligation': step['nodeKey']}
            call(COMMERCE + '/agreements/settle', settle, AH)
            call(COMMERCE + '/agreements/settle', settle, AH, expected=409)
    assert sorted(seen) == [('capacity_1_provide', None), ('rental_1_hand_over', 'handover'), ('rental_1_return', 'return_clean'),
                            ('rental_1_settle_deposit', 'close'), ('service_1_accept', None), ('service_1_perform', None)], seen
    assert order.move('order', 'completed')['state'] == 'completed'
    order.balanced()
    passed('the order screen says how a booking, a service and a rental are confirmed, and with them the order completes')


def over(goods, gear):
    """An order that is over promises nothing more, and a cancelled one gives nothing out."""
    ended = place([bought(LOAN, 9000, 9500)], MANUAL)
    lent = lambda order: json.loads(sql("SELECT jsonb_agg(jsonb_build_object('id',id,'state',state,'revision',revision)) FROM order_rentals WHERE tenant=:'shop' AND order_id=:'id';", id=order.id))
    held = lent(ended)[0]
    ended.move('order', 'cancelled')
    done = place([goods], MANUAL)
    done.move('order', 'in_progress')
    done.move('payment', 'paid')
    for state in ('shipped', 'delivered'):
        done.move('delivery', state)
    done.move('order', 'completed')
    before = ended.everything(), done.everything()

    def refused(path, body):
        answer = call(COMMERCE + path, body, AH, expected=409)['errors'][0]['detail']
        assert answer == 'terminalOrder', (path, answer)

    refused('/rentals/transition', {'id': held['id'], 'action': 'handover', 'revision': held['revision']})
    refused('/entitlements', {'orderId': ended.id, 'subjectId': 'late', 'holderId': 'late', 'paid': True})
    for order in (ended, done):
        refused('/rentals', {'id': 'late-' + key(), 'orderId': order.id, 'resourceKey': gear, 'depositMinor': 5000})
        refused('/entitlements', {'orderId': order.id, 'subjectId': 'late', 'holderId': 'late', 'paid': False})
        refused('/capacity/reserve', {'orderId': order.id, 'resourceKey': gear, 'startsAt': 9000, 'endsAt': 9500, 'quantity': 1})
    assert (ended.everything(), done.everything()) == before and lent(ended) == [held]
    assert sql("SELECT count(*) FROM capacity_allocations WHERE tenant=:'shop' AND resource_key=:'gear' AND starts_at=9000 AND state<>'released';", gear=gear) == '0'
    # Access the shop gives away afterwards leaves nothing open.
    call(COMMERCE + '/entitlements', {'orderId': done.id, 'subjectId': 'gift', 'holderId': 'gift', 'paid': True}, AH)
    assert shown(done) == [] and done.read()['state'] == 'completed'

    # Handing over and cancelling at the same moment: one of them wins, never both.
    for turn in range(4):
        order = place([bought(LOAN, 9000, 9500)], MANUAL)
        held, revision, results = lent(order)[0], order.read()['revision'], {}

        def attempt(name, path, body):
            request = urllib.request.Request(BASE + path, data=json.dumps(body).encode(), headers={'Content-Type': 'application/json', **AH}, method='POST')
            try:
                with urllib.request.urlopen(request, timeout=30) as answer:
                    results[name] = answer.status
            except urllib.error.HTTPError as error:
                with error:
                    results[name] = error.code

        both = [threading.Thread(target=attempt, args=args) for args in (
            ('handover', COMMERCE + '/rentals/transition', {'id': held['id'], 'action': 'handover', 'revision': held['revision']}),
            ('cancel', f'/api/merchant/orders/{order.id}/transition', {'kind': 'order', 'state': 'cancelled', 'revision': revision}))]
        for thread in both if turn % 2 else reversed(both):
            thread.start()
        for thread in both:
            thread.join()
        assert sorted(results.values()) == [200, 409], results
        out = lent(order)[0]['state'] == 'handed_over'
        assert out == (order.read()['state'] != 'cancelled') == (results['handover'] == 200), results
        if out:
            back = call(COMMERCE + '/rentals/transition', {'id': held['id'], 'action': 'return_clean', 'revision': held['revision'] + 1}, AH)
            assert back['capacityReleased'] is True
    passed('an order that is over takes no new promise, and goods are either handed over or their order is cancelled')


def simulated(goods):
    """The simulated card is authorized at checkout and captured when the order is completed."""
    order = place([goods], SIMULATED)
    total = order.read()['money']['minor']
    order.move('order', 'in_progress')
    for state in ('shipped', 'delivered'):
        order.move('delivery', state)
    assert order.states() == {**dict.fromkeys(RETAIL, 'pending'), 'allocate_stock': 'satisfied', 'book_receivable': 'satisfied', 'capture_payment': 'ready'}
    assert [o['recorded'] for o in order.read()['workflow']['openObligations']] == [False, True, True]
    order.move('order', 'completed')
    assert set(order.states().values()) == {'satisfied'} and order.balances() == {'cash': total, 'revenue': -total}
    order.balanced()
    passed('parcels that left before the payment stay recorded and settle in order once completion captures the payment')


def cancelled(goods, room):
    """Cancelling gives back stock, windows and receivable; the revision it was shown decides."""
    on_hand = stock(goods)
    order = place([goods, bought(SLOT, 5000, 6000)], MANUAL)
    total = order.read()['money']['minor']
    assert order.balances() == {'receivable': total, 'revenue': -total} and stock(goods) == on_hand - 1
    held = "SELECT string_agg(DISTINCT state, ',') FROM {} WHERE tenant=:'shop' AND {}=:'room' AND {}=5000;"
    windows = lambda: (sql(held.format('capacity_allocations', 'resource_key', 'starts_at'), room=room),
                       sql(held.format('kernel_allocations', 'pool_id', 'extract(epoch FROM slot_start)'), room='pool:' + room))
    assert windows() == ('committed', 'committed'), windows()
    before, revision = order.everything(), order.read()['revision']
    for kind, state in (('order', 'cancelled'), ('payment', 'paid'), ('delivery', 'shipped')):
        assert order.move(kind, state, expected=409, revision=revision + 1)['errors'][0]['detail'] == 'Order revision changed'
        assert order.move(kind, state, expected=409, revision=revision - 1 or 99)['errors'][0]['detail'] == 'Order revision changed'
    assert order.everything() == before and stock(goods) == on_hand - 1
    passed('a stale revision changes neither the order nor its agreement, books, stock or windows')

    ending = {'requestKey': key(), 'revision': revision}
    ended = order.move('order', 'cancelled', **ending)
    assert order.move('order', 'cancelled', **ending) == ended
    assert order.balances() == {}, order.balances()
    accounts = {a['accountKind']: a['balanceMinor'] for a in order.kernel()['ledgerAccounts'] if a['accountKind'] in ('receivable', 'revenue')}
    assert accounts == {'receivable': 0, 'revenue': 0} and order.posted('cancel') == 1
    assert {k: v for k, v in order.states().items() if v != 'cancelled'} == {k: 'satisfied' for k in ('allocate_stock', 'book_receivable', 'capacity_1_reserve')}
    assert windows() == ('released', 'released') and stock(goods) == on_hand and shown(order) == []
    order.balanced()
    # The window is free for the next buyer.
    again = place([bought(SLOT, 5000, 6000)], MANUAL)
    assert again.states()['capacity_1_reserve'] == 'satisfied'
    passed('cancelling brings receivable and revenue to 0, cancels what is open and frees stock and windows once')


def earlier_release(goods):
    """An order whose payment and first steps were stored without telling its agreement."""
    order = place([goods], MANUAL)
    total = order.read()['money']['minor']
    before = order.states()
    sql("""UPDATE orders SET data = jsonb_set(jsonb_set(data, '{payment,state}', '"paid"'), '{state}', '"in_progress"')
        WHERE tenant=:'shop' AND id=:'order';""", order=order.id)
    assert shown(order) == ['ship_parcel', 'attest_delivery'] and order.states() == before and order.posted('capture') == 0
    order.move('delivery', 'shipped')
    assert order.balances() == {'cash': total, 'revenue': -total} and order.posted('capture') == 1
    assert {k: v for k, v in order.states().items() if v != 'satisfied'} == {'attest_delivery': 'ready'}
    order.move('delivery', 'delivered')
    assert order.move('order', 'completed')['state'] == 'completed' and order.posted('capture') == 1
    order.balanced()
    passed('an order paid before its changes were recorded does not ask for its payment, and its next change books it once')


def rental(gear):
    """Lent goods hold the order: it is neither cancelled nor completed before they are back."""
    order = place([bought(LOAN, 5000, 6000)], MANUAL)
    id = 'rent-' + SUFFIX
    held = call(COMMERCE + '/rentals', {'id': id, 'orderId': order.id, 'resourceKey': gear, 'depositMinor': 5000}, AH)

    def move(action, revision):
        return call(COMMERCE + '/rentals/transition', {'id': id, 'action': action, 'revision': revision}, AH)['rental']['revision']

    out = move('handover', held['revision'])
    assert order.move('order', 'cancelled', expected=409)['errors'][0]['detail'] == 'returnFirst'
    order.move('order', 'in_progress')
    assert 'rental_2_return' in order.move('order', 'completed', expected=409)['errors'][0]['detail']
    back = move('return_clean', out)
    move('close', back)
    order.move('order', 'cancelled')
    assert not {'ready', 'pending'} & set(order.states().values()) and order.balances() == {}
    order.balanced()
    passed('an order with lent goods is neither completed nor cancelled before the goods are back')


def same_article(provider):
    """One article is sold twice in the same order, alone and as an offer, beside a service that takes no stock."""
    offered, service = bought(GOODS), bought(SERVICE)
    sku, before = CARRIERS[GOODS], stock(CARRIERS[GOODS])
    order = paid(provider, [sku, offered, service])
    held = [json.loads(sql(f"SELECT coalesce(jsonb_object_agg(product_id, quantity), '{{}}') FROM {table} WHERE tenant=:'shop' AND {column}=:'id';", id=id))
            for table, column, id in (('inventory_reservations', 'attempt_id', order.attempt()), ('order_inventory_reservations', 'order_id', order.id))]
    assert held == [{sku: 2}, {sku: 2}] and before - stock(sku) == 2, (held, before, stock(sku))
    order.balanced()
    passed('an order that sells an article alone and as an offer is paid through a provider and holds both pieces once')


def generic_provider(provider, goods):
    """Captures, refunds and repeated or lost provider reports of the neutral provider."""
    order = place([goods], CARD)
    total = order.read()['money']['minor']
    until(lambda: order.payment() == 'ready', 'payment ready')
    assert order.balances() == {'receivable': total, 'revenue': -total} and order.posted('capture') == 0
    provider.reference[order.attempt()] = 'approved'
    event = key()
    for _ in range(3):
        webhook(order, event=event)
    until(lambda: order.payment() == 'captured', 'webhook captured')
    webhook(order, event=event)
    webhook(order)
    idle(order)
    assert order.posted('capture') == 1 and len(order.facts('payment.captured')) == 1 and provider.captures(order.attempt()) == 1
    assert order.balances() == {'cash': total, 'revenue': -total} and order.states()['capture_payment'] == 'satisfied'
    receipt = order.facts('payment.captured')[0]
    assert 'CAP-' + order.attempt() in receipt['receipt'] and receipt['amountMinor'] == total, receipt
    passed('a webhook that arrives five times books and attests one capture, named by its receipt')

    refund(order, 400, 'partially_refunded')
    assert order.balances() == {'cash': total - 400, 'refunds': 400, 'revenue': -total}
    refund(order, total - 400, 'refunded')
    webhook(order)
    idle(order)
    assert order.balances() == {'refunds': total, 'revenue': -total} and order.posted('refund') == 2
    assert [f['amountMinor'] for f in order.facts('payment.refunded')] == [400, total - 400]
    order.balanced()
    passed('partial and full refunds are booked once each and attested on the payment')

    lost = place([goods], CARD)
    until(lambda: lost.payment() == 'ready', 'payment ready')
    attempt = lost.attempt()
    captured_unheard(provider, lost)
    assert lost.payment() == 'ready' and lost.posted('capture') == 0 and lost.balances() == {'receivable': total, 'revenue': -total}
    assert lost.states()['capture_payment'] == 'ready' and lost.facts('payment.captured') == []
    lost.balanced()
    provider.silent.discard(attempt)
    reconcile(lost)
    until(lambda: lost.payment() == 'captured', 'reconciled')
    idle(lost)
    assert lost.posted('capture') == 1 and lost.balances() == {'cash': total, 'revenue': -total} and provider.captures(attempt) == 1
    lost.balanced()
    passed('an uncertain capture books nothing until the provider confirms it, and then once')

    ended = place([goods], CARD)
    until(lambda: ended.payment() == 'ready', 'payment ready')
    call(f'/store-api/payments/{ended.attempt()}/cancel', {}, {**ended.h, 'Idempotency-Key': key()})
    until(lambda: ended.payment() == 'cancelled', 'payment cancelled')
    assert ended.balances() == {} and not {'ready', 'pending'} & set(ended.states().values())
    ended.balanced()
    passed('a payment the buyer gives up ends the order and its receivable')


def unclear(order, operation):
    """The operation of the order whose result nobody knows, as the shop lists it."""
    listed = call('/api/payments/unclear', h=AH)
    return next((o for o in listed['operations'] if o['orderId'] == order.id and o['operation'] == operation), None)


def later(order, seconds):
    """So much time passes for the unclear operations of the order."""
    sql("""UPDATE payment_jobs SET unclear_since=unclear_since-make_interval(secs=>:'seconds'::int), available_at=now()
        WHERE tenant=:'shop' AND attempt_id=:'attempt' AND state='uncertain' AND unclear_since IS NOT NULL;""", attempt=order.attempt(), seconds=str(seconds))


def job(order, operation):
    return sql("SELECT state FROM payment_jobs WHERE tenant=:'shop' AND attempt_id=:'attempt' AND operation=:'operation' ORDER BY created_at DESC LIMIT 1;",
               attempt=order.attempt(), operation=operation)


def give_back(order, minor):
    call(f'/api/payments/{order.attempt()}/refund', {'approve': True, 'amountMinor': minor}, {**AH, 'Idempotency-Key': key()})


def unheard_operations(provider, goods):
    """Operations whose answer got lost: the shop asks, sends nothing twice, and ends with the truth or with a person."""
    order = place([goods], CARD)
    until(lambda: order.payment() == 'ready', 'payment ready')
    attempt, total = order.attempt(), order.read()['money']['minor']
    captured_unheard(provider, order)
    for asked in range(1, 4):
        until(lambda: len(provider.sent(attempt, 'reconcile')) >= asked, 'the provider is asked')
        until(lambda: unclear(order, 'capture')['checks'] == asked and job(order, 'capture') == 'uncertain', 'the question stays open')
        later(order, 1)
    waiting = unclear(order, 'capture')
    assert waiting['amountMinor'] == total and waiting['nextCheckAt'] and waiting['reviewSince'] is None, waiting
    status = call(f"/api/payments/jobs/{waiting['id']}", h=AH)
    assert status['state'] == 'uncertain' and status['asking'] is True, status
    call(f'/store-api/payments/{attempt}/capture', {}, {**order.h, 'Idempotency-Key': key()}, expected=409)
    provider.silent.discard(attempt)
    later(order, 1)
    until(lambda: order.payment() == 'captured', 'the provider confirms by itself')
    idle(order)
    assert job(order, 'capture') == 'succeeded' and provider.sent(attempt, 'capture') == [waiting['id']]
    assert order.balances() == {'cash': total, 'revenue': -total} and order.posted('capture') == 1 and unclear(order, 'capture') is None
    passed('a capture without an answer is asked about until the provider confirms it, and it is sent once')

    provider.silent.add(attempt)
    give_back(order, 300)
    until(lambda: job(order, 'refund') == 'uncertain', 'the refund is unclear')
    assert order.balances() == {'cash': total, 'revenue': -total}
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': total}, {**AH, 'Idempotency-Key': key()}, expected=409)
    provider.silent.discard(attempt)
    until(lambda: order.payment() == 'partially_refunded', 'the refund is confirmed')
    assert len(provider.sent(attempt, 'refund')) == 1 and order.balances() == {'cash': total - 300, 'refunds': 300, 'revenue': -total}
    order.balanced()
    passed('a refund without an answer holds its amount back and is booked once the provider lists it')

    provider.deaf.add(attempt)
    give_back(order, 400)
    until(lambda: job(order, 'refund') == 'uncertain', 'the second refund is unclear')
    before = len(provider.sent(attempt, 'reconcile'))
    until(lambda: len(provider.sent(attempt, 'reconcile')) > before, 'the provider does not know it')
    until(lambda: unclear(order, 'refund')['checks'] > 0, 'asked')
    assert job(order, 'refund') == 'uncertain' and len(provider.sent(attempt, 'refund')) == 2, 'a request on its way may still arrive'
    provider.deaf.discard(attempt)
    later(order, 90)
    until(lambda: job(order, 'refund') == 'succeeded', 'the refund is sent again')
    idle(order)
    first, *again = provider.sent(attempt, 'refund')[1:]
    assert again == [first] and order.balances() == {'cash': total - 700, 'refunds': 700, 'revenue': -total}
    order.balanced()
    passed('a refund the provider does not know is sent again with its key once it cannot arrive any more')

    provider.refusing.add(attempt)
    give_back(order, 100)
    until(lambda: job(order, 'refund') == 'failed', 'the refusal is final')
    provider.refusing.discard(attempt)
    assert len(provider.sent(attempt, 'refund')) == 4 and unclear(order, 'refund') is None
    passed('a refusal the provider confirms ends the operation without a second try')
    return order


def person_decides(provider, order):
    """After a day of silence a person decides, and only what the provider confirms counts as done."""
    attempt, total = order.attempt(), order.read()['money']['minor']

    def handed_over():
        until(lambda: job(order, 'refund') == 'uncertain', 'the refund is unclear')
        call(f"/api/payments/unclear/{unclear(order, 'refund')['id']}", {'decision': 'not_executed', 'approve': True}, AH, expected=409)
        later(order, 25 * 3600)
        until(lambda: unclear(order, 'refund')['reviewSince'], 'a person is asked')
        return unclear(order, 'refund')

    provider.silent.add(attempt)
    provider.deaf.add(attempt)
    give_back(order, 200)
    task = handed_over()
    path = '/api/payments/unclear/' + task['id']
    assert task['nextCheckAt'] is None and task['canDecide'] and call('/api/payments/unclear', h=AH)['waiting'] == 1
    told = json.loads(sql("SELECT jsonb_agg(data) FROM outbox WHERE tenant=:'shop' AND kind='payment.clarification_required' AND data->>'orderId'=:'order';", order=order.id))
    assert len(told) == 1 and told[0]['jobId'] == task['id'] and told[0]['operation'] == 'refund' and told[0]['amountMinor'] == 200, told
    asked = len(provider.sent(attempt, 'reconcile'))
    sql("UPDATE payment_jobs SET available_at=now() WHERE tenant=:'shop' AND id=:'id';", id=task['id'])
    time.sleep(2)
    assert len(provider.sent(attempt, 'reconcile')) == asked, 'the worker leaves it to the person'
    call(path, {'decision': 'not_executed'}, AH, expected=400)
    call(path, {'decision': 'executed', 'approve': True}, AH, expected=400)
    call('/api/payments/unclear/' + key(), {'decision': 'ask', 'approve': True}, AH, expected=404)
    call(path, {'decision': 'ask', 'approve': True}, AH)
    until(lambda: len(provider.sent(attempt, 'reconcile')) > asked, 'asked once more')
    until(lambda: unclear(order, 'refund')['reviewSince'], 'and still unclear')
    call(path, {'decision': 'not_executed', 'approve': True}, AH)
    call(path, {'decision': 'not_executed', 'approve': True}, AH, expected=404)
    assert job(order, 'refund') == 'failed' and order.balances() == {'cash': total - 700, 'refunds': 700, 'revenue': -total}
    decided = json.loads(sql("SELECT response FROM payment_jobs WHERE tenant=:'shop' AND id=:'id';", id=task['id']))
    assert decided['notExecutedBy'], decided
    provider.deaf.discard(attempt)
    provider.silent.discard(attempt)
    refund(order, total - 700, 'refunded')
    assert order.balances() == {'refunds': total, 'revenue': -total}
    order.balanced()
    passed('after a day without a word a person is asked once, decides, and the refund can be started anew')


def broken_kernel(provider, goods):
    """While the kernel refuses to book, no payment changes either."""
    order, manual = place([goods], CARD), place([goods], MANUAL)
    until(lambda: order.payment() == 'ready', 'payment ready')
    attempt = order.attempt()
    captured_unheard(provider, order)
    sql(f"""CREATE FUNCTION refuse_booking() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'fixture refuses to book'; END $$;
        CREATE TRIGGER refuse_booking BEFORE INSERT ON kernel_ledger_transactions FOR EACH ROW
        WHEN (NEW.idempotency_key LIKE 'order:{order.id}:%' OR NEW.idempotency_key LIKE 'order:{manual.id}:%') EXECUTE FUNCTION refuse_booking();""")
    try:
        before = order.everything(), manual.everything()
        failed = manual.move('payment', 'paid', expected=500)['errors'][0]['detail']
        assert failed == 'The agreement of the order could not be updated', failed
        provider.silent.discard(attempt)
        reconcile(order)
        until(lambda: sql("SELECT count(*) FROM payment_jobs WHERE tenant=:'shop' AND attempt_id=:'attempt' AND error=:'failed';", attempt=attempt, failed=failed) != '0',
              'the provider confirms the capture and the kernel refuses it')
        assert (order.everything(), manual.everything()) == before
    finally:
        sql('DROP TRIGGER refuse_booking ON kernel_ledger_transactions; DROP FUNCTION refuse_booking();')
    reconcile(order)
    until(lambda: order.payment() == 'captured', 'captured after the kernel works again')
    manual.move('payment', 'paid')
    idle(order)
    assert order.posted('capture') == manual.posted('capture') == 1 and provider.captures(attempt) == 1
    order.balanced()
    manual.balanced()
    passed('a kernel error rolls the payment update back; the same payment is booked once the kernel works again')


def notice(expected=200, **body):
    """A signed notice about a kernel effect."""
    raw = json.dumps({'eventId': key(), 'eventType': 'payment.refunded', **body}).encode()
    stamp = str(int(time.time()))
    signature = hmac.new(SECRET.encode(), stamp.encode() + b'.' + raw, hashlib.sha256).hexdigest()
    return call(COMMERCE + '/ops/psp/webhook', h={**AH, 'X-Psp-Signature': f't={stamp},v1={signature}'}, raw=raw, expected=expected)


def kernel_effects(provider, goods):
    """An effect of a kernel agreement that moves money ends with the shop's payment records, and with nothing else."""
    order = paid(provider, [goods])
    attempt, total, before = order.attempt(), order.read()['money']['minor'], order.everything()
    answer = notice(409, agreementId=order.kernel()['agreement']['id'], amountMinor=100, unit='EUR')
    assert 'payment provider' in answer['errors'][0]['detail'], answer
    assert order.everything() == before
    passed('a signed notice about a kernel effect cannot book money on an order')

    model, me = 'effects-' + SUFFIX, 'effects-merchant'
    call(COMMERCE + '/eis/setup', {
        'principals': [{'id': me, 'partyRef': 'party:' + me, 'displayKind': 'operator', 'active': True}],
        'mandates': [{'id': 'm-' + me, 'principalId': me, 'role': 'merchant', 'allowedActions': ['*'], 'active': True}],
        'blueprints': [{**json.loads((ROOT / 'profiles/dtc-retail/blueprint.json').read_text()), 'modelId': model, 'version': '1.0.0'}],
        'offers': [{'id': model, 'modelLockId': model + '@1.0.0', 'offerVersion': 1, 'parameters': {'unitMinor': 2500, 'currency': 'EUR'}, 'active': True}],
    }, AH)

    def execute(verb, args, expected=200):
        return call(COMMERCE + '/eis/execute', {'verb': verb, 'args': args, 'principalId': me, 'idempotencyKey': key()}, AH, expected=expected)

    def effect(minor):
        """A refund the agreement asks for, right after it was handed to the payment ledger."""
        quote = execute('request_quote', {'offerId': model, 'offerVersion': 1, 'valuationInput': {
            'selectionKey': key(), 'unitMinor': 2500, 'quantity': 1, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR'}})
        agreement = execute('commit_agreement', {'quoteId': quote['result']['quote']['id']})['result']['agreement']['id']
        space = call(f'{COMMERCE}/eis/action-space?agreementId={agreement}&principalId={me}', h=AH)
        step = next(a['defaults'] for a in space['actions'] if a['verb'] == 'submit_attestation')
        return execute('submit_attestation', {
            'agreementId': agreement, 'obligationId': step['obligationId'], 'attestationType': step['attestationType'], 'proofDigest': '3' * 64,
            'outboxEffect': {'adapterId': 'effect.psp', 'action': 'refund', 'payload': {'orderId': order.id, 'amountMinor': minor}, 'dispatchOutsideTx': True},
        })['result']['outboxEffect']

    def stored(one):
        return json.loads(sql("SELECT jsonb_build_object('state',state,'externalRef',external_ref) FROM kernel_outbox_effects WHERE tenant=:'shop' AND id=:'id';", id=one['id']))

    # The worker settles the effect with the payment job; nobody asks for it.
    first = effect(100)
    until(lambda: stored(first)['state'] == 'confirmed', 'the effect ends with its payment')
    made = sql("SELECT response->'refund'->>'id' FROM payment_jobs WHERE tenant=:'shop' AND attempt_id=:'attempt' AND operation='refund';", attempt=attempt)
    assert made and stored(first)['externalRef'] == made and len(provider.sent(attempt, 'refund')) == 1, (made, stored(first), provider.sent(attempt, 'refund'))
    passed('an effect of the kernel is confirmed by the payment worker with the reference of its refund')

    # While the provider is silent no notice confirms the effect, whatever reference it names.
    provider.silent.add(attempt)
    second = effect(200)
    until(lambda: job(order, 'refund') == 'uncertain', 'the refund of the effect is unclear')
    for reference in ('invented-reference', made):
        notice(409, effectId=second['id'], externalRef=reference)
    assert stored(second) == {'state': 'unknown', 'externalRef': None}, stored(second)
    provider.silent.discard(attempt)
    later(order, 90)
    until(lambda: stored(second)['state'] == 'confirmed', 'the answer of the provider settles the effect')
    known = stored(second)['externalRef']
    assert known not in ('', made) and len(set(provider.sent(attempt, 'refund'))) == 2
    notice(409, effectId=second['id'], externalRef='invented-reference')
    notice(409, effectId=second['id'], externalRef=known, agreementId=order.kernel()['agreement']['id'])
    heard = notice(effectId=second['id'], externalRef=known)
    assert heard['duplicate'] and not heard['applied'] and heard['effect'] == {'id': second['id'], 'state': 'confirmed', 'externalRef': known}, heard
    idle(order)
    assert order.balances() == {'cash': total - 300, 'refunds': 300, 'revenue': -total}
    order.balanced()
    passed('a notice confirms only what the payment records of the shop already know')


def paypal(url, goods):
    """The PayPal path: approval, capture and refund at the provider's own receipts."""
    order = place([goods], PAYPAL)
    total = order.read()['money']['minor']
    until(lambda: order.payment() == 'ready', 'PayPal ready')
    request = urllib.request.Request(f'{url}/fixture/approve/MOCK-{order.attempt()}', data=b'{}', method='PUT')
    urllib.request.urlopen(request, timeout=10).close()
    call(f'/store-api/payments/{order.attempt()}/reconcile', {}, {**order.h, 'Idempotency-Key': key()})
    until(lambda: order.payment() == 'captured', 'PayPal captured')
    assert order.balances() == {'cash': total, 'revenue': -total} and order.states()['capture_payment'] == 'satisfied'
    refund(order, 300, 'partially_refunded')
    assert order.balances() == {'cash': total - 300, 'refunds': 300, 'revenue': -total}
    order.balanced()
    passed('PayPal captures and refunds book under their receipts')

    def paypal_does(path):
        with urllib.request.urlopen(urllib.request.Request(f'{url}/fixture/{path}', data=b'{}', method='PUT'), timeout=10) as answer:
            assert answer.status == 200

    paypal_does('lose/refund')
    give_back(order, 500)
    until(lambda: job(order, 'refund') == 'succeeded', 'PayPal lists the refund it did not confirm')
    assert order.balances() == {'cash': total - 800, 'refunds': 800, 'revenue': -total}
    # The merchant refunds the rest at PayPal, which reports it with the order.
    rest = f'{(total - 800) / 100:.2f}'
    paypal_does(f'refund/MOCK-{order.attempt()}/{rest}')
    reconcile(order)
    until(lambda: order.payment() == 'refunded', 'the refund at PayPal is booked')
    reconcile(order)
    idle(order)
    assert order.balances() == {'refunds': total, 'revenue': -total} and order.posted('refund') == 3
    order.balanced()
    passed('a refund at PayPal itself, and one whose answer got lost, are booked once from the order PayPal reports')


def disputes(provider, goods):
    """Money a bank takes back leaves the cash account, returns with a won dispute and is a loss with a lost one."""
    won, lost = paid(provider, [goods]), paid(provider, [goods])
    total = won.read()['money']['minor']

    def report(order, *state):
        provider.dispute(order.attempt(), total, *state, id='dp-' + order.id)
        webhook(order, topic='dispute')
        webhook(order, topic='dispute')
        idle(order)

    for order in (won, lost):
        report(order)
        until(lambda: order.balances() == {'disputed': total, 'revenue': -total}, 'dispute booked')
        assert order.posted('dispute_opened') == 1
        order.balanced()
    report(won, 'won', total, total)
    until(lambda: won.balances() == {'cash': total, 'revenue': -total}, 'won dispute booked')
    report(lost, 'lost', total, 0)
    until(lambda: lost.balances() == {'dispute_losses': total, 'revenue': -total}, 'lost dispute booked')
    assert (won.posted('dispute_won'), lost.posted('dispute_lost')) == (1, 1)
    assert [f['disputeId'] for f in lost.facts('payment.dispute_lost')] == ['dp-' + lost.id]
    won.balanced()
    lost.balanced()
    passed('a dispute moves the withdrawn money once, and once more when it is won or lost')


def file(order):
    """The buyer declares the withdrawal at the storefront."""
    policy = call('/store-api/legal', h=order.h)
    assert policy['policyVersion']
    return call('/store-api/legal/requests', {'kind': 'withdrawal', 'name': 'Fixture Buyer', 'email': 'fixture@example.test', 'reference': 'as claimed',
                                              'message': 'I withdraw', 'requestKey': key()}, order.h)['id']


def review(request, state, revision=1, expected=200, **more):
    return call(f'/api/merchant/legal/requests/{request}', {'revision': revision, 'state': state, 'note': 'Checked', **more}, AH, 'PUT', expected)


def withdraw(order, **more):
    """The shop accepts a withdrawal of the order; the entry its document keeps."""
    request = file(order)
    review(request, 'completed', orderReference=order.id, **more)
    return next(entry for entry in order.read()['returns'] if entry['id'] == request)


def back(order, entry, **more):
    """The goods of a withdrawal arrived."""
    return order.move('return', 'received', returnId=entry['id'], **more)


def parcels(order):
    return [parcel['state'] for parcel in order.read()['deliveries']]


def returned(order):
    """The steps of the withdrawals of an order."""
    return {name: state for name, state in order.states().items() if name.startswith('return_')}


def owed(order):
    """What the order screen says is still to be paid back, by step."""
    return {step['nodeKey']: step['owed']['amountMinor'] for step in order.read()['workflow']['openObligations'] if step.get('owed')}


def withdrawals(provider, goods):
    """The review of a withdrawal ends the contract or opens the return."""
    open_order = place([goods], MANUAL)
    request, before = file(open_order), open_order.everything()
    review(request, 'completed', expected=409, orderReference='no-such-order')
    assert open_order.everything() == before
    number = open_order.read()['orderNumber']
    answer = review(request, 'completed', orderReference=number)
    assert (answer['orderId'], answer['orderNumber']) == (open_order.id, number), answer
    assert open_order.read()['state'] == 'cancelled' and open_order.balances() == {} and parcels(open_order) == ['withdrawn']
    open_order.balanced()

    declined = place([goods], MANUAL)
    review(file(declined), 'declined', orderReference=declined.id)
    assert declined.states()['capture_payment'] == 'ready' and len(declined.facts('withdrawal.declined')) == 1

    # A parcel that left is a return; the order ends once the goods are back and the money was returned, in any order.
    ends = []
    for goods_first in (True, False):
        shipped = paid(provider, [goods])
        total = shipped.read()['money']['minor']
        shipped.move('delivery', 'shipped')
        shipped.move('delivery', 'delivered')
        on_hand = stock(goods)
        entry = withdraw(shipped)
        assert entry['state'] == 'expected' and entry['whole'] and entry['refundMinor'] == total, entry
        assert returned(shipped) == {'return_1_receive': 'ready', 'return_1_refund': 'pending'}, shipped.states()
        assert shown(shipped) == ['return_1_receive', 'return_1_refund'] and owed(shipped) == {'return_1_refund': total}
        if goods_first:
            back(shipped, entry)
            assert parcels(shipped) == ['returned'] and returned(shipped)['return_1_refund'] == 'ready'
        refund(shipped, total, 'refunded')
        if not goods_first:
            assert shipped.read()['state'] == 'placed' and shown(shipped) == ['return_1_receive', 'return_1_refund'] and owed(shipped) == {}
            back(shipped, entry)
        until(lambda: shipped.read()['state'] == 'cancelled', 'the withdrawn order is over')
        assert shipped.read()['payment']['state'] == 'refunded' and stock(goods) == on_hand, 'the shop restocks what came back itself'
        assert returned(shipped) == dict.fromkeys(('return_1_receive', 'return_1_refund'), 'satisfied')
        assert shipped.balances() == {'refunds': total, 'revenue': -total}
        back(shipped, entry, expected=409)
        shipped.balanced()
        ends.append(shipped)

    # A paid order nothing left of: its parcel stays, also for a carrier and an agent, and the refund ends it.
    captured = paid(provider, [goods])
    on_hand = stock(goods)
    entry = withdraw(captured)
    assert entry['state'] == 'received' and stock(goods) == on_hand + 1 and parcels(captured) == ['withdrawn']
    states = captured.states()
    assert (states['ship_parcel'], states['attest_delivery'], states['return_1_refund']) == ('cancelled', 'cancelled', 'ready'), states
    before = captured.everything()
    captured.move('delivery', 'shipped', expected=409)
    captured.move('delivery', 'delivered', expected=409)
    refused = tool('merchant.order.transition', {'id': captured.id, 'revision': captured.read()['revision'], 'kind': 'delivery', 'state': 'shipped'})
    assert refused['isError'] and captured.everything() == before, refused
    refund(captured, total, 'refunded')
    assert captured.read()['state'] == 'cancelled' and not {'ready', 'pending'} & set(captured.states().values())
    assert stock(goods) == on_hand + 1
    captured.balanced()
    passed('an accepted withdrawal keeps parcels in the shop, takes back what was shipped, and the refund ends the order')

    # An accepted withdrawal stays with its order, and accepting it again changes nothing there.
    refuse = lambda request, order, **more: review(request, 'completed', 2, 409, orderReference=order.id, **more)['errors'][0]['detail']
    other = place([goods], MANUAL)
    before = other.everything(), captured.everything()
    refused = lambda expected, *args, **more: review(request, *args, expected=expected, **more)['errors'][0]['detail']
    assert refused(409, 'completed', 2, orderReference=other.id) == 'The withdrawal was accepted for another order'
    assert refused(409, 'declined', 2) == refused(409, 'in_review', 2, orderReference=other.id) == 'An accepted withdrawal stays accepted'
    repeated = file(captured)
    matched = review(repeated, 'in_review', orderReference=other.id)
    unnamed = review(repeated, 'completed', matched['revision'], expected=400)['errors'][0]['detail']
    assert unnamed == 'Accepting this withdrawal has to name its order'
    assert (other.everything(), captured.everything()) == before
    # Accepting it again for other pieces is refused, so that nobody believes they were withdrawn as well.
    part = place([{'referencedId': goods, 'quantity': 3}], MANUAL)
    accepted, one = file(part), [{'id': goods, 'quantity': 1}]
    review(accepted, 'completed', orderReference=part.id, positions=one)
    before = part.everything()
    for wrong in ({'positions': [{'id': goods, 'quantity': 3}]}, {}):
        assert refuse(accepted, part, **wrong) == 'The withdrawal was already accepted for other pieces'
    review(accepted, 'completed', 2, orderReference=part.id, positions=one)
    assert part.everything() == before
    part.balanced()

    # Goods sent on invoice come back: nothing was paid, so nothing is owed in either direction. The shop restocks them itself.
    unpaid = place([goods], MANUAL)
    on_hand = stock(goods)
    unpaid.move('delivery', 'shipped')
    entry = withdraw(unpaid)
    assert unpaid.balances() == {} and shown(unpaid) == ['return_1_receive', 'return_1_refund'] and owed(unpaid) == {}
    back(unpaid, entry)
    assert unpaid.read()['state'] == 'cancelled' and shown(unpaid) == [], (unpaid.balances(), shown(unpaid))
    assert stock(goods) == on_hand
    assert returned(unpaid) == dict.fromkeys(('return_1_receive', 'return_1_refund'), 'satisfied')
    unpaid.balanced()
    # With goods that are back already the review alone ends the order.
    unpaid = place([goods], MANUAL)
    unpaid.move('delivery', 'shipped')
    accepted = file(unpaid)
    review(accepted, 'completed', orderReference=unpaid.id, goodsReceived=True)
    assert unpaid.read()['state'] == 'cancelled' and parcels(unpaid) == ['returned'] and shown(unpaid) == []
    after = unpaid.everything()
    review(accepted, 'completed', 2, orderReference=unpaid.id)
    assert unpaid.everything() == after
    unpaid.balanced()

    # Money that went back before the withdrawal was accepted counts for it: nothing leaves and nothing stays open.
    early = paid(provider, [goods])
    refund(early, total, 'refunded')
    accepted = file(early)
    review(accepted, 'completed', orderReference=early.id)
    assert early.read()['state'] == 'cancelled' and parcels(early) == ['withdrawn'] and shown(early) == []
    early.move('delivery', 'shipped', expected=409)
    before = early.everything()
    review(accepted, 'completed', 2, orderReference=early.id)
    assert early.everything() == before and early.posted('refund') == 1
    early.balanced()

    # Two requests about one paid order ask for its money once.
    twice = paid(provider, [goods])
    twice.move('delivery', 'shipped')
    first = file(twice)
    review(first, 'completed', orderReference=twice.id)
    before = twice.everything()
    review(first, 'completed', 2, orderReference=twice.id)
    assert twice.everything() == before and returned(twice)['return_1_receive'] == 'ready'
    review(file(twice), 'completed', orderReference=twice.id)
    assert sorted(returned(twice)) == ['return_1_receive', 'return_1_refund'], twice.states()
    back(twice, twice.read()['returns'][0])
    refund(twice, total, 'refunded')
    assert shown(twice) == [] and twice.balances() == {'refunds': total, 'revenue': -total}
    twice.balanced()

    # While the buyer can still pay, the contract cannot end; without the payment it does.
    paying = place([goods], CARD)
    until(lambda: paying.payment() == 'ready', 'payment ready')
    request, before = file(paying), paying.everything()
    assert 'still open' in review(request, 'completed', expected=409, orderReference=paying.id)['errors'][0]['detail']
    assert paying.everything() == before
    paying.balanced()
    call(f'/store-api/payments/{paying.attempt()}/cancel', {}, {**paying.h, 'Idempotency-Key': key()})
    until(lambda: paying.payment() == 'cancelled', 'payment cancelled')
    review(request, 'completed', orderReference=paying.id)
    assert paying.balances() == {} and len(paying.facts('withdrawal.accepted')) == 1
    paying.balanced()

    # The shop can still collect the rest of an authorization: the withdrawal waits until it did so or released it.
    split = place([{'referencedId': goods, 'quantity': 2}], SPLIT)
    until(lambda: split.payment() == 'ready', 'payment ready')
    approve(provider, split)
    until(lambda: split.payment() == 'authorized', 'payment authorized')
    collect(split, 1000)
    assert split.payment() == 'partially_captured' and split.read()['payment']['canCaptureMore'], split.read()['payment']
    request, before = file(split), split.everything()
    for some in ({}, {'positions': [{'id': goods, 'quantity': 1}]}):
        assert 'still open' in review(request, 'completed', expected=409, orderReference=split.id, **some)['errors'][0]['detail']
    assert split.everything() == before
    collect(split, 500, final=True)
    assert not split.read()['payment']['canCaptureMore'], split.read()['payment']
    review(request, 'completed', orderReference=split.id)
    entry = split.read()['returns'][0]
    assert (entry['refundMinor'], split.balances()) == (1500, {'cash': 1500, 'revenue': -1500}), (entry, split.balances())
    split.balanced()
    passed('an accepted withdrawal keeps its order, owes nothing back that was not paid, and asks for paid money once')


def single_pieces(provider, goods):
    """A withdrawal of some pieces keeps, takes back and pays only those; the rest of the order goes on."""
    three = {'referencedId': goods, 'quantity': 3}
    order = paid(provider, [three, 'notebook'])
    read = order.read()
    total, lines = read['money']['minor'], {line['referencedId']: line for line in read['lineItems']}
    piece = round(lines[goods]['price']['totalPrice'] * 100) // 3
    on_hand = stock(goods)
    for wrong, status in (([], 400), ([{'id': goods, 'quantity': 0}], 400), ([{'id': goods}], 400), ('all', 400),
                          ([{'id': goods, 'quantity': 4}], 409), ([{'id': 'unknown', 'quantity': 1}], 409)):
        before = order.everything()
        review(file(order), 'completed', expected=status, orderReference=order.id, positions=wrong)
        assert order.everything() == before, wrong

    # One piece stays in the shop; the parcel leaves with what is left of it.
    first = withdraw(order, positions=[{'id': goods, 'quantity': 1}])
    assert (first['whole'], first['state'], first['refundMinor']) == (False, 'received', piece), first
    assert parcels(order) == ['open', 'withdrawn'] and stock(goods) == on_hand + 1
    assert order.read()['deliveries'][0]['positions'][0] == {'id': goods, 'quantity': 2}, order.read()['deliveries']
    assert 'return_1_refund' in shown(order) and owed(order) == {'return_1_refund': piece}
    order.move('delivery', 'shipped', deliveryIndex=1, expected=409)
    order.move('delivery', 'shipped', deliveryIndex=0)
    order.move('delivery', 'delivered', deliveryIndex=0)
    states = order.states()
    assert (states['ship_parcel'], states['attest_delivery']) == ('satisfied', 'satisfied'), states

    # A partial refund pays its part and leaves the rest open with its amount.
    refund(order, 100, 'partially_refunded')
    assert order.states()['return_1_refund'] == 'ready' and owed(order) == {'return_1_refund': piece - 100}
    order.balanced()

    # A second piece is with the buyer: it comes back by its own return, filed through the agent's tool.
    request = file(order)
    accepted = tool('merchant.legal.review', {'id': request, 'revision': 1, 'state': 'completed', 'note': 'Checked', 'orderReference': order.id,
                                              'positions': [{'id': goods, 'quantity': 1}]})
    assert not accepted.get('isError'), accepted
    second = next(entry for entry in order.read()['returns'] if entry['id'] == request)
    assert second['coming'] == [{'deliveryIndex': 0, 'id': goods, 'quantity': 1}] and second['refundMinor'] == piece, second
    assert returned(order) == {'return_1_receive': 'satisfied', 'return_1_refund': 'ready', 'return_2_receive': 'ready', 'return_2_refund': 'pending'}
    # The oldest withdrawal is paid first, the next one gets the rest.
    refund(order, piece, 'partially_refunded')
    assert owed(order) == {'return_2_refund': piece - 100} and order.states()['return_1_refund'] == 'satisfied'
    received = [action for action in order.read()['workflow']['actions'] if action.get('returnId')]
    assert [action['returnId'] for action in received] == [second['id']], received
    back(order, second)
    assert parcels(order) == ['delivered', 'withdrawn'] and stock(goods) == on_hand + 1
    order.move('order', 'in_progress')
    assert order.move('order', 'completed', expected=409)['errors'][0]['detail'] == names(['return_2_refund'])
    refund(order, piece - 100, 'partially_refunded')
    assert shown(order) == [] and order.balances() == {'cash': total - 2 * piece, 'refunds': 2 * piece, 'revenue': -total}
    order.move('order', 'completed')
    order.balanced()
    passed('a withdrawal of single pieces keeps or takes back only those, and each refund pays the oldest one that waits')

    # What was not paid yet is not owed any more; the buyer pays the rest.
    invoice = place([three], MANUAL)
    total = invoice.read()['money']['minor']
    entry = withdraw(invoice, positions=[{'id': goods, 'quantity': 2}])
    assert (entry['creditMinor'], entry['refundMinor']) == (2 * piece, 0) and returned(invoice) == {}, entry
    assert invoice.balances() == {'receivable': total - 2 * piece, 'revenue': 2 * piece - total}
    invoice.balanced()
    invoice.move('payment', 'paid')
    assert invoice.balances() == {'cash': total - 2 * piece, 'revenue': 2 * piece - total}
    invoice.move('delivery', 'shipped', deliveryIndex=0)
    invoice.move('delivery', 'delivered', deliveryIndex=0)
    invoice.move('order', 'in_progress')
    invoice.move('order', 'completed')
    # The money the shop took itself goes back by its word, also after the order is over, and never more than was paid.
    last = withdraw(invoice)
    assert last['whole'] and last['refundMinor'] == total - 2 * piece and owed(invoice) == {'return_1_refund': total - 2 * piece}, last
    back(invoice, last)
    offered = next(action for action in invoice.read()['workflow']['actions'] if action['id'] == 'record_refund')
    assert offered['amountMinor'] == total - 2 * piece
    invoice.move('payment', 'refunded', expected=409, amountMinor=total)
    invoice.move('payment', 'refunded', expected=400)
    invoice.move('payment', 'refunded', amountMinor=50)
    assert invoice.read()['payment']['state'] == 'partially_refunded' and owed(invoice) == {'return_1_refund': total - 2 * piece - 50}
    invoice.move('payment', 'refunded', amountMinor=total - 2 * piece - 50)
    assert invoice.read()['payment']['state'] == 'refunded' and shown(invoice) == [] and invoice.posted('refund') == 2
    assert invoice.read()['state'] == 'completed' and parcels(invoice) == ['returned', 'withdrawn']
    invoice.balanced()

    # Withdrawing the last piece ends the contract like a withdrawal of everything.
    piecewise = place([three], MANUAL)
    for left in (2, 1, 0):
        entry = withdraw(piecewise, positions=[{'id': goods, 'quantity': 1}])
        assert entry['whole'] is (left == 0)
    assert piecewise.read()['state'] == 'cancelled' and piecewise.balances() == {} and set(parcels(piecewise)) == {'withdrawn'}
    piecewise.balanced()
    passed('unpaid pieces are waived, money without a provider goes back by the word of the shop, and the last piece ends the order')


def offered(order, id):
    """A step the order offers, by its id."""
    return next((action for action in order.read()['workflow']['actions'] if action['id'] == id), None)


def brought(order, *pieces, expected=200, **more):
    """The merchant records goods that are back and that nobody withdrew."""
    return order.move('return', 'received', expected=expected, positions=[{'id': id, 'quantity': quantity} for id, quantity in pieces], **more)


def goods_back(provider, goods):
    """The merchant records at the order which goods came back, which of them the stock gets again and what becomes of their price."""
    three, family = {'referencedId': goods, 'quantity': 3}, product('Brought back family', 9)
    own = product('Brought back alone', 5, parent=family)
    order = paid(provider, [three, own])
    assert offered(order, 'goods_back') is None, 'nothing left the shop yet'
    order.move('delivery', 'shipped')
    order.move('delivery', 'delivered')
    order.move('order', 'in_progress')
    order.move('order', 'completed')
    total = order.read()['money']['minor']
    piece = round(next(line for line in order.read()['lineItems'] if line['referencedId'] == goods)['price']['totalPrice'] * 100) // 3
    offer = offered(order, 'goods_back')
    assert sorted((p['id'], p['quantity'], p['restock']) for p in offer['positions']) == sorted([(goods, 3, 3), (own, 1, 1)]), offer
    assert offer['refunds'] == ['owed'], offer

    # Never more pieces than the buyer has, each article once, and only what is back goes into the stock. The provider pays its money back itself.
    before, on_hand = order.everything(), (stock(goods), stock(own))
    one = [{'id': goods, 'quantity': 1}]
    for body, status in (({'positions': [{'id': goods, 'quantity': 4}]}, 409), ({'positions': [{'id': goods, 'quantity': 0}]}, 400), ({'positions': []}, 400),
                         ({'positions': [*one, *one]}, 400), ({'positions': [{'id': 'unknown', 'quantity': 1}]}, 409), ({'positions': 'all'}, 400),
                         ({'positions': one, 'restock': [{'id': goods, 'quantity': 2}]}, 409), ({'positions': one, 'restock': [{'id': own, 'quantity': 1}]}, 409),
                         ({'positions': one, 'refund': 'some'}, 400), ({'positions': one, 'refund': 'paid'}, 409), ({'positions': one, 'returnId': 'w'}, 400), ({}, 400)):
        order.move('return', 'received', expected=status, **body)
        assert (order.everything(), stock(goods), stock(own)) == (before, *on_hand), body
    # A preview says what the refund comes to and changes nothing.
    would = order.move('return', 'received', positions=[{'id': goods, 'quantity': 2}], restock=one, refund='owed', preview=True, requestKey=key())
    assert (would['returns'][-1]['refundMinor'], order.everything(), stock(goods)) == (2 * piece, before, on_hand[0]), would['returns']

    # Two pieces come back, one of them damaged: the stock gets one, the buyer the price of both, and the finished order stays finished.
    brought(order, (goods, 2), restock=one, refund='owed')
    entry = order.read()['returns'][-1]
    assert (entry['state'], entry['refundMinor'], entry['restocked'], entry['whole']) == ('received', 2 * piece, one, False), entry
    assert (stock(goods), stock(own)) == (on_hand[0] + 1, on_hand[1]) and order.read()['state'] == 'completed'
    assert returned(order) == {'return_1_receive': 'satisfied', 'return_1_refund': 'ready'} and owed(order) == {'return_1_refund': 2 * piece}
    heard = [event for event in order.read()['activity'] if event['kind'] == 'return'][0]
    assert heard['actorName'] == 'Owner' and heard['data']['restocked'] == one and heard['data']['coming'][0]['quantity'] == 2, heard
    refund(order, 2 * piece, 'partially_refunded')
    assert owed(order) == {} and order.balances() == {'cash': total - 2 * piece, 'refunds': 2 * piece, 'revenue': -total}
    order.balanced()

    # The last piece comes back once, however often and however close together somebody records it.
    seen, body = order.read()['revision'], {'positions': one, 'restock': one, 'refund': 'none'}
    def again(_):
        try:
            order.move('return', 'received', revision=seen, **body)
            return True
        except AssertionError:
            return False
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        assert sorted(pool.map(again, range(6))) == [False] * 5 + [True]
    assert stock(goods) == on_hand[0] + 2 and offered(order, 'goods_back')['positions'] == [{'id': own, 'quantity': 1, 'restock': 1}]
    brought(order, (goods, 1), expected=409, restock=one)
    repeated = {'positions': [{'id': own, 'quantity': 1}], 'revision': order.read()['revision'], 'requestKey': key()}
    answers = [order.move('return', 'received', **repeated) for _ in range(2)]
    assert answers[0] == answers[1] and len(order.read()['returns']) == 3 and offered(order, 'goods_back') is None
    # Nobody said what the stock gets of that piece: the order asks, and takes one answer.
    entry = order.read()['returns'][-1]
    assert entry['undecided'] and stock(own) == on_hand[1]
    ask = offered(order, f"return_{entry['id']}_restocked")
    assert ask['positions'] == [{'id': own, 'quantity': 1, 'restock': 1}], ask
    order.move('return', 'restocked', expected=400, returnId=entry['id'])
    order.move('return', 'restocked', expected=409, returnId=entry['id'], restock=[{'id': own, 'quantity': 2}])
    order.move('return', 'restocked', returnId=entry['id'], restock=[{'id': own, 'quantity': 1}])
    order.move('return', 'restocked', expected=409, returnId=entry['id'], restock=[{'id': own, 'quantity': 1}])
    # The stock of the variant that was sold, not of its main product.
    assert (stock(own), stock(family)) == (on_hand[1] + 1, 9) and offered(order, ask['id']) is None and len(order.facts('return.restocked')) == 1
    # Those two were not refunded. The buyer can still withdraw from what is back: nothing has to travel, and the money goes back.
    assert parcels(order) == ['returned'] and order.balances()['refunds'] == 2 * piece
    late = withdraw(order, positions=[{'id': own, 'quantity': 1}])
    assert (late['state'], late['coming'], late['refundMinor']) == ('received', [], total - 3 * piece - order.read()['cart']['shippingCosts']['totalPrice'] * 100), late
    assert stock(own) == on_hand[1] + 1
    refund(order, late['refundMinor'], 'partially_refunded')
    order.balanced()
    passed('goods that are back are recorded at their order: the stock gets each sellable piece once, the buyer its price, and the finished order stays finished')

    # A parcel that never reached the buyer comes back with its price; the rest of the order still leaves.
    returned_to_sender = paid(provider, [three])
    returned_to_sender.move('delivery', 'shipped')
    on_hand = stock(goods)
    said = brought(returned_to_sender, (goods, 3), expected=409, restock=one)['errors'][0]['detail']
    assert said == 'Goods that are still on their way to the buyer come back together with their price', said
    accepted = tool('merchant.order.transition', {'id': returned_to_sender.id, 'revision': returned_to_sender.read()['revision'], 'kind': 'return', 'state': 'received',
                                                  'positions': [{'id': goods, 'quantity': 3}], 'restock': [{'id': goods, 'quantity': 3}], 'refund': 'owed'})
    assert not accepted.get('isError'), accepted
    total = returned_to_sender.read()['money']['minor']
    assert returned_to_sender.read()['returns'][-1]['refundMinor'] == total and stock(goods) == on_hand + 3
    refund(returned_to_sender, total, 'refunded')
    assert returned_to_sender.read()['state'] == 'cancelled' and stock(goods) == on_hand + 3
    returned_to_sender.balanced()

    # Goods the shop still has are not among those that are back, and an order that is cancelled later frees each piece once.
    partly = place([three], MANUAL)
    on_hand = stock(goods)
    call(f'/api/merchant/orders/{partly.id}/deliveries/split', {'revision': partly.read()['revision'], 'deliveryIndex': 0, 'positions': one, 'requestKey': key()}, AH)
    partly.move('payment', 'paid')
    partly.move('delivery', 'shipped', deliveryIndex=1)
    partly.move('delivery', 'delivered', deliveryIndex=1)
    assert offered(partly, 'goods_back')['positions'] == [{'id': goods, 'quantity': 1, 'restock': 1}]
    brought(partly, (goods, 2), expected=409)
    # The shop took this money itself and says that it has just paid it back.
    assert offered(partly, 'goods_back')['refunds'] == ['paid', 'owed']
    brought(partly, (goods, 1), restock=one, refund='paid')
    read = partly.read()
    assert (read['payment']['state'], read['payment']['refundedMinor'], read['returns'][-1]['refundMinor']) == ('partially_refunded', piece, piece), read['payment']
    assert parcels(partly) == ['open', 'returned'] and stock(goods) == on_hand + 1 and owed(partly) == {}
    partly.move('payment', 'refunded', amountMinor=read['money']['minor'] - piece)
    partly.move('order', 'cancelled')
    assert stock(goods) == on_hand + 3
    partly.balanced()

    # Goods of an accepted withdrawal go into the stock when they arrive. One recorded without a word about the stock is asked for later.
    for says in (True, False):
        waits = paid(provider, [three])
        waits.move('delivery', 'shipped')
        on_hand, entry = stock(goods), withdraw(waits, positions=[{'id': goods, 'quantity': 2}])
        assert offered(waits, f"return_{entry['id']}_received")['positions'] == [{'id': goods, 'quantity': 2, 'restock': 2}]
        waits.move('return', 'received', expected=409, returnId=entry['id'], restock=[{'id': goods, 'quantity': 3}])
        waits.move('return', 'restocked', expected=409, returnId=entry['id'], restock=one)
        back(waits, entry, **({'restock': one} if says else {}))
        assert stock(goods) == on_hand + says and (offered(waits, f"return_{entry['id']}_restocked") is None) is says
        waits.balanced()

    # What is lent has its own way back and is not among the goods, and an order without goods of the stock offers no such step.
    for items, pieces in (([bought(LOAN, 40000, 41000), goods], [{'id': goods, 'quantity': 1, 'restock': 1}]), ([bought(LOAN, 42000, 43000)], None)):
        hired = place(items, MANUAL)
        for state in ('shipped', 'delivered') if pieces else ():
            hired.move('delivery', state)
        step = offered(hired, 'goods_back')
        assert (step and step['positions']) == pieces, hired.read()['workflow']
    passed('a parcel that never arrived comes back with its price, what the shop still has is no return, and a withdrawal fills the stock when its goods arrive')


def same_books(provider, goods):
    """However the money goes back to the buyer, the order and its books end the same way."""
    def dashboard(order, *amounts):
        """The merchant refunds at the provider itself; its next receipt lists the refunds."""
        provider.refunds[order.attempt()] = [{'id': f'DASH-{order.id}-{n}', 'amountMinor': amount, 'currency': 'EUR'} for n, amount in enumerate(amounts)]
        webhook(order)
        webhook(order)
        idle(order)

    def lost(order, amount):
        for state in (('needs_response',), ('lost', amount, 0)):
            provider.dispute(order.attempt(), amount, *state, id='dp-' + order.id)
            webhook(order, topic='dispute')
            idle(order)

    def by_shop(order, total):
        refund(order, 700, 'partially_refunded')
        refund(order, total - 700, 'refunded')

    def by_provider(order, total):
        dashboard(order, 700)
        assert owed(order) == {'return_1_refund': total - 700}
        dashboard(order, 700, total - 700)

    def mixed(order, total):
        refund(order, 700, 'partially_refunded')
        lost(order, total - 700)

    ends = {}
    for name, pay in (('shop', by_shop), ('provider', by_provider), ('dispute', lambda order, total: lost(order, total)), ('refund and dispute', mixed)):
        order = paid(provider, [goods])
        total = order.read()['money']['minor']
        entry = withdraw(order)
        assert entry['refundMinor'] == total and owed(order) == {'return_1_refund': total}
        pay(order, total)
        until(lambda: order.read()['state'] == 'cancelled', f'{name}: the withdrawn order is over')
        paid_back = max(fact['paidMinor'] for fact in order.facts('return.refunded'))
        ends[name] = (order.balances(), order.states(), paid_back, parcels(order))
        order.balanced()
    assert ends['shop'][0] == {'refunds': total, 'revenue': -total} and ends['shop'][2] == total, ends['shop']
    assert all(end == ends['shop'] for end in ends.values()), ends
    # Without a withdrawal nobody owed the money, so a lost dispute stays a loss.
    kept = paid(provider, [goods])
    lost(kept, total)
    assert kept.balances() == {'dispute_losses': total, 'revenue': -total} and kept.read()['state'] == 'placed'
    # A withdrawal after it owes only what the bank did not take already: nothing.
    withdraw(kept)
    until(lambda: kept.read()['state'] == 'cancelled', 'the bank paid the buyer already')
    assert kept.balances() == {'refunds': total, 'revenue': -total}
    kept.balanced()
    passed('several refunds, refunds at the provider and a lost dispute leave the same order and the same books')


def nothing_leaves(provider, gear):
    """Withdrawn goods that are not in a parcel stay as well: what is lent is not handed over, and access ends."""
    order = paid(provider, [bought(LOAN, 14000, 14500)])
    course = call(COMMERCE + '/entitlements', {'orderId': order.id, 'subjectId': 'course', 'holderId': 'student', 'paid': True}, AH)
    lent = json.loads(sql("SELECT jsonb_build_object('id',id,'revision',revision) FROM order_rentals WHERE tenant=:'shop' AND order_id=:'id';", id=order.id))
    request, loan = file(order), order.read()['lineItems'][0]['id']
    refused = review(request, 'completed', expected=409, orderReference=order.id, positions=[{'id': loan, 'quantity': 1}])
    assert refused['errors'][0]['detail'] == 'Access, bookings and loans are withdrawn with the whole order', refused
    review(request, 'completed', orderReference=order.id)
    [entry] = order.read()['returns']
    assert entry['whole'] and order.read()['state'] == 'placed' and owed(order) == {'return_1_refund': entry['refundMinor']}
    access = lambda: json.loads(sql("SELECT jsonb_build_object('state',state,'revision',revision) FROM order_entitlements WHERE tenant=:'shop' AND id=:'id';", id=course['id']))
    assert access() == {'state': 'revoked', 'revision': course['revision'] + 1} and len(order.facts('access.revoke')) == 1, access()
    before = order.everything()
    for path, body in (('/rentals/transition', {'id': lent['id'], 'action': 'handover', 'revision': lent['revision']}),
                       ('/rentals', {'id': 'late-' + key(), 'orderId': order.id, 'resourceKey': gear, 'depositMinor': 5000}),
                       ('/entitlements', {'orderId': order.id, 'subjectId': 'late', 'holderId': 'late', 'paid': True}),
                       ('/entitlements/transition', {'id': course['id'], 'action': 'redeem', 'revision': access()['revision']}),
                       ('/capacity/reserve', {'orderId': order.id, 'resourceKey': gear, 'startsAt': 14000, 'endsAt': 14500, 'quantity': 1})):
        assert call(COMMERCE + path, body, AH, expected=409)['errors'][0]['detail'] == 'terminalOrder', path
    assert order.everything() == before
    refund(order, entry['refundMinor'], 'refunded')
    assert order.read()['state'] == 'cancelled' and shown(order) == []
    order.balanced()
    passed('a withdrawn order hands over nothing, takes no new promise and ends the access it gave')


def due(subscription, h=None, period=2):
    """The period before this one is over: the order of this period."""
    sql("UPDATE payment_subscriptions SET current_period_start=now()-interval '2 seconds',current_period_end=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'id';", id=subscription)
    return Order(until(lambda: sql("""SELECT p.order_id FROM payment_subscription_cycles c JOIN payment_attempts p ON p.tenant=c.tenant AND p.id=c.attempt_id
        WHERE c.tenant=:'shop' AND c.subscription_id=:'id' AND c.sequence=:'period'::int AND c.status='paid';""", id=subscription, period=period), 'renewal paid'), h)


def renews(sku):
    call(f'/api/payments/subscription-plans/{sku}', {'revision': 0, 'plan': {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1]}}, AH, 'PUT')


def renewals(provider):
    """A subscription renewal is an order of its own with its own agreement."""
    renews('notebook')
    email = f'subscriber-{SUFFIX}@example.test'
    call('/store-api/account/register', {'name': 'Sub Scriber', 'firstName': 'Sub', 'lastName': 'Scriber', 'email': email, 'password': PASSWORD,
                                         'billingAddress': ADDRESS, 'shippingAddress': ADDRESS}, PUBLIC)
    first = paid(provider, ['notebook'], {'save': True, 'offSession': True}, email)
    subscription = until(lambda: sql("SELECT id FROM payment_subscriptions WHERE tenant=:'shop';"), 'subscription')
    renewal = due(subscription)
    total = first.read()['money']['minor']
    assert renewal.id != first.id and renewal.kernel()['agreement']['id'] != first.kernel()['agreement']['id']
    assert renewal.balances() == {'cash': total, 'revenue': -total} and shown(renewal) == ['ship_parcel', 'attest_delivery']
    first.balanced()
    renewal.balanced()
    passed('a renewal opens its own agreement with receivable, capture and its own delivery')

    # A withdrawal belongs to the order it was accepted for: the next period sends every piece again.
    first = paid(provider, [{'referencedId': 'notebook', 'quantity': 2}], {'save': True, 'offSession': True}, email)
    subscription = until(lambda: sql("SELECT id FROM payment_subscriptions WHERE tenant=:'shop' AND initial_order_id=:'order';", order=first.id), 'subscription')
    entry = withdraw(first, positions=[{'id': 'notebook', 'quantity': 1}])
    renewal = due(subscription, first.h)
    read = renewal.read()
    assert 'returns' not in read and [(p['state'], [(q['id'], q['quantity']) for q in p['positions']]) for p in read['deliveries']] == [('open', [('notebook', 2)])], read['deliveries']
    assert shown(renewal) == ['ship_parcel', 'attest_delivery'] and parcels(first) == ['open', 'withdrawn']
    renewal.balanced()
    # Withdrawing everything ends the subscription in the same step; no further period is charged.
    status = lambda: sql("SELECT status FROM payment_subscriptions WHERE tenant=:'shop' AND id=:'id';", id=subscription)
    assert status() == 'active' and entry['refundMinor'] > 0
    withdraw(renewal, positions=[{'id': 'notebook', 'quantity': 1}])
    assert status() == 'active'
    withdraw(first)
    assert status() == 'cancelled' and sql("SELECT count(*) FROM outbox WHERE tenant=:'shop' AND kind='subscription.cancelled' AND data->>'subscriptionId'=:'id';", id=subscription) == '1'
    first.balanced()
    renewal.balanced()
    passed('a renewal sends what was withdrawn from an earlier order again, and withdrawing the whole first order ends the subscription')
    renewed_offer(provider, email)
    renewed_in_turn(provider, email)


def parties(order):
    """What each party has of the money of an order, by the ledger."""
    return json.loads(sql("""SELECT coalesce(jsonb_object_agg(party, minor), '{}') FROM (
        SELECT split_part(e.account_id, ':', 3) AS party, sum(e.credit_minor-e.debit_minor) AS minor FROM kernel_ledger_entries e
        JOIN kernel_ledger_transactions t ON t.tenant=e.tenant AND t.id=e.transaction_id JOIN kernel_agreements a ON a.tenant=t.tenant AND a.id=t.agreement_id
        WHERE e.tenant=:'shop' AND a.idempotency_key='checkout:order:' || :'order' AND e.account_id LIKE 'acct:party:%' GROUP BY 1) shares;""", order=order.id))


def renewed_offer(provider, email):
    """An offer with a choice and a partner with a share renews: every period charges what the buyer chose once and divides its own money."""
    kit, lesson = 'monthly-kit', 'monthly-lesson'
    for name, profile in ((kit, GOODS), (lesson, SERVICE)):
        published_sale.one_line_model(call, AH, profile, name)
    priced = {name: product('Lifecycle monthly ' + name) for name in (GOODS, ACCESS, kit, lesson)}
    parts = [part(GOODS, priced[GOODS]), part(ACCESS, priced[ACCESS]), published_sale.named_part(kit, GOODS, priced[kit]), published_sale.named_part(lesson, SERVICE, priced[lesson])]
    together = lambda then, **more: {'kind': 'shared_settlement', 'from': GOODS, 'to': then, 'settlementGroup': 'month', **more}
    shared = lambda bps: [together(ACCESS, shares=[{'partyId': 'monthly-partner', 'role': 'service', 'shareBps': bps}]), together(kit), together(lesson)]
    chosen = {'kind': 'alternative', 'from': kit, 'to': lesson}
    says = [chosen, after(GOODS, ACCESS)]
    offered = lambda relations, expected=400: call(COMMERCE + '/models/compile', {
        'rootId': 'monthly-box', 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': relations, 'previewOnly': True}, AH, expected=expected)
    codes = lambda relations: {reason['code'] for reason in offered(relations)['errors'][0]['reasons']}

    offered([*says, {'kind': 'compensates_with', 'from': GOODS, 'to': ACCESS, 'compensationPolicy': 'cascade'}], 200)
    renews(priced[GOODS])
    assert codes(says) == {'renews_alone'}, 'an order renews as a whole'
    for sku in (priced[ACCESS], priced[kit], priced[lesson]):
        renews(sku)
    refused = offered([*says, {'kind': 'compensates_with', 'from': GOODS, 'to': ACCESS, 'compensationPolicy': 'cascade'}])['errors'][0]['reasons']
    assert [(one['code'], one['index']) for one in refused] == [('renews', 2)] and "'digital-access' cannot end with 'physical-goods' for good" in refused[0]['reason'], refused
    offer = published_sale.publish(call, AH, 'monthly-box', parts, relations=[*says, *shared(2000)])
    passed('an offer whose parts all renew is published with a choice, shares and the order of its parts, and refused with an end that a period could not keep')

    lines = published_sale.cart_lines(call, PUBLIC, SHOP, offer, taken=(lesson,))
    first = paid(provider, lines, {'save': True, 'offSession': True}, email)
    subscription = until(lambda: sql("SELECT id FROM payment_subscriptions WHERE tenant=:'shop' AND initial_order_id=:'order';", order=first.id), 'subscription')
    box, course, talk = f'{GOODS}:goods-delivery', f'{ACCESS}:digital-unlock', f'{lesson}:service-milestone'
    total = first.read()['money']['minor']
    divided = {'monthly-partner': total // 5, 'merchant': total - total // 5}
    named = {node['lineId'] for node in first.read()['obligations']}
    assert named == {box, course, talk} and total % 5 == 0 and parties(first) == divided, (named, total, parties(first))

    # The offer that is on sale tomorrow is not the one this buyer agreed on.
    published_sale.publish(call, AH, 'monthly-box', parts, version='1.1.0', relations=[*says, *shared(5000)])
    second = due(subscription, first.h)
    read = second.read()
    assert read['money']['minor'] == total and {node['lineId'] for node in read['obligations']} == named, read['obligations']
    assert parties(second) == divided and parties(first) == divided, parties(second)
    promised = lambda order: {name: order.states()[name] for name in (box, course, talk)}
    assert promised(second) == {box: 'ready', course: 'pending', talk: 'ready'} == promised(first), second.states()
    [(state, *_)] = [access(second)]
    assert state == 'pending', state
    second.move('delivery', 'shipped')
    second.move('delivery', 'delivered')
    assert access(second)[0] == 'active' and access(first)[0] == 'pending', access(second)
    passed('the next period charges the part that was chosen at the purchase, in the order of the parts and with the share of the version that was sold')

    ending = lambda order, name, **more: call(COMMERCE + '/agreements/end-part', {'orderId': order.id, 'part': name, 'revision': order.read()['revision'], **more}, AH)
    asked = ending(second, lesson, preview=True)
    assert asked['renews'] is True and asked['stays'] == [ACCESS, GOODS], asked
    ended = ending(second, lesson)
    refund(second, ended['refundMinor'], 'partially_refunded')
    left = total - ended['refundMinor']
    assert ended['refundMinor'] == 2500 and parties(second) == {'monthly-partner': left // 5, 'merchant': left - left // 5}, (ended, parties(second))
    third = due(subscription, first.h, 3)
    assert third.read()['money']['minor'] == total and parties(third) == divided and promised(third)[talk] == 'ready', third.states()
    call(f'/api/payments/subscriptions/{subscription}/cancel', {'approve': True, 'atPeriodEnd': True}, AH)
    assert ending(third, lesson, preview=True)['renews'] is False
    for order in (first, second, third):
        order.balanced()
    passed('a part that ends in one period takes its money and its share along there, the preview says that the next period charges it again, and the next period does')


def renewed_in_turn(provider, email):
    """An offer that states nothing but the order of its parts keeps it in every period, also after a part of the first order ended."""
    sku = {name: product('Lifecycle in turn ' + name) for name in (GOODS, ACCESS, SERVICE, 'usage-billing')}
    for one in sku.values():
        renews(one)

    def begun(model, *parts):
        offer = published_sale.publish(call, AH, model, parts, relations=[after(GOODS, parts[1]['id'])])
        first = paid(provider, published_sale.cart_lines(call, PUBLIC, SHOP, offer), {'save': True, 'offSession': True}, email)
        return first, until(lambda: sql("SELECT id FROM payment_subscriptions WHERE tenant=:'shop' AND initial_order_id=:'order';", order=first.id), 'subscription')

    ending = lambda order, name, expected=200, **more: call(COMMERCE + '/agreements/end-part', {'orderId': order.id, 'part': name, 'revision': order.read()['revision'], **more}, AH, expected=expected)
    first, subscription = begun('monthly-turn', part(GOODS, sku[GOODS]), part(ACCESS, sku[ACCESS]), part(SERVICE, sku[SERVICE]))
    promised = {f'{GOODS}:goods-delivery': 'ready', f'{ACCESS}:digital-unlock': 'pending', f'{SERVICE}:service-milestone': 'ready'}
    assert first.states() == promised and access(first) == WAITS, first.states()
    ended = ending(first, GOODS)
    assert ended['renews'] and ended['stays'] == [ACCESS, SERVICE] and access(first)[0] == 'active', (ended, access(first))
    refund(first, ended['refundMinor'], 'partially_refunded')
    second = due(subscription, first.h)
    assert second.states() == promised and access(second) == WAITS and second.read()['money'] == first.read()['money'], (second.states(), access(second))
    second.move('delivery', 'shipped')
    second.move('delivery', 'delivered')
    assert access(second) == STARTED and ending(second, SERVICE, preview=True)['stays'] == [ACCESS, GOODS], access(second)
    # Nothing is charged after the last part of the first order ended, so nothing is announced either.
    for name in (ACCESS, SERVICE):
        ended = ending(first, name)
        assert (ended['whole'], ended['renews']) == (name == SERVICE, name != SERVICE), ended
        refund(first, ended['refundMinor'], 'partially_refunded' if name == ACCESS else 'refunded')
    assert sql("SELECT status FROM payment_subscriptions WHERE tenant=:'shop' AND id=:'id';", id=subscription) == 'cancelled'

    # A period can neither hand something over nor bill use, so it knows such an offer by its lines alone.
    metered, subscription = begun('monthly-meter', part(GOODS, sku[GOODS]), part('usage-billing', sku['usage-billing'], tariff={'unit': 'kwh', 'baseMinor': 0, 'includedUnits': 0, 'minorPerUnit': 10}))
    third = due(subscription, metered.h)
    assert set(shown(third)) == {'ship_parcel', 'attest_delivery', 'usage_1_meter', 'usage_1_bill'}, third.states()
    refused = ending(third, GOODS, 409, preview=True)
    assert refused['errors'][0]['detail'] == 'The order was not sold as an offer with parts', refused
    for order in (first, second, metered, third):
        order.balanced()
    passed('the order of the parts holds in every period, a part that ended in the first order is promised and charged again, and the subscription ends with the last part')


def other_sources():
    """A POS sale, an external order and a historical import have an agreement from their first moment."""
    locales = ['en-GB', 'de-DE', 'fr-FR', 'es-ES']
    call('/api/automation/channels/register', {'revision': 0, 'data': {
        'name': {'en-GB': 'Register'}, 'kind': 'pos', 'active': True, 'locales': locales, 'productIds': [],
        'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {}}}}, AH, 'PUT')
    pos = lambda operation, body=None: call('/api/pos/register/' + operation, body or {}, AH)
    cart = pos('create')['cart']
    cart = pos('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': [{'id': 'mug', 'quantity': 1}]})
    total = cart['price']['totalMinor']
    sold = {'cartToken': cart['token'], 'revision': cart['revision'], 'requestKey': key(), 'totalMinor': total, 'tenderMinor': str(int(total) + 500)}
    sale = Order(pos('complete', sold)['id'])
    assert pos('complete', sold)['id'] == sale.id
    assert sale.balances() == {'cash': int(total), 'revenue': -int(total)} and sale.posted('capture') == 1, sale.balances()
    sale.balanced()

    call('/api/automation/channels/market', {'revision': 0, 'data': {
        'name': {'en-GB': 'Market'}, 'kind': 'marketplace', 'active': True, 'visibility': 'public', 'locales': ['en-GB'], 'productIds': []}}, AH, 'PUT')
    partner = call('/api/onx/partners', {'name': 'Synthetic market', 'capabilities': ['read', 'fulfill', 'capture'], 'events': [],
                                         'salesChannelId': 'market', 'locale': 'en-GB', 'expiresInDays': 1}, AH)
    onx_call = lambda name, arguments: tool(name, arguments, '/onx/mcp', {'Authorization': 'Bearer ' + partner['key'], **PUBLIC})
    onx = lambda name, arguments: onx_call(name, arguments)['structuredContent']
    tax = lambda rate, amount: [{'name': 'veyndo:taxRate', 'value': rate}, {'name': 'veyndo:taxAmount', 'value': amount}]
    external = lambda name, pieces: {'externalId': f'{name}-{SUFFIX}', 'name': name, 'currency': 'EUR', 'paymentStatus': 'paid', 'orderSource': 'synthetic-channel',
                'customer': {'id': 'c1', 'email': 'buyer@example.test', 'tenantId': 'x', 'createdAt': '2026-12-01T10:00:00Z', 'updatedAt': '2026-12-01T10:00:00Z'},
                'shippingAddress': {'firstName': 'Max', 'lastName': 'Muster', 'address1': 'Weg 1', 'city': 'Berlin', 'zipCodeOrPostalCode': '10115', 'country': 'DE'},
                'lineItems': [{'sku': 'mug', 'quantity': pieces, 'totalPrice': 1070 * pieces / 100, 'customFields': tax('7', f'{70 * pieces / 100:.2f}')}],
                'subTotalPrice': 1070 * pieces / 100, 'shippingPrice': 0, 'orderTax': 70 * pieces / 100, 'totalPrice': 1070 * pieces / 100}
    created = onx('create-sales-order', {'order': external('SO1', 1)})
    assert created['success'], created
    market = Order(created['order']['id'])
    assert onx('create-sales-order', {'order': external('SO1', 1)})['order']['id'] == market.id
    assert market.states()['capture_payment'] == 'satisfied' and market.balances() == {'cash': 1070, 'revenue': -1070}, market.balances()
    assert shown(market) == ['ship_parcel', 'attest_delivery']
    shipped = {'orderId': market.id, 'lineItems': [{'sku': 'mug', 'quantity': 1}], 'trackingNumbers': ['MARKET'], 'shippingCarrier': 'Synthetic'}
    assert onx('fulfill-order', shipped)['success'] and onx('fulfill-order', shipped)['success']
    assert market.states()['ship_parcel'] == 'satisfied' and len(market.facts('parcel.shipped')) == 1
    market.balanced()
    # Its parcel lists no goods, and the channel holds the money: single pieces and the whole order are withdrawn like any other.
    session = {**PUBLIC, 'sw-context-token': call('/store-api/checkout/cart', {'session': key()}, PUBLIC)['token']}
    market = Order(onx('create-sales-order', {'order': external('SO2', 3)})['order']['id'], session)
    on_hand = stock('mug')
    withdraw(market, positions=[{'id': 'mug', 'quantity': 1}])
    assert parcels(market) == ['open', 'withdrawn'] and owed(market) == {'return_1_refund': 1070} and stock('mug') == on_hand + 1
    market.move('payment', 'refunded', amountMinor=1070)
    assert owed(market) == {} and market.balances() == {'cash': 2140, 'refunds': 1070, 'revenue': -3210}, market.balances()
    market.balanced()
    withdraw(market)
    assert parcels(market) == ['withdrawn', 'withdrawn'] and stock('mug') == on_hand + 3
    refused = onx_call('fulfill-order', {**shipped, 'orderId': market.id, 'lineItems': [{'sku': 'mug', 'quantity': 2}]})
    assert not (refused.get('structuredContent') or {}).get('success') and set(parcels(market)) == {'withdrawn'}, refused
    market.move('delivery', 'shipped', expected=409)
    market.move('payment', 'refunded', amountMinor=2140)
    assert market.read()['state'] == 'cancelled' and shown(market) == [] and market.balances() == {'refunds': 3210, 'revenue': -3210}
    market.balanced()

    row = {'version': 1, 'source': 'shopify', 'sourceShop': 'original-shop', 'kind': 'orders', 'sourceId': 'old-1', 'warnings': [], 'data': {
        'number': 'OLD-1', 'total': {'currency': 'EUR', 'scale': 2, 'minor': 12990}, 'sourcePaymentStatus': 'paid', 'sourceOrderStatus': 'fulfilled',
        'createdAt': '2021-01-02T10:00:00Z', 'historical': True,
        'lines': [{'sourceId': 'l1', 'label': 'Old product', 'quantity': 1, 'unitPrice': {'currency': 'EUR', 'scale': 2, 'minor': 12990}}]}}
    body = {'approve': True, 'record': row, 'options': {'channelId': 'default'}}
    imported = Order(call('/api/merchant/imports', body, AH)['id'])
    assert call('/api/merchant/imports', body, AH)['id'] == imported.id
    assert set(imported.states().values()) == {'satisfied'} and shown(imported) == []
    assert imported.balances() == {'opening': 12990, 'revenue': -12990}, imported.balances()
    imported.balanced()
    passed('a POS sale, an external order and a historical import carry an agreement that shows what already happened')


def attached(sku, text):
    """Publishes a file that comes with a digital article."""
    boundary, title = 'lifecycle-' + key(), json.dumps(dict.fromkeys(('en', 'de', 'fr', 'es'), 'Guide'))
    field = lambda name, value, more='': f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"{more}\r\n\r\n{value}\r\n'
    body = field('title', title) + field('kind', 'download') + field('file', text, '; filename="guide.txt"\r\nContent-Type: text/plain') + f'--{boundary}--\r\n'
    asset = call(f'/api/merchant/products/{sku}/assets', raw=body.encode(), h={**AH, 'Content-Type': 'multipart/form-data; boundary=' + boundary})
    call('/api/merchant/assets/' + asset['id'], {'public': True, 'digest': asset['digest']}, AH, 'PUT')
    return asset['id']


def digital(provider):
    """A digital article is in no parcel: its download ends with the contract."""
    sku = product('Lifecycle guide')
    article = call('/api/merchant/products/' + sku, h=AH)
    article['extra'] = {'seo': {}, 'specifications': {}, 'crossSelling': [], 'shippingFree': False, **article['extra'], 'digital': True}
    call('/api/merchant/products/' + sku, article, AH, 'PUT')
    guide = attached(sku, json.dumps('guide'))
    order = paid(provider, [sku])
    download = lambda expected=200: call(f'/store-api/orders/{order.id}/downloads/{guide}', h=order.h, expected=expected)
    assert download() == 'guide'
    entry = withdraw(order)
    assert entry['whole'] and order.read()['state'] == 'placed' and owed(order) == {'return_1_refund': entry['refundMinor']}
    download(403)
    refund(order, entry['refundMinor'], 'refunded')
    assert order.read()['state'] == 'cancelled'
    download(403)
    order.balanced()

    # Beside goods it is withdrawn alone, and the goods still leave.
    goods = product('Lifecycle beside guide')
    order = paid(provider, [sku, goods])
    entry = withdraw(order, positions=[{'id': sku, 'quantity': 1}])
    assert not entry['whole'] and entry['state'] == 'received' and parcels(order) == ['open'], entry
    download(403)
    refund(order, entry['refundMinor'], 'partially_refunded')
    download(403)
    assert set(shown(order)) == {'ship_parcel', 'attest_delivery'}, shown(order)
    order.balanced()
    order = paid(provider, [sku, goods])
    assert not withdraw(order, positions=[{'id': goods, 'quantity': 1}])['whole'] and download() == 'guide'
    assert withdraw(order, positions=[{'id': sku, 'quantity': 1}])['whole']
    download(403)
    refund(order, order.read()['totalMinor'], 'refunded')
    assert order.read()['state'] == 'cancelled' and shown(order) == []
    order.balanced()
    passed('the download of a withdrawn article is locked as soon as the withdrawal is accepted')

    # A part of the price that arrived before a refund is not the payment.
    order = place([sku], SPLIT)
    until(lambda: order.payment() == 'ready', 'payment ready')
    approve(provider, order)
    until(lambda: order.payment() == 'authorized', 'payment authorized')
    total = order.read()['money']['minor']
    collect(order, total // 2)
    refund(order, 100, 'partially_refunded')
    download(403)
    collect(order, total - total // 2, final=True)
    until(lambda: order.balances().get('cash') == total - 100, 'rest captured')
    assert download() == 'guide' and 'receivable' not in order.balances(), order.balances()
    order.balanced()

    # The shop collects the price of the file alone. The rest is waived with the goods.
    order = place([sku, goods], SPLIT)
    until(lambda: order.payment() == 'ready', 'payment ready')
    approve(provider, order)
    until(lambda: order.payment() == 'authorized', 'payment authorized')
    line = next(line for line in order.read()['lineItems'] if line['referencedId'] == goods)
    owes = round(line['price']['totalPrice'] * 100)
    collect(order, order.read()['money']['minor'] - owes, final=True)
    download(403)
    assert withdraw(order, positions=[{'id': goods, 'quantity': 1}])['creditMinor'] == owes and 'receivable' not in order.balances(), order.balances()
    assert download() == 'guide'
    order.balanced()
    passed('a download waits until the whole price arrived or was waived, also after a part of it went back')


def nothing_left_to_pay(provider, goods):
    """Access that waits for the payment starts when the buyer owes nothing any more, and never for an order that is over."""
    right = lambda order: sql("SELECT state FROM order_entitlements WHERE tenant=:'shop' AND order_id=:'id';", id=order.id)
    # The shop collects the price of the access. What is still open of the goods is waived with them.
    order = place([goods, bought(ACCESS)], SPLIT)
    until(lambda: order.payment() == 'ready', 'payment ready')
    approve(provider, order)
    until(lambda: order.payment() == 'authorized', 'payment authorized')
    line = next(line for line in order.read()['lineItems'] if line['referencedId'] == goods)
    owes = round(line['price']['totalPrice'] * 100)
    collect(order, order.read()['money']['minor'] - owes, final=True)
    assert right(order) == 'pending' and order.balances()['receivable'] == owes, order.balances()
    entry = withdraw(order, positions=[{'id': goods, 'quantity': 1}])
    assert entry['creditMinor'] == owes and right(order) == 'active' and shown(order) == [], (entry, right(order), shown(order))
    order.balanced()

    # Money that arrives after the end goes back; it buys nothing.
    order = place([bought(ACCESS)], CARD)
    until(lambda: order.payment() == 'ready', 'payment ready')
    call(f'/store-api/payments/{order.attempt()}/cancel', {}, {**order.h, 'Idempotency-Key': key()})
    until(lambda: order.payment() == 'cancelled', 'payment cancelled')
    assert order.read()['state'] == 'cancelled' and right(order) == 'revoked'
    provider.reference[order.attempt()] = 'approved'
    provider.captured.add(order.attempt())
    webhook(order)
    until(lambda: order.payment() == 'captured_late', 'late capture booked')
    total = order.read()['money']['minor']
    assert order.read()['state'] == 'payment_review' and right(order) == 'revoked' and order.balances() == {'cash': total, 'receivable': -total}
    order.balanced()
    passed('access starts when a withdrawal leaves nothing to pay, and a payment after the end of the order starts none')


def rights(order):
    """The access rights of an order as the shop keeps them."""
    return json.loads(sql("""SELECT COALESCE(jsonb_agg(jsonb_build_object('id',id,'subject',subject_id,'state',state,'revision',revision,'from',valid_from,'until',valid_until) ORDER BY id), '[]')
        FROM order_entitlements WHERE tenant=:'shop' AND order_id=:'order';""", order=order.id))


def heard(order):
    """What the subscribers of the shop hear about the access rights of an order."""
    return json.loads(sql("""SELECT COALESCE(jsonb_agg(data->>'change' || ' ' || (data->>'state') ORDER BY (data->>'revision')::int), '[]')
        FROM outbox WHERE tenant=:'shop' AND kind='entitlement.changed' AND data->>'orderId'=:'order';""", order=order.id))


def access(order):
    """The state of the one right of an order, what was told about it and how often its step was fulfilled."""
    [right] = rights(order)
    return right['state'], heard(order), len(order.facts('access.granted'))


WAITS = ('pending', ['grant pending'], 0)
STARTED = ('active', ['grant pending', 'activate active'], 1)
NEVER = ('revoked', ['grant pending', 'revoke revoked'], 0)
ENDED = ('revoked', [*STARTED[1], 'revoke revoked'], 1)


def at_once(*calls):
    """Run the calls at the same moment; a refusal of one is raised here."""
    gate, failed = threading.Barrier(len(calls)), []

    def one(work):
        gate.wait()
        try:
            work()
        except AssertionError as error:
            failed.append(error)

    threads = [threading.Thread(target=one, args=(work,)) for work in calls]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert not failed, failed


def retried(order, kind, state):
    """A change that reads the order again when another one was faster."""
    for _ in range(20):
        try:
            return order.move(kind, state)
        except AssertionError as error:
            if 'Order revision changed' not in str(error):
                raise
    raise AssertionError((kind, state, 'never took place'))


def waiting_access(provider):
    """Access that waits starts once, with the payment or with the part before it, and never for an order that is over."""
    kit, course = product('Lifecycle kit'), product('Lifecycle course')
    parts = [part(GOODS, kit), part(ACCESS, course)]
    in_turn = published_sale.publish(call, AH, 'kit-then-course', parts, relations=[after(GOODS, ACCESS)])
    beside = published_sale.publish(call, AH, 'kit-and-course', parts)
    lines = lambda sold: published_sale.cart_lines(call, PUBLIC, SHOP, sold)
    room = {'rights': access, 'lines': lines, 'in_turn': in_turn, 'beside': beside, 'kit': kit}
    starts_once(provider, room)
    starts_without_the_rest(provider, room)
    never_starts(provider, room)
    left_out(room)
    paid_back(room)
    starts_late(room)
    waits_in_line(kit)


def starts_once(provider, room):
    """Payment and delivery in either order and at the same moment."""
    order = paid(provider, room['lines'](room['in_turn']))
    assert access(order) == WAITS and order.states()['digital-access:digital-unlock'] == 'pending'
    order.move('delivery', 'shipped')
    assert access(order) == WAITS
    order.move('delivery', 'delivered')
    webhook(order)
    idle(order)
    assert access(order) == STARTED and set(order.states().values()) == {'satisfied'}, (access(order), order.states())
    order.balanced()
    for _ in range(4):
        order = place(room['lines'](room['in_turn']), CARD)
        until(lambda: order.payment() == 'ready', 'payment ready')
        order.move('delivery', 'shipped')
        provider.reference[order.attempt()] = 'approved'
        at_once(lambda: webhook(order), lambda: webhook(order), lambda: retried(order, 'delivery', 'delivered'))
        until(lambda: order.payment() == 'captured', 'payment captured')
        idle(order)
        assert access(order) == STARTED, access(order)
        order.balanced()
    passed('access starts once and is told once, also when the payment and the delivery before it arrive at the same moment')


def starts_without_the_rest(provider, room):
    """Goods that were withdrawn neither have to arrive nor to be paid."""
    kit = [{'id': room['kit'], 'quantity': 1}]
    order = paid(provider, room['lines'](room['in_turn']))
    entry = withdraw(order, positions=kit)
    assert not entry['whole'] and access(order) == STARTED, (entry, access(order), order.states())
    refund(order, entry['refundMinor'], 'partially_refunded')
    assert shown(order) == [] and access(order) == STARTED
    order.move('order', 'in_progress')
    assert order.move('order', 'completed')['state'] == 'completed'
    order.balanced()

    order = place(room['lines'](room['in_turn']), MANUAL)
    withdraw(order, positions=kit)
    assert access(order) == WAITS and order.states()['digital-access:digital-unlock'] == 'ready'
    order.move('payment', 'paid')
    assert access(order) == STARTED
    order.balanced()

    # The shop collected the price of the course alone and gave up the rest; without the kit that is everything.
    order = place(room['lines'](room['in_turn']), SPLIT)
    until(lambda: order.payment() == 'ready', 'payment ready')
    approve(provider, order)
    until(lambda: order.payment() == 'authorized', 'payment authorized')
    collect(order, order.read()['money']['minor'] // 2, final=True)
    assert order.payment() == 'partially_captured' and access(order) == WAITS
    entry = withdraw(order, positions=kit)
    assert (entry['creditMinor'], entry['refundMinor']) == (order.read()['money']['minor'] // 2, 0), entry
    assert access(order) == STARTED, access(order)
    order.balanced()
    passed('access starts when the goods before it were withdrawn, and when the buyer owes nothing any more')


def never_starts(provider, room):
    """An order that is over ends its access, and money that still arrives starts nothing."""
    for sold in (room['in_turn'], room['beside']):
        order = place(room['lines'](sold), CARD)
        until(lambda: order.payment() == 'ready', 'payment ready')
        call(f'/store-api/payments/{order.attempt()}/cancel', {}, {**order.h, 'Idempotency-Key': key()})
        until(lambda: order.payment() == 'cancelled', 'payment cancelled')
        assert access(order) == NEVER, access(order)
        # The release before this one left a promise of a cancelled order as it was, and its agreement does not know it.
        sql("""INSERT INTO order_entitlements(tenant,id,order_id,subject_id,holder_id,state)
            VALUES(:'shop',:'order'||'-earlier',:'order','earlier','member','pending');""", order=order.id)
        before = rights(order)
        provider.captured.add(order.attempt())
        provider.reference[order.attempt()] = 'approved'
        webhook(order)
        until(lambda: order.payment() == 'captured_late', 'the money came anyway')
        idle(order)
        assert rights(order) == before and order.read()['state'] == 'payment_review', (rights(order), order.read()['state'])
        order.balanced()

    order = place(room['lines'](room['in_turn']), MANUAL)
    order.move('order', 'cancelled')
    assert access(order) == NEVER, access(order)
    order.balanced()
    order = place(room['lines'](room['beside']), MANUAL)
    order.move('payment', 'paid')
    order.move('payment', 'refunded', amountMinor=order.read()['money']['minor'])
    order.move('order', 'cancelled')
    assert access(order) == ENDED, access(order)
    order.balanced()

    order = place(room['lines'](room['in_turn']), MANUAL)
    assert withdraw(order)['whole'] and access(order) == NEVER, access(order)
    order.balanced()
    passed('the end of an order revokes its access and tells so, and money that arrives later starts nothing')


def left_out(room):
    """Both sides leave out a step: access whose own step it was is taken back, and access that waited for it waits no more."""
    email = f'change-{SUFFIX}@example.test'
    made = call('/store-api/account/register', {'name': 'Fixture Buyer', 'email': email, 'password': PASSWORD}, PUBLIC)
    buyer = {**PUBLIC, 'x-customer-token': made['customerToken']}
    person = call('/store-api/commerce/eis/action-space', h=buyer)['actor']
    call(COMMERCE + '/eis/setup', {
        'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True},
                       {'id': person, 'partyRef': person.removeprefix('principal:'), 'displayKind': 'customer', 'active': True}],
        'mandates': [{'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True},
                     {'id': 'm-change', 'principalId': person, 'role': 'buyer', 'allowedActions': ['accept_amendment'], 'active': True}]}, AH)

    def without(order, step):
        """The merchant proposes to leave out a step and the buyer accepts it."""
        agreement = {'agreementId': order.kernel()['agreement']['id']}
        act = lambda path, h, verb, args: call(path + '/eis/execute', {'verb': verb, 'args': {**agreement, **args}}, {**h, 'Idempotency-Key': key()})['result']['amendment']
        change = act(COMMERCE, AH, 'propose_amendment', {'reason': 'without this step', 'deltaDag': {'cancelNodeKeys': [step]}})
        before = access(order)
        assert before == WAITS, before
        act('/store-api/commerce', buyer, 'accept_amendment', {'amendmentId': change['id'], 'proposalDigest': change['digest']})
        assert order.states()[step] == 'cancelled', order.states()

    course, goods = 'digital-access:digital-unlock', 'physical-goods:goods-delivery'
    open_steps = lambda order: int(sql("SELECT open_obligations FROM business_model_agreements WHERE tenant=:'shop' AND agreement_id=:'id';", id='agr_' + order.id))
    order = place(room['lines'](room['in_turn']), MANUAL, customer=email)
    without(order, course)
    assert access(order) == NEVER, access(order)
    for kind, state in (('payment', 'paid'), ('delivery', 'shipped'), ('delivery', 'delivered')):
        order.move(kind, state)
    assert access(order) == NEVER and order.states()[course] == 'cancelled', (access(order), order.states())
    order.balanced()

    order = place(room['lines'](room['in_turn']), MANUAL, customer=email)
    without(order, goods)
    assert access(order) == WAITS and order.states()[course] == 'ready', (access(order), order.states())
    order.move('payment', 'paid')
    assert access(order) == STARTED and order.states()[course] == 'satisfied', (access(order), order.states())
    order.balanced()

    order = place(room['lines'](room['in_turn']), MANUAL, customer=email)
    order.move('payment', 'paid')
    before = open_steps(order)
    without(order, goods)
    assert access(order) == STARTED and open_steps(order) == before - 2, (access(order), before, open_steps(order))
    order.balanced()
    passed('access starts without a step that both sides left out, and is taken back when its own step is')


def paid_back(room):
    """The whole price goes back and the order goes on: the offer says whether its access goes with the money."""
    course = 'digital-access:digital-unlock'
    offer = published_sale.publish(call, AH, 'course-for-its-money', [part(GOODS, room['kit']), part(ACCESS, product('Lifecycle evening course'))])
    shown = lambda: next(line for one in call(COMMERCE + '/offers', h=AH)['offers'] if one['id'] == offer['id'] for line in one['lines'] if line['lineId'] == course)['accessTerms']
    revise = lambda version, terms: call(COMMERCE + '/offers/revise', {'offerId': offer['id'], 'expectedVersion': version, 'accessTerms': {course: terms}}, AH)
    sold = lambda version: place(published_sale.cart_lines(call, PUBLIC, SHOP, offer, version=version), MANUAL)
    # A new offer says what holds without being asked, and takes no third answer.
    assert shown() == {'days': None, 'maxUses': None, 'afterFullRefund': 'stays'}, shown()
    third = tool('commerce.offers.revise', {'offerId': offer['id'], 'expectedVersion': 1, 'accessTerms': {course: {'afterFullRefund': 'maybe'}}})
    assert third['isError'], third

    order = sold(1)
    order.move('payment', 'paid')
    order.move('payment', 'refunded', amountMinor=order.read()['money']['minor'])
    assert access(order) == STARTED and order.read()['state'] != 'cancelled', access(order)
    order.balanced()

    revise(1, {'days': 30, 'maxUses': None, 'afterFullRefund': 'ends'})
    part_back, all_back, promised = sold(2), sold(2), sold(2)
    # Terms that leave the refund open keep what the offer says, and orders keep the terms they were sold with.
    revise(2, {'days': 60})
    assert shown() == {'days': 60, 'maxUses': None, 'afterFullRefund': 'ends'}, shown()
    revise(3, {'afterFullRefund': 'stays'})

    order, price = part_back, part_back.read()['money']['minor']
    order.move('payment', 'paid')
    order.move('delivery', 'shipped')
    order.move('delivery', 'delivered')
    entry = withdraw(order, positions=[{'id': room['kit'], 'quantity': 1}])
    order.move('return', 'received', returnId=entry['id'])
    order.move('payment', 'refunded', amountMinor=entry['refundMinor'])
    assert 0 < entry['refundMinor'] < price and access(order) == STARTED, (entry, access(order))
    order.move('payment', 'refunded', amountMinor=price - entry['refundMinor'])
    assert access(order) == ENDED, access(order)
    order.balanced()

    order = all_back
    order.move('payment', 'paid')
    order.move('payment', 'refunded', amountMinor=price - 1)
    assert access(order) == STARTED, access(order)
    order.move('payment', 'refunded', amountMinor=1)
    assert access(order) == ENDED and order.read()['state'] != 'cancelled', (access(order), order.read()['state'])
    order.balanced()

    order = promised
    assert access(order) == WAITS
    order.move('order', 'cancelled')
    assert access(order) == NEVER, access(order)
    order.balanced()
    passed('access goes with the money or stays after a full refund, as the offer said when it was sold')


def starts_late(room):
    """A payment another release stored, the days a right was sold for and the dates a merchant stated."""
    order = place(room['lines'](room['beside']), MANUAL)
    sql("""UPDATE orders SET data = jsonb_set(jsonb_set(data, '{payment,state}', '"paid"'), '{state}', '"in_progress"')
        WHERE tenant=:'shop' AND id=:'order';""", order=order.id)
    assert access(order) == WAITS
    order.move('delivery', 'shipped')
    assert access(order) == STARTED, access(order)
    order.balanced()

    day = 86_400
    limited = published_sale.publish(call, AH, 'thirty-days', [part(GOODS, room['kit']), part(ACCESS, product('Lifecycle month'))],
                                     relations=[after(GOODS, ACCESS)])
    call(COMMERCE + '/offers/revise', {'offerId': limited['id'], 'expectedVersion': 1,
                                       'accessTerms': {'digital-access:digital-unlock': {'days': 30}}}, AH)
    order = place(published_sale.cart_lines(call, PUBLIC, SHOP, limited, version=2), MANUAL)
    now = int(time.time())
    call(COMMERCE + '/entitlements', {'id': 'season-' + SUFFIX, 'orderId': order.id, 'subjectId': 'season', 'holderId': 'member', 'paid': False,
                                      'validFrom': now - 10 * day, 'validUntil': now + 10 * day}, AH)
    sql("UPDATE order_entitlements SET valid_from=valid_from-:'day'::bigint*5, valid_until=valid_until-:'day'::bigint*5 WHERE tenant=:'shop' AND order_id=:'order' AND subject_id<>'season';",
        order=order.id, day=day)
    for kind, state in (('payment', 'paid'), ('delivery', 'shipped'), ('delivery', 'delivered')):
        order.move(kind, state)
    [sold], [season] = ([row for row in rights(order) if (row['subject'] == 'season') is own] for own in (False, True))
    assert sold['state'] == season['state'] == 'active', (sold, season)
    assert sold['until'] - sold['from'] == 30 * day and 0 <= sold['from'] - now < 120, (sold, now)
    assert (season['from'], season['until']) == (now - 10 * day, now + 10 * day), (season, now)
    order.balanced()
    passed('a payment another release stored starts the access, sold days count from the start, and dates a merchant stated stay')


def waits_in_line(kit):
    """A rental step can start access, so it takes its order before the rental and the agreement, like every other change."""
    order = place([kit], MANUAL)
    id = 'line-' + SUFFIX
    rental = call(COMMERCE + '/rentals', {'id': id, 'orderId': order.id, 'resourceKey': LOAN, 'depositMinor': 5000}, AH)
    move = lambda action: rental.update(call(COMMERCE + '/rentals/transition', {'id': id, 'action': action, 'revision': rental['revision']}, AH)['rental'])
    move('handover')
    move('return_clean')
    first = Held(f"SELECT 1 FROM orders WHERE tenant='{SHOP}' AND id='{order.id}' FOR UPDATE")
    closing = threading.Thread(target=move, args=('close',))
    closing.start()
    try:
        until(first.waits, 'the closing rental waits for its order')
        for rows in (f"order_rentals WHERE tenant='{SHOP}' AND id='{id}'", f"kernel_agreements WHERE tenant='{SHOP}' AND idempotency_key='checkout:order:{order.id}'"):
            assert is_free(f'SELECT 1 FROM {rows} FOR UPDATE'), rows
    finally:
        first.release()
        closing.join()
    assert rental['state'] == 'closed', rental
    order.balanced()
    passed('closing a rental waits for its order before it takes the rental or the agreement')


def verify(provider, paypal_url):
    owner = call('/api/auth/register', {'workspaceId': SHOP, 'workspaceName': 'Order lifecycle', 'name': 'Owner', 'email': SHOP + '@example.test', 'password': PASSWORD})
    assert owner['workspace'] == SHOP
    AH.update({'Authorization': 'Bearer ' + owner['token'], **PUBLIC})
    manifest = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    manifest['id'] = APP
    card = copy.deepcopy(manifest['paymentProvider']['methods'][0])
    card.pop('delegatedCredentials', None)
    card.update(id='card', checkout='redirect', intent='capture', currencies=['EUR'],
                capabilities=['capture', 'refund', 'void', 'vault', 'recurring', 'disputes', 'details'])
    split = {**copy.deepcopy(card), 'id': 'split', 'intent': 'authorize', 'capabilities': [*card['capabilities'], 'authorize', 'multi_capture']}
    manifest['paymentProvider']['methods'] = [card, split]
    call('/api/apps', consent({'manifest': manifest}), AH)
    call('/api/apps', consent({'builtIn': 'paypal'}), AH)
    call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': key(), 'approve': True}, AH)
    settings = call(COMMERCE, h=AH)
    for method in settings['data']['payments']:
        if method['id'] in (CARD, SPLIT, PAYPAL, MANUAL, SIMULATED):
            method['active'] = True
    call(COMMERCE, {'data': settings['data'], 'revision': settings['revision']}, AH, 'PUT')
    room, gear = SLOT, LOAN
    for resource, capacity in ((room, 1), (gear, 2)):
        call(COMMERCE + '/capacity/pools', {'resourceKey': resource, 'totalCapacity': capacity, 'unit': 'slot'}, AH)
    goods = product('Lifecycle goods')

    fulfilment(goods)
    refused_flow(goods)
    final_state(goods)
    confirmed()
    over(goods, gear)
    simulated(goods)
    cancelled(goods, room)
    earlier_release(goods)
    rental(gear)
    same_article(provider)
    generic_provider(provider, goods)
    person_decides(provider, unheard_operations(provider, goods))
    broken_kernel(provider, goods)
    kernel_effects(provider, goods)
    paypal(paypal_url, goods)
    disputes(provider, goods)
    withdrawals(provider, goods)
    single_pieces(provider, goods)
    goods_back(provider, goods)
    same_books(provider, goods)
    nothing_leaves(provider, gear)
    renewals(provider)
    other_sources()
    digital(provider)
    waiting_access(provider)
    nothing_left_to_pay(provider, goods)

    quiet()
    stored = json.loads(sql("SELECT jsonb_agg(id) FROM orders WHERE tenant=:'shop';"))
    assert set(stored) == set(ORDERS) and len(ORDERS) == len(stored), 'every order of the shop is one of this suite'
    rows = kernel_ledger.check(SHOP, ORDERS, minimum=20)
    books = call(COMMERCE + '/authority', h=AH)['stock']
    assert books['differing'] == [] and books['compared'] >= 1, books
    passed(f"all {len(rows)} orders have an agreement, a kernel ledger equal to their payment ledger, the stock their products show, and rows their history rebuilds")


def main():
    provider = Provider(SECRET)
    service = {'url': provider.url, 'token': SECRET, 'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
    with paypal_fixture(SHOP) as paypal_url, artifact_path('kernel-order-lifecycle.log').open('w') as log:
        server = serve({
            **os.environ, 'PSP_WEBHOOK_SECRET': SECRET, 'PAYMENT_SERVICES': json.dumps({APP: {'1.0.0': service}}),
            'PAYPAL_ENVIRONMENT': 'sandbox', 'PAYPAL_SANDBOX_BASE_URL': paypal_url,
            'PAYPAL_SANDBOX_ACCOUNTS': json.dumps({SHOP: {'clientId': 'synthetic', 'clientSecret': 'synthetic-fixture-only', 'bnCode': 'Lifecycle_Test_Only'}}),
        }, BASE, log)
        try:
            verify(provider, paypal_url)
        finally:
            stop(server)
            provider.stop()


if __name__ == '__main__':
    main()
