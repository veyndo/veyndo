#!/usr/bin/env python3
"""One order through every path, over HTTP and PostgreSQL: what happens to an order reaches its kernel agreement once.

Paths: the merchant's manual payment, the generic payment provider, PayPal, the simulated card, a renewal, a POS sale, an
external order and a historical import; then parcels, completion, other final states, steps the merchant confirms,
cancellation, rental, withdrawal and dispute. Every
order ends with a kernel ledger that equals its payment ledger and rows that its history rebuilds. The provider answers
are local fixtures; the Stripe service runs the same ledger check in `stripe_payments.py`.
"""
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

from testing import kernel_ledger
from testing.app_approval import consent
from testing.checkout_paypal_fixture import paypal_fixture
from testing.payment_merchant_fixture import Fixture
from testing.runtime import ROOT, artifact_path, serve, stop

BASE = os.environ['BASE_URL']
SUFFIX = uuid.uuid4().hex[:10]
SHOP = 'lifecycle-' + SUFFIX
PASSWORD = 'Synthetic-lifecycle-2026!'
SECRET = 'synthetic-lifecycle-provider-credential'
APP = 'lifecycle_fixture'
CARD = 'lifecycle-fixture-card'
MANUAL, SIMULATED, PAYPAL = 'bank-transfer', 'demo-card', 'paypal-sandbox'
RETAIL = ['allocate_stock', 'book_receivable', 'capture_payment', 'ship_parcel', 'attest_delivery']
COMMERCE = '/api/merchant/commerce'
PUBLIC = {'x-tenant': SHOP}
AH = {}
# Every order this suite placed.
ORDERS = []


def key():
    return uuid.uuid4().hex


def call(path, body=None, h=None, method=None, expected=200):
    request = urllib.request.Request(BASE + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(h or {})},
                                     method=method or ('GET' if body is None else 'POST'))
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
    """The neutral provider, which can also keep silent: it captures, and nobody hears about it."""

    def __init__(self, secret):
        super().__init__(secret)
        self.silent, self.captured = set(), set()

    def answer(self, path, b):
        status, answer = super().answer(path, b)
        # This shop offers the card method only, no reader.
        return status, {**answer, 'methods': ['card']} if 'methods' in answer else answer

    def execute(self, b):
        attempt = b['attemptId']
        status, answer = super().execute(b)
        if b['operation'] == 'capture':
            self.captured.add(attempt)
        if attempt in self.silent and b['operation'] in ('capture', 'reconcile'):
            return 503, {'error': 'fixture lost the answer'}
        if b['operation'] == 'reconcile' and attempt in self.captured:
            answer.update(status='captured', captureId='CAP-' + attempt, settledAmountMinor=b['amountMinor'])
        return status, answer

    def captures(self, attempt):
        return len({c['requestKey'] for c in self.calls if c.get('attemptId') == attempt and c['operation'] == 'capture'})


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


def product(label, stock=50):
    sku = str(uuid.uuid4())
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': 'LIFE-' + sku[:8], 'options': {}, 'categoryIds': []},
        'commerce': {'price': 25.0, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                     'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'en': {'name': label, 'description': label}}}, AH)
    return sku


def stock(sku):
    return int(sql("SELECT stock FROM products WHERE tenant=:'shop' AND id=:'sku';", sku=sku))


def window(sku, resource, starts, ends, commitment='reserve_window'):
    return {'referencedId': sku, 'quantity': 1, 'offer': {
        'lineId': resource, 'offerId': 'lifecycle-offer', 'offerVersion': 1,
        'subject': {'tenant': SHOP, 'source': 'inventory', 'resourceType': 'resource', 'id': resource, 'version': '1'},
        'commitment': {'kind': commitment}, 'charge': {'kind': 'once'}, 'term': {'startEpochSecs': starts, 'endEpochSecs': ends}}}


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


def confirmed(seat, gear):
    """Steps no payment or parcel settles are confirmed from the order screen, and then the order completes."""
    service = {'referencedId': product('Lifecycle service'), 'quantity': 1, 'offer': {
        'lineId': 'service', 'offerId': 'lifecycle-offer', 'offerVersion': 1,
        'subject': {'tenant': SHOP, 'source': 'inventory', 'resourceType': 'resource', 'id': 'service', 'version': '1'},
        'commitment': {'kind': 'custom', 'code': 'provide_service'}, 'charge': {'kind': 'once'}}}
    order = place([window(product('Lifecycle seat'), seat, 7000, 8000), service,
                   window(product('Lifecycle loan'), gear, 7000, 8000, 'loan_and_return')], MANUAL)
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
    ended = place([window(product('Lifecycle late loan'), gear, 9000, 9500, 'loan_and_return')], MANUAL)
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
        order = place([window(product('Lifecycle raced loan'), gear, 9000, 9500, 'loan_and_return')], MANUAL)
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
    order = place([goods, window(product('Lifecycle room'), room, 5000, 6000)], MANUAL)
    total = order.read()['money']['minor']
    assert order.balances() == {'receivable': total, 'revenue': -total} and stock(goods) == on_hand - 1
    held = "SELECT string_agg(DISTINCT state, ',') FROM {} WHERE tenant=:'shop' AND {}=:'room';"
    windows = lambda: (sql(held.format('capacity_allocations', 'resource_key'), room=room), sql(held.format('kernel_allocations', 'pool_id'), room='pool:' + room))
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
    again = place([window(product('Lifecycle room again'), room, 5000, 6000)], MANUAL)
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
    order = place([window(product('Lifecycle gear'), gear, 5000, 6000, 'loan_and_return')], MANUAL)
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


def kernel_notice(provider, goods):
    """A notice about a kernel effect is no second way to book the money of an order."""
    order = paid(provider, [goods])
    before = order.everything()
    body = json.dumps({'eventId': key(), 'eventType': 'payment.captured', 'agreementId': order.kernel()['agreement']['id'], 'amountMinor': 100, 'unit': 'EUR'}).encode()
    stamp = str(int(time.time()))
    signature = hmac.new(SECRET.encode(), stamp.encode() + b'.' + body, hashlib.sha256).hexdigest()
    request = urllib.request.Request(BASE + COMMERCE + '/ops/psp/webhook', data=body, method='POST',
                                     headers={'Content-Type': 'application/json', **AH, 'X-Psp-Signature': f't={stamp},v1={signature}'})
    try:
        urllib.request.urlopen(request, timeout=30).close()
        raise AssertionError('the notice was booked')
    except urllib.error.HTTPError as error:
        with error:
            assert error.code == 409 and b'payment provider' in error.read()
    assert order.everything() == before
    order.balanced()
    passed('a signed notice about a kernel effect cannot book money on an order')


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


def withdrawals(provider, goods):
    """The review of a withdrawal ends the contract or opens the return."""
    def file(order):
        policy = call('/store-api/legal', h=order.h)
        assert policy['policyVersion']
        return call('/store-api/legal/requests', {'kind': 'withdrawal', 'name': 'Fixture Buyer', 'email': 'fixture@example.test', 'reference': 'as claimed',
                                                  'message': 'I withdraw', 'requestKey': key()}, order.h)['id']

    def review(request, state, revision=1, expected=200, **more):
        return call(f'/api/merchant/legal/requests/{request}', {'revision': revision, 'state': state, 'note': 'Checked', **more}, AH, 'PUT', expected)

    open_order = place([goods], MANUAL)
    request, before = file(open_order), open_order.everything()
    review(request, 'completed', expected=409, orderReference='no-such-order')
    assert open_order.everything() == before
    number = open_order.read()['orderNumber']
    answer = review(request, 'completed', orderReference=number)
    assert (answer['orderId'], answer['orderNumber']) == (open_order.id, number), answer
    assert open_order.read()['state'] == 'cancelled' and open_order.balances() == {}
    open_order.balanced()

    declined = place([goods], MANUAL)
    review(file(declined), 'declined', orderReference=declined.id)
    assert declined.states()['capture_payment'] == 'ready' and len(declined.facts('withdrawal.declined')) == 1

    shipped = paid(provider, [goods])
    total = shipped.read()['money']['minor']
    shipped.move('delivery', 'shipped')
    shipped.move('delivery', 'delivered')
    review(file(shipped), 'completed', orderReference=shipped.id)
    assert {k: v for k, v in shipped.states().items() if k not in RETAIL} == {'return_1_receive': 'satisfied', 'return_1_refund': 'ready'}, shipped.states()
    refund(shipped, total, 'refunded')
    assert shipped.states()['return_1_refund'] == 'satisfied' and shipped.balances() == {'refunds': total, 'revenue': -total}
    shipped.balanced()

    captured = paid(provider, [goods])
    review(file(captured), 'completed', orderReference=captured.id)
    states = captured.states()
    assert (states['ship_parcel'], states['attest_delivery'], states['return_1_refund']) == ('cancelled', 'cancelled', 'ready'), states
    refund(captured, total, 'refunded')
    assert not {'ready', 'pending'} & set(captured.states().values())
    captured.balanced()
    passed('an accepted withdrawal cancels an open order, and takes back and refunds what was shipped or paid; a declined one is documented')

    # An accepted withdrawal stays with its order, and accepting it again changes nothing there.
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

    # Goods sent on invoice come back: nothing was paid, so nothing is owed in either direction. The shop restocks them itself.
    unpaid = place([goods], MANUAL)
    on_hand = stock(goods)
    unpaid.move('delivery', 'shipped')
    accepted = file(unpaid)
    review(accepted, 'completed', orderReference=unpaid.id)
    assert unpaid.read()['state'] == 'cancelled' and unpaid.balances() == {} and shown(unpaid) == [], (unpaid.balances(), shown(unpaid))
    assert stock(goods) == on_hand
    assert {k: v for k, v in unpaid.states().items() if k not in RETAIL} == dict.fromkeys(('return_1_receive', 'return_1_refund'), 'satisfied')
    after = unpaid.everything()
    review(accepted, 'completed', 2, orderReference=unpaid.id)
    assert unpaid.everything() == after
    unpaid.balanced()

    # A review that is saved again records no return for a parcel that left after it.
    late = paid(provider, [goods])
    refund(late, total, 'refunded')
    accepted = file(late)
    review(accepted, 'completed', orderReference=late.id)
    late.move('delivery', 'shipped')
    before = late.everything()
    review(accepted, 'completed', 2, orderReference=late.id)
    assert late.everything() == before and 'return_1_receive' not in late.states()

    # Two requests about one paid order ask for its money once.
    twice = paid(provider, [goods])
    twice.move('delivery', 'shipped')
    first = file(twice)
    review(first, 'completed', orderReference=twice.id)
    before = twice.everything()
    review(first, 'completed', 2, orderReference=twice.id)
    assert twice.everything() == before and twice.states()['return_1_refund'] == 'ready'
    review(file(twice), 'completed', orderReference=twice.id)
    assert len([k for k, v in twice.states().items() if k.endswith('_refund') and v == 'ready']) == 1, twice.states()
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
    passed('an accepted withdrawal keeps its order, owes nothing back that was not paid, and asks for paid money once')


def renewals(provider):
    """A subscription renewal is an order of its own with its own agreement."""
    call('/api/payments/subscription-plans/notebook', {'revision': 0, 'plan': {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1]}}, AH, 'PUT')
    email = f'subscriber-{SUFFIX}@example.test'
    call('/store-api/account/register', {'name': 'Sub Scriber', 'firstName': 'Sub', 'lastName': 'Scriber', 'email': email, 'password': PASSWORD,
                                         'billingAddress': ADDRESS, 'shippingAddress': ADDRESS}, PUBLIC)
    first = paid(provider, ['notebook'], {'save': True, 'offSession': True}, email)
    subscription = until(lambda: sql("SELECT id FROM payment_subscriptions WHERE tenant=:'shop';"), 'subscription')
    sql("UPDATE payment_subscriptions SET current_period_start=now()-interval '2 seconds',current_period_end=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'id';", id=subscription)
    renewed = until(lambda: sql("""SELECT p.order_id FROM payment_subscription_cycles c JOIN payment_attempts p ON p.tenant=c.tenant AND p.id=c.attempt_id
        WHERE c.tenant=:'shop' AND c.subscription_id=:'id' AND c.sequence=2 AND c.status='paid';""", id=subscription), 'renewal paid')
    renewal = Order(renewed)
    total = first.read()['money']['minor']
    assert renewal.id != first.id and renewal.kernel()['agreement']['id'] != first.kernel()['agreement']['id']
    assert renewal.balances() == {'cash': total, 'revenue': -total} and shown(renewal) == ['ship_parcel', 'attest_delivery']
    first.balanced()
    renewal.balanced()
    passed('a renewal opens its own agreement with receivable, capture and its own delivery')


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
    onx = lambda name, arguments: tool(name, arguments, '/onx/mcp', {'Authorization': 'Bearer ' + partner['key'], **PUBLIC})['structuredContent']
    tax = lambda rate, amount: [{'name': 'veyndo:taxRate', 'value': rate}, {'name': 'veyndo:taxAmount', 'value': amount}]
    external = {'externalId': 'SO-' + SUFFIX, 'name': 'SO1', 'currency': 'EUR', 'paymentStatus': 'paid', 'orderSource': 'synthetic-channel',
                'customer': {'id': 'c1', 'email': 'buyer@example.test', 'tenantId': 'x', 'createdAt': '2026-12-01T10:00:00Z', 'updatedAt': '2026-12-01T10:00:00Z'},
                'shippingAddress': {'firstName': 'Max', 'lastName': 'Muster', 'address1': 'Weg 1', 'city': 'Berlin', 'zipCodeOrPostalCode': '10115', 'country': 'DE'},
                'lineItems': [{'sku': 'mug', 'quantity': 1, 'totalPrice': 10.7, 'customFields': tax('7', '0.70')}],
                'subTotalPrice': 10.7, 'shippingPrice': 0, 'orderTax': 0.7, 'totalPrice': 10.7}
    created = onx('create-sales-order', {'order': external})
    assert created['success'], created
    market = Order(created['order']['id'])
    assert onx('create-sales-order', {'order': external})['order']['id'] == market.id
    assert market.states()['capture_payment'] == 'satisfied' and market.balances() == {'cash': 1070, 'revenue': -1070}, market.balances()
    assert shown(market) == ['ship_parcel', 'attest_delivery']
    shipped = {'orderId': market.id, 'lineItems': [{'sku': 'mug', 'quantity': 1}], 'trackingNumbers': ['MARKET'], 'shippingCarrier': 'Synthetic'}
    assert onx('fulfill-order', shipped)['success'] and onx('fulfill-order', shipped)['success']
    assert market.states()['ship_parcel'] == 'satisfied' and len(market.facts('parcel.shipped')) == 1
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
    manifest['paymentProvider']['methods'] = [card]
    call('/api/apps', consent({'manifest': manifest}), AH)
    call('/api/apps', consent({'builtIn': 'paypal'}), AH)
    call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': key(), 'approve': True}, AH)
    settings = call(COMMERCE, h=AH)
    for method in settings['data']['payments']:
        if method['id'] in (CARD, PAYPAL, MANUAL, SIMULATED):
            method['active'] = True
    call(COMMERCE, {'data': settings['data'], 'revision': settings['revision']}, AH, 'PUT')
    room, seat, gear = 'room-' + SUFFIX, 'seat-' + SUFFIX, 'gear-' + SUFFIX
    for resource, capacity in ((room, 1), (seat, 1), (gear, 2)):
        call(COMMERCE + '/capacity/pools', {'resourceKey': resource, 'totalCapacity': capacity, 'unit': 'slot'}, AH)
    goods = product('Lifecycle goods')

    fulfilment(goods)
    refused_flow(goods)
    final_state(goods)
    confirmed(seat, gear)
    over(goods, gear)
    simulated(goods)
    cancelled(goods, room)
    earlier_release(goods)
    rental(gear)
    generic_provider(provider, goods)
    broken_kernel(provider, goods)
    kernel_notice(provider, goods)
    paypal(paypal_url, goods)
    disputes(provider, goods)
    withdrawals(provider, goods)
    renewals(provider)
    other_sources()

    quiet()
    stored = json.loads(sql("SELECT jsonb_agg(id) FROM orders WHERE tenant=:'shop';"))
    assert set(stored) == set(ORDERS) and len(ORDERS) == len(stored), 'every order of the shop is one of this suite'
    rows = kernel_ledger.check(SHOP, ORDERS, minimum=20)
    passed(f"all {len(rows)} orders have an agreement, a kernel ledger equal to their payment ledger, and rows their history rebuilds")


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
