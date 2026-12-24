#!/usr/bin/env python3
"""Merchant payment features through real HTTP/PostgreSQL and the neutral contract-fixture provider: dispute lifecycle
(evidence, won, lost, held refunds), payout/balance reads and the reconciliation CSV, saved methods with off-session
consent, subscription renewal with SCA and dunning, the access each paid period of a subscription gives, cancel/pause
self-service, and a POS card-terminal sale."""
from testing.app_approval import consent
from testing import kernel_ledger, published_sale
from testing.database import psql
from testing.payment_merchant_fixture import Fixture
from testing.runtime import await_ready, free_port
import copy, csv, hashlib, hmac, io, json, os, pathlib, subprocess, time, urllib.error, urllib.request, uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
SECRET = 'synthetic-merchant-provider-credential-456'
APP = 'merchant_fixture'
CARD = 'merchant-fixture-card'
READER = 'merchant-fixture-reader'
PORT = free_port()
BASE = f'http://127.0.0.1:{PORT}'
AH = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN'], 'x-tenant': 'workshop'}
PASSWORD = 'Synthetic-subscriber-2026!'


def call(path, body=None, h=None, method=None, expected=200, raw=False):
    if path == '/api/apps' and isinstance(body, dict) and 'manifest' in body:
        body = consent(body)
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(BASE + path, data=data, headers={'Content-Type': 'application/json', **(h or {})},
                                 method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            code, payload = r.status, r.read()
            headers = dict(r.headers)
    except urllib.error.HTTPError as e:
        code, payload, headers = e.code, e.read(), dict(e.headers)
    assert code == expected, (path, code, payload[:400], expected)
    if raw:
        return payload.decode(), headers
    return json.loads(payload) if payload else None


def key():
    return uuid.uuid4().hex


def sql(statement):
    return subprocess.check_output(psql(os.getenv('DB_CONTAINER', 'rust-ai-commerce-postgres-1'), 'commerce', os.environ['TEST_DATABASE'],
                                        '-At', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True).strip()


def until(check, what, tries=150):
    for _ in range(tries):
        value = check()
        if value:
            return value
        time.sleep(0.15)
    raise AssertionError(what)


def outbox(kind, field, value):
    return int(sql(f"SELECT count(*) FROM outbox WHERE tenant='workshop' AND kind='{kind}' AND data->>'{field}'='{value}';"))


def webhook(fixture, attempt, reference, topic=None):
    notice = {'apiVersion': '1', 'provider': APP, 'adapterVersion': '1.0.0', 'tenant': 'workshop', 'attemptId': attempt,
              'environment': 'contract-fixture', 'accountRef': 'acct-workshop-default', 'reference': reference, 'eventId': key()}
    if topic:
        notice['topic'] = topic
    payload = json.dumps(notice).encode()
    stamp = str(int(time.time()))
    signature = hmac.new(SECRET.encode(), stamp.encode() + b'.' + payload, hashlib.sha256).hexdigest()
    req = urllib.request.Request(BASE + f'/store-api/payment-providers/{APP}/webhooks', data=payload, method='POST',
                                 headers={'Content-Type': 'application/json', 'x-tenant': 'workshop', 'x-payment-timestamp': stamp,
                                          'x-payment-signature': signature})
    with urllib.request.urlopen(req, timeout=30) as r:
        assert r.status == 200


def manifest():
    m = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    m['id'] = APP
    card = copy.deepcopy(m['paymentProvider']['methods'][0])
    # The sample's agent credential kinds need `delegated_credential`, which these merchant methods do not declare.
    card.pop('delegatedCredentials', None)
    card.update(id='card', checkout='redirect', intent='capture', currencies=['EUR'],
                capabilities=['capture', 'refund', 'void', 'vault', 'recurring', 'disputes', 'payouts', 'details'])
    reader = copy.deepcopy(card)
    reader.update(id='reader', checkout='terminal', capabilities=['capture', 'refund', 'void', 'terminal', 'payouts'])
    reader['name'] = {'en': 'Card reader', 'de': 'Kartenleser', 'fr': 'Lecteur de carte', 'es': 'Lector de tarjetas'}
    m['paymentProvider']['methods'] = [card, reader]
    return m


def activate(methods, scope='/api/merchant/commerce'):
    config = call(scope, h=AH)
    for method in config['data']['payments']:
        if method['id'] in methods:
            method['active'] = True
    call(scope, {'data': config['data'], 'revision': config['revision']}, AH, 'PUT')


def address():
    return {'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
            'postalCode': '12345', 'city': 'Test', 'country': 'DE'}


def purchase(items, funding=None, customer=None, expected=200):
    h = {'x-tenant': 'workshop'}
    c = call('/store-api/checkout/cart', {'session': key()}, h)
    h['sw-context-token'] = c['token']
    if customer:
        c = call('/store-api/account/login', {'email': customer, 'password': PASSWORD}, h)
        h['sw-context-token'] = c['token']
        h['x-customer-token'] = c['customerToken']
    c = call('/store-api/checkout/cart/line-item', {'items': [i if isinstance(i, dict) else {'referencedId': i, 'quantity': 1} for i in items]}, h)
    s = c['checkout']
    s.update(paymentMethodId=CARD, customerEmail=customer or 'fixture@example.test', billingAddress=address())
    if funding:
        s['paymentFunding'] = funding
    call('/store-api/checkout/context', {'revision': c['revision'], 'checkout': s}, h, 'PUT')
    return call('/store-api/checkout/order', {}, {**h, 'Idempotency-Key': key()}, expected=expected), h


def state(attempt):
    return sql(f"SELECT state FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}';")


def paid(fixture, items=('notebook',), funding=None, customer=None):
    o, h, attempt = placed(items, funding, customer)
    captured(fixture, h, attempt)
    return o, h, attempt


def placed(items, funding, customer):
    """An order whose buyer has not approved the payment yet."""
    o, h = purchase(list(items), funding, customer)
    attempt = o['payment']['attemptId']
    until(lambda: state(attempt) == 'ready', 'attempt ready')
    return o, h, attempt


def captured(fixture, h, attempt):
    fixture.reference[attempt] = 'approved'
    call('/store-api/payments/' + attempt + '/reconcile', {}, {**h, 'Idempotency-Key': key()})
    until(lambda: state(attempt) == 'captured', 'attempt captured')


def disputes(fixture):
    o, _, attempt = paid(fixture)
    amount = int(sql(f"SELECT amount_minor FROM payment_attempts WHERE id='{attempt}';"))
    fixture.dispute(attempt, amount)
    webhook(fixture, attempt, 'REF-' + attempt, topic='dispute')
    listed = until(lambda: [d for d in call('/api/payments/disputes?attemptId=' + attempt, h=AH)['disputes']], 'dispute recorded')
    d = listed[0]
    assert d['status'] == 'needs_response' and d['heldMinor'] == amount and d['reason'] == 'product_not_received' and d['canRespond']
    assert outbox('payment.dispute.created', 'disputeId', d['id']) == 1
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': 1}, {**AH, 'Idempotency-Key': key()}, expected=409)
    print('PASS a dispute report holds its withdrawn funds and blocks refunding money the bank already took back')

    other = {**AH, 'x-tenant': 'atelier'}
    call('/api/payments/disputes/' + d['id'], h=other, expected=404)
    detail = call('/api/payments/disputes/' + d['id'], h=AH)
    assert o['orderNumber'] in detail['suggestedEvidence']['productDescription']
    assert 'fixture@example.test' not in json.dumps(detail['suggestedEvidence'])
    evidence = {**detail['suggestedEvidence'], 'customerCommunication': 'Customer confirmed delivery by email on 21 Nov.'}
    call(f"/api/payments/disputes/{d['id']}/evidence", {'revision': 1, 'evidence': evidence}, AH, 'PUT', expected=409)
    call(f"/api/payments/disputes/{d['id']}/evidence", {'revision': 0, 'evidence': {**evidence, 'cardNumber': '4242'}}, AH, 'PUT', expected=400)
    saved = call(f"/api/payments/disputes/{d['id']}/evidence", {'revision': 0, 'evidence': evidence}, AH, 'PUT')
    assert saved['evidenceRevision'] == 1
    call(f"/api/payments/disputes/{d['id']}/submit", {'approve': True, 'requestKey': key(), 'revision': 0}, AH, expected=409)
    call(f"/api/payments/disputes/{d['id']}/submit", {'approve': True, 'requestKey': key(), 'revision': 1}, AH)
    until(lambda: call('/api/payments/disputes/' + d['id'], h=AH)['status'] == 'under_review', 'evidence submitted')
    assert fixture.evidence[-1]['evidence']['customerCommunication'].startswith('Customer confirmed')
    assert fixture.evidence[-1]['disputeId'] == 'dp_1' and fixture.evidence[-1]['submit'] is True
    assert outbox('payment.dispute.evidence_submitted', 'disputeId', d['id']) == 1
    print('PASS evidence is prefilled from the order without customer data, saved under its revision and submitted once')

    fixture.dispute(attempt, amount, status='won', reinstated=amount)
    webhook(fixture, attempt, 'REF-' + attempt, topic='dispute')
    won = until(lambda: (lambda v: v if v['status'] == 'won' else None)(call('/api/payments/disputes/' + d['id'], h=AH)), 'dispute won')
    assert won['heldMinor'] == 0 and won['closedAt']
    assert outbox('payment.dispute.won', 'disputeId', d['id']) == 1
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': 1}, {**AH, 'Idempotency-Key': key()})
    until(lambda: state(attempt) == 'partially_refunded', 'refund after won dispute')
    fixture.dispute(attempt, amount, status='lost', withdrawn=amount, reinstated=amount)
    webhook(fixture, attempt, 'REF-' + attempt, topic='dispute')
    time.sleep(1)
    assert call('/api/payments/disputes/' + d['id'], h=AH)['status'] == 'won'
    print('PASS a won dispute reinstates the refundable balance and a terminal outcome never changes again')

    _, _, second = paid(fixture)
    fixture.dispute(second, amount, id='dp_2')
    call(f'/api/payments/{second}/dispute_sync', {'approve': True}, {**AH, 'Idempotency-Key': key()})
    lost = until(lambda: call('/api/payments/disputes?attemptId=' + second, h=AH)['disputes'], 'second dispute')[0]
    call(f"/api/payments/disputes/{lost['id']}/accept", {'approve': True, 'requestKey': key()}, AH)
    until(lambda: call('/api/payments/disputes/' + lost['id'], h=AH)['status'] == 'lost', 'dispute accepted')
    summary = call('/api/payments/disputes', h=AH)
    assert any(t['currency'] == 'EUR' and t['chargebackMinor'] >= amount for t in summary['totals'])
    assert outbox('payment.dispute.lost', 'disputeId', lost['id']) == 1
    reserved = sql(f"SELECT count(*) FROM inventory_reservations WHERE tenant='workshop' AND attempt_id='{second}' AND released;")
    assert reserved == '0', 'a lost dispute never restores inventory'
    print('PASS accepting a dispute records a lost chargeback without restoring inventory')

    _, _, third = paid(fixture)
    fixture.dispute(third, amount * 10, id='dp_3')
    webhook(fixture, third, 'REF-' + third, topic='dispute')
    time.sleep(1.5)
    assert call('/api/payments/disputes?attemptId=' + third, h=AH)['disputes'] == []
    fixture.dispute(third, amount, id='dp_2')
    webhook(fixture, third, 'REF-' + third, topic='dispute')
    time.sleep(1.5)
    assert call('/api/payments/disputes?attemptId=' + third, h=AH)['disputes'] == []
    print('PASS a dispute above the captured amount or another payment\'s dispute ID is rejected without ledger changes')
    return attempt, o


def payouts(fixture, attempt, order):
    balances = call('/api/payments/balances', h=AH)['accounts']
    default = next(a for a in balances if a['account']['channel'] == 'default')
    assert default['status'] == 'available' and {'currency': 'JPY', 'currencyScale': 0, 'availableMinor': -500, 'pendingMinor': 0, 'reservedMinor': 0} in default['balances']
    listed = call('/api/payments/payouts?channel=default&limit=10', h=AH)
    assert [p['id'] for p in listed['payouts']] == ['po_1', 'po_2'] and 'url' not in json.dumps(listed['account'])
    call('/api/payments/payouts?channel=default&limit=500', h=AH, expected=400)
    fixture.payout_transactions[:] = [
        {'id': 'txn_1', 'type': 'charge', 'amountMinor': 10000, 'feeMinor': 290, 'netMinor': 9710, 'currency': 'EUR', 'createdAt': '2026-11-27T10:00:00Z',
         'attemptId': attempt, 'sourceRef': 'ch_1', 'fees': [{'category': 'provider', 'amountMinor': 250, 'currency': 'EUR'}, {'category': 'platform', 'amountMinor': 40, 'currency': 'EUR'}]},
        {'id': 'txn_2', 'type': 'refund', 'amountMinor': -290, 'feeMinor': 0, 'netMinor': -290, 'currency': 'EUR', 'createdAt': '2026-11-27T11:00:00Z',
         'attemptId': 'foreign-attempt', 'fees': []},
    ]
    detail = call('/api/payments/payouts/po_1?channel=default', h=AH)
    rows = {r['id']: r for r in detail['transactions']}
    assert rows['txn_1']['orderNumber'] == order['orderNumber'] and 'attemptId' not in rows['txn_2'] and rows['txn_2']['orderNumber'] is None
    assert detail['totals'] == {'grossMinor': 9710, 'feeMinor': 290, 'netMinor': 9420, 'providerFeeMinor': 250, 'platformFeeMinor': 40, 'taxFeeMinor': 0, 'count': 2}
    text, headers = call('/api/payments/payouts/po_1/export?channel=default', h=AH, raw=True)
    assert headers['content-type'].startswith('text/csv') and 'attachment' in headers['content-disposition']
    table = list(csv.DictReader(io.StringIO(text)))
    assert [r['transaction_id'] for r in table] == ['txn_1', 'txn_2']
    assert table[0]['gross'] == '100.00' and table[0]['fee'] == '2.90' and table[0]['net'] == '97.10' and table[0]['provider_fee'] == '2.50'
    assert table[0]['order_number'] == order['orderNumber'] and table[1]['attempt_id'] == ''
    call('/api/payments/payouts/po_1/export?channel=default', h={**AH, 'x-tenant': 'atelier'}, expected=404)
    fixture.bad_payout = True
    call('/api/payments/payouts/po_1?channel=default', h=AH, expected=400)
    fixture.bad_payout = False
    print('PASS payouts, balances and exact fee breakdowns are read per account; the CSV names only the shop\'s own orders')


def register(email):
    h = {'x-tenant': 'workshop'}
    call('/store-api/account/register', {'name': 'Sub Scriber', 'firstName': 'Sub', 'lastName': 'Scriber', 'email': email, 'password': PASSWORD,
                                         'billingAddress': address(), 'shippingAddress': address()}, h)


def subscription_of(customer_headers):
    return call('/store-api/account/subscriptions', h=customer_headers)['subscriptions']


def renew(subscription):
    sql(f"UPDATE payment_subscriptions SET current_period_start=now()-interval '2 seconds',current_period_end=now()-interval '1 second' WHERE tenant='workshop' AND id='{subscription}';")


def cycle(subscription, sequence):
    return sql(f"SELECT status||'|'||coalesce(attempt_id,'') FROM payment_subscription_cycles WHERE tenant='workshop' AND subscription_id='{subscription}' AND sequence={sequence};")


def subscriptions(fixture):
    plan = call('/api/payments/subscription-plans/notebook', {'revision': 0, 'plan': {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1, 2]}}, AH, 'PUT')
    call('/api/payments/subscription-plans/notebook', {'revision': 0, 'plan': {'intervalUnit': 'month'}}, AH, 'PUT', expected=409)
    call('/api/payments/subscription-plans/notebook', {'revision': plan['revision'], 'plan': {'intervalUnit': 'fortnight'}}, AH, 'PUT', expected=400)
    email = 'subscriber-' + key()[:10] + '@example.test'
    register(email)
    purchase(['notebook'], {'save': True}, email, expected=400)
    purchase(['notebook', 'mug'], {'save': True, 'offSession': True}, email, expected=400)
    print('PASS plan products need a saved method with off-session consent and cannot be mixed with one-off products')

    o, h, attempt = paid(fixture, ['notebook'], {'save': True, 'offSession': True}, email)
    ch = {'x-tenant': 'workshop', 'x-customer-token': h['x-customer-token']}
    subs = until(lambda: subscription_of(ch), 'subscription created')
    s = subs[0]
    assert s['status'] == 'active' and s['intervalUnit'] == 'month' and s['amountMinor'] == o['money']['minor'] and s['cycles'][0]['status'] == 'paid'
    assert s['customerEmail'] is None, 'customers never see the merchant projection'
    methods = call('/store-api/account/payment-methods', h=ch)['elements']
    assert methods[0]['metadata']['usage'] == 'off_session'
    assert outbox('subscription.created', 'subscriptionId', s['id']) == 1
    print('PASS a paid signup with off-session consent records the consent, the saved method and an active subscription')

    # A shop that moved here charges nobody until its provider account is connected again.
    sql("UPDATE payment_provider_accounts SET data=data||'{\"awaitingReconnect\":true}' WHERE tenant='workshop';")
    renew(s['id'])
    time.sleep(5)
    assert cycle(s['id'], 2) == '' and subscription_of(ch)[0]['status'] == 'active'
    sql("UPDATE payment_provider_accounts SET data=data-'awaitingReconnect' WHERE tenant='workshop';")
    paid_cycle = until(lambda: cycle(s['id'], 2).startswith('paid|') and cycle(s['id'], 2), 'renewal paid')
    renewal = paid_cycle.split('|')[1]
    create = next(c for c in fixture.calls if c.get('attemptId') == renewal and c['operation'] == 'create')
    assert create['funding']['offSession'] is True and create['funding']['mit'] == {'reason': 'recurring', 'initialAttemptId': attempt, 'subscriptionId': s['id'], 'sequence': 2}
    assert create['funding']['reference'] == 'vault-' + attempt and create['amountMinor'] == s['amountMinor']
    assert outbox('subscription.renewed', 'subscriptionId', s['id']) == 1
    after = subscription_of(ch)[0]
    assert after['sequence'] == 2 and after['currentPeriodStart'] != s['currentPeriodStart']
    print('PASS a renewal places its own order and charges the saved method off-session with merchant-initiated flags')

    fixture.off_session = 'sca'
    renew(s['id'])
    until(lambda: cycle(s['id'], 3).startswith('action_required|'), 'renewal needs authentication')
    assert subscription_of(ch)[0]['status'] == 'action_required'
    url = sql(f"SELECT data->>'actionUrl' FROM outbox WHERE tenant='workshop' AND kind='subscription.action_required' AND data->>'subscriptionId'='{s['id']}';")
    assert url == 'https://provider.example.test/authenticate'
    third = cycle(s['id'], 3).split('|')[1]
    fixture.reference[third] = 'approved'
    call(f'/api/payments/{third}/reconcile', {'approve': True}, {**AH, 'Idempotency-Key': key()})
    until(lambda: cycle(s['id'], 3).startswith('paid|'), 'authenticated renewal paid')
    assert subscription_of(ch)[0]['status'] == 'active'
    print('PASS an SCA-required renewal hands the customer the provider page and completes after authentication')

    fixture.off_session = 'decline'
    renew(s['id'])
    until(lambda: cycle(s['id'], 4).startswith('retrying|'), 'declined renewal retries')
    current = subscription_of(ch)[0]
    assert current['status'] == 'past_due' and current['cycles'][0]['declineCode'] == 'insufficient_funds' and current['cycles'][0]['nextRetryAt']
    declined = cycle(s['id'], 4).split('|')[1]
    assert state(declined) == 'cancelled'
    sql(f"UPDATE payment_subscription_cycles SET next_retry_at=now() WHERE tenant='workshop' AND subscription_id='{s['id']}' AND sequence=4;")
    until(lambda: int(sql(f"SELECT attempts FROM payment_subscription_cycles WHERE subscription_id='{s['id']}' AND sequence=4;")) == 2 and cycle(s['id'], 4).startswith('retrying|'), 'second retry scheduled')
    sql(f"UPDATE payment_subscription_cycles SET next_retry_at=now() WHERE tenant='workshop' AND subscription_id='{s['id']}' AND sequence=4;")
    until(lambda: cycle(s['id'], 4).startswith('failed|'), 'schedule spent')
    assert subscription_of(ch)[0]['status'] == 'cancelled'
    assert outbox('subscription.payment_failed', 'subscriptionId', s['id']) >= 2 and outbox('subscription.cancelled', 'subscriptionId', s['id']) == 1
    print('PASS dunning retries a declined renewal on the plan schedule and cancels the subscription once it is spent')

    fixture.off_session = 'capture'
    _, h2, _ = paid(fixture, ['notebook'], {'save': True, 'offSession': True}, email)
    second = until(lambda: [x for x in subscription_of(ch) if x['status'] == 'active'], 'second subscription')[0]
    call(f"/store-api/account/subscriptions/{second['id']}/pause", {}, ch)
    assert subscription_of(ch)[[x['id'] for x in subscription_of(ch)].index(second['id'])]['status'] == 'paused'
    call(f"/store-api/account/subscriptions/{second['id']}/resume", {}, ch)
    cancelled = call(f"/store-api/account/subscriptions/{second['id']}/cancel", {}, ch)
    assert cancelled['status'] == 'active' and cancelled['cancelAtPeriodEnd'] is True
    call(f"/store-api/account/subscriptions/{second['id']}/cancel", {}, {'x-tenant': 'workshop'}, expected=401)
    renew(second['id'])
    until(lambda: next(x for x in subscription_of(ch) if x['id'] == second['id'])['status'] == 'cancelled', 'cancelled at period end')
    assert int(sql(f"SELECT count(*) FROM payment_subscription_cycles WHERE subscription_id='{second['id']}';")) == 1
    listed = call('/api/payments/subscriptions', h=AH)['subscriptions']
    assert any(x['id'] == second['id'] and x['customerEmail'] == email for x in listed)
    call(f"/api/payments/subscriptions/{second['id']}/cancel", {'approve': True}, AH, expected=409)
    print('PASS customers pause, resume and cancel at period end; cancellation charges nothing further')


def agreed_plan(fixture):
    """A subscription follows the plan its buyer agreed to in the checkout. What the merchant changes before the money arrives is for the next buyer."""
    email = 'agreed-' + key()[:10] + '@example.test'
    register(email)

    def bought(before, after, earlier_release=False):
        """What the buyer has once the payment is captured, if the plan of the product changed from `before` to `after` in between."""
        sku = product('Coffee box')
        path = '/api/payments/subscription-plans/' + sku
        revision = call(path, {'revision': 0, 'plan': before}, AH, 'PUT')['revision'] if before else 0
        _, h, attempt = placed([sku], {'save': True, 'offSession': True}, email)
        if earlier_release:
            sql(f"UPDATE payment_attempts SET provider_context=provider_context #- '{{funding,agreedPlan}}' WHERE tenant='workshop' AND id='{attempt}';")
        call(path, {'revision': revision, 'plan': after}, AH, 'PUT')
        captured(fixture, h, attempt)
        assert call('/store-api/payments/' + attempt, h=h)['savedPaymentMethodStatus'] == 'saved'
        assert not any('agreedPlan' in json.dumps(asked) for asked in fixture.calls if asked.get('attemptId') == attempt), 'the provider charges and does not know the plan'
        ch = {'x-tenant': 'workshop', 'x-customer-token': h['x-customer-token']}
        return [(s['status'], s['intervalUnit'], s['intervalCount'], s['plan']['trialDays'], s['plan']['retryDays']) for s in subscription_of(ch) if s['productId'] == sku]

    month = {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1, 2]}
    week = {'intervalUnit': 'week', 'intervalCount': 2, 'trialDays': 10, 'retryDays': [3]}
    monthly, weekly = ('active', 'month', 1, 0, [1, 2]), ('trialing', 'week', 2, 10, [3])
    found = {
        'a plan came': bought(None, month), 'the plan changed': bought(month, week), 'a trial was dropped': bought(week, month),
        'the plan went': bought(month, {**month, 'active': False}),
        'a plan came, ordered with the release before': bought(None, month, earlier_release=True),
        'the plan changed, ordered with the release before': bought(month, week, earlier_release=True)}
    assert found == {
        'a plan came': [], 'the plan changed': [monthly], 'a trial was dropped': [weekly], 'the plan went': [monthly],
        'a plan came, ordered with the release before': [monthly], 'the plan changed, ordered with the release before': [weekly]}, found
    print('PASS a subscription starts from the plan that was agreed at the order, and a payment of the release before from the plan of the moment')

    plain, tried = product('Coffee box'), product('Filter box')
    for sku, plan in ((plain, month), (tried, {**month, 'trialDays': 10})):
        call('/api/payments/subscription-plans/' + sku, {'revision': 0, 'plan': plan}, AH, 'PUT')

    def begun(products):
        o, h, _ = paid(fixture, products, {'save': True, 'offSession': True}, email)
        return [(s['productId'], s['status']) for s in subscription_of({'x-tenant': 'workshop', 'x-customer-token': h['x-customer-token']}) if s['initialOrderId'] == o['id']]

    found = begun([plain, tried]), begun([tried, plain])
    assert found == ([(plain, 'active')], [(tried, 'trialing')]), (found, plain, tried)
    print('PASS an order of several products with one interval follows the plan of its first product')


def product(label):
    sku = str(uuid.uuid4())
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': 'PLAN-' + sku[:8], 'options': {}, 'categoryIds': []},
        'commerce': {'price': 25.0, 'taxRate': 19, 'stock': 50, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                     'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'en': {'name': label, 'description': label}}}, AH)
    return sku


def rights(order):
    """The access rights of an order, and whether its agreement counts the access as given."""
    return json.loads(sql(f"""SELECT COALESCE(jsonb_agg(to_jsonb(e) ORDER BY e.id), '[]') FROM (
        SELECT id, subject_id, holder_id, state, valid_from, valid_until, max_uses, used_count, revision,
               (SELECT o.state FROM kernel_attestations a JOIN kernel_obligations o ON o.tenant=a.tenant AND o.id=a.obligation_id
                WHERE a.tenant=r.tenant AND a.attestation_type='line.claimed' AND a.evidence->>'record'=r.id) AS step
        FROM order_entitlements r WHERE tenant='workshop' AND order_id='{order}') e;"""))


def order_of(subscription, sequence):
    return sql(f"SELECT coalesce(order_id,'') FROM payment_subscription_cycles WHERE tenant='workshop' AND subscription_id='{subscription}' AND sequence={sequence};")


def renewed_access(fixture):
    """Every paid period of a subscription gives its own access, for the days and uses its offer had when it was bought."""
    day, sku = 86_400, product('Monthly tool licence')
    call('/api/payments/subscription-plans/' + sku, {'revision': 0, 'plan': {'intervalUnit': 'month', 'retryDays': [1]}}, AH, 'PUT')
    licence = published_sale.publish(call, AH, 'monthly-licence', [published_sale.part(published_sale.ACCESS, sku)])
    terms = lambda version, days, uses: call('/api/merchant/commerce/offers/revise', {
        'offerId': licence['id'], 'expectedVersion': version, 'accessTerms': {'digital-access:digital-unlock': {'days': days, 'maxUses': uses, 'afterFullRefund': 'ends'}}}, AH)
    terms(1, 30, 5)
    email = 'licensee-' + key()[:10] + '@example.test'
    register(email)
    fixture.off_session = 'capture'
    items = published_sale.cart_lines(call, {'x-tenant': 'workshop'}, 'workshop', licence, version=2)
    o, h, _ = paid(fixture, items, {'save': True, 'offSession': True}, email)
    buyer = {'x-tenant': 'workshop', 'x-customer-token': h['x-customer-token']}
    [first] = rights(o['id'])
    assert (first['state'], first['step'], first['valid_until'] - first['valid_from'], first['max_uses']) == ('active', 'satisfied', 30 * day, 5), first
    [sub] = until(lambda: subscription_of(buyer), 'subscription of the licence')
    # What the merchant gives this buyer by hand, and what the offer says from now on, is no term of the subscription.
    call('/api/merchant/commerce/entitlements/transition', {'id': first['id'], 'action': 'renew', 'revision': first['revision'], 'newValidUntil': first['valid_until'] + 90 * day}, AH)
    terms(2, 7, 1)

    renew(sub['id'])
    until(lambda: cycle(sub['id'], 2).startswith('paid|'), 'second period paid')
    second = order_of(sub['id'], 2)
    [right] = rights(second)
    same = lambda one: (one['subject_id'], one['holder_id'], one['max_uses'], one['used_count'])
    assert (right['state'], right['step']) == ('active', 'satisfied') and same(right) == same(first), (right, first)
    assert right['valid_until'] - right['valid_from'] == 30 * day and 0 <= time.time() - right['valid_from'] < 120, right
    [kept] = rights(o['id'])
    assert kept['state'] == 'active' and kept['valid_until'] == first['valid_until'] + 90 * day, kept
    print('PASS a paid period of a subscription gives access of its own, for the days and uses its offer had when it was bought')

    fixture.off_session = 'sca'
    renew(sub['id'])
    until(lambda: cycle(sub['id'], 3).startswith('action_required|'), 'third period waits for the bank')
    third, attempt = order_of(sub['id'], 3), cycle(sub['id'], 3).split('|')[1]
    [right] = rights(third)
    assert (right['state'], right['step']) == ('pending', 'ready'), right
    fixture.reference[attempt] = 'approved'
    call(f'/api/payments/{attempt}/reconcile', {'approve': True}, {**AH, 'Idempotency-Key': key()})
    until(lambda: cycle(sub['id'], 3).startswith('paid|'), 'third period paid')
    [right] = rights(third)
    assert (right['state'], right['step'], right['valid_until'] - right['valid_from']) == ('active', 'satisfied', 30 * day), right

    fixture.off_session = 'decline'
    renew(sub['id'])
    until(lambda: cycle(sub['id'], 4).startswith('retrying|'), 'fourth period declined')
    [right] = rights(order_of(sub['id'], 4))
    assert (right['state'], right['step']) == ('revoked', 'cancelled'), right
    fixture.off_session = 'capture'
    sql(f"UPDATE payment_subscription_cycles SET next_retry_at=now() WHERE tenant='workshop' AND subscription_id='{sub['id']}' AND sequence=4;")
    until(lambda: cycle(sub['id'], 4).startswith('paid|'), 'fourth period paid after all')
    [right] = rights(order_of(sub['id'], 4))
    assert (right['state'], right['step']) == ('active', 'satisfied'), right
    print('PASS access of a period waits for its payment and is taken back when the bank declines it')

    # Money the bank holds is not lost yet. Once it is, the access of that period goes with it and of no other one.
    disputed = cycle(sub['id'], 2).split('|')[1]
    fixture.dispute(disputed, sub['amountMinor'], id='dp_period')
    call(f'/api/payments/{disputed}/dispute_sync', {'approve': True}, {**AH, 'Idempotency-Key': key()})
    dispute = until(lambda: call('/api/payments/disputes?attemptId=' + disputed, h=AH)['disputes'], 'dispute about the second period')[0]
    assert dispute['heldMinor'] == sub['amountMinor'] and rights(second)[0]['state'] == 'active', (dispute, rights(second))
    call(f"/api/payments/disputes/{dispute['id']}/accept", {'approve': True, 'requestKey': key()}, AH)
    until(lambda: rights(second)[0]['state'] == 'revoked', 'access of the lost period ended')
    assert [rights(one)[0]['state'] for one in (o['id'], third)] == ['active', 'active']
    print('PASS access of a period ends with its money once a dispute is lost, where the offer says so')
    call(f"/api/payments/subscriptions/{sub['id']}/cancel", {'approve': True, 'atPeriodEnd': False}, AH)
    call('/api/merchant/commerce/offers/withdraw', {'offerId': licence['id'], 'expectedVersion': 3}, AH)


def terminal(fixture):
    channel = {'name': {'en-GB': 'Card register'}, 'kind': 'pos', 'active': True, 'locales': ['en-GB', 'de-DE', 'fr-FR', 'es-ES'], 'productIds': [],
               'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {}}}
    call('/api/automation/channels/card_pos', {'revision': 0, 'data': channel}, AH, 'PUT')
    call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'card_pos', 'country': 'DE', 'requestKey': key(), 'approve': True}, AH)
    assert not any(x['id'] == READER for x in call('/store-api/checkout/options', h={'x-tenant': 'workshop'})['payments'])

    def pos(op, body=None):
        return call('/api/pos/card_pos/' + op, body or {}, AH)

    reader = pos('reader_register', {'registrationCode': 'pair-1', 'label': 'Front desk', 'requestKey': key()})
    assert reader['label'] == 'Front desk' and reader['status'] == 'online'
    assert [r['id'] for r in pos('readers', {'refresh': True})['readers']] == [reader['id']]
    c = pos('create')['cart']
    c = pos('replace', {'cartToken': c['token'], 'revision': c['revision'], 'items': [{'id': 'mug', 'quantity': 1}]})
    c = pos('select', {'cartToken': c['token'], 'revision': c['revision'], 'checkout': {**c['checkout'], 'paymentMethodId': READER,
                                                                                         'customerEmail': 'terminal@example.test', 'billingAddress': address()}})
    o = pos('complete', {'cartToken': c['token'], 'revision': c['revision'], 'requestKey': key(), 'totalMinor': c['price']['totalMinor']})
    attempt = o['payment']['attemptId']
    until(lambda: state(attempt) == 'pending' and any(x.get('attemptId') == attempt and x['operation'] == 'create' for x in fixture.calls), 'terminal attempt created')
    pos('terminal_collect', {'cartToken': c['token'], 'readerId': reader['id'], 'requestKey': key()})
    until(lambda: attempt in fixture.collected, 'card collected on the reader')
    assert fixture.collected[attempt] == 'tmr_pair-1'
    pos('reconcile', {'cartToken': c['token'], 'requestKey': key()})
    until(lambda: state(attempt) == 'captured', 'terminal payment captured')
    assert sql(f"SELECT count(*) FROM outbox WHERE tenant='workshop' AND kind='pos.sale_completed' AND data->>'orderId'='{o['id']}';") == '1'
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': 100}, {**AH, 'Idempotency-Key': key()})
    until(lambda: state(attempt) == 'partially_refunded', 'terminal refund')
    call('/api/pos/card_pos/terminal_collect', {'cartToken': c['token'], 'readerId': reader['id'], 'requestKey': key()}, AH, expected=409)
    pos('reader_remove', {'readerId': reader['id'], 'requestKey': key()})
    assert pos('readers')['readers'] == []
    print('PASS a POS card-terminal sale pairs a reader, collects on it, captures, refunds and completes exactly once')


fixture = Fixture(SECRET)
cfg = {'url': fixture.url, 'token': SECRET, 'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{PORT}', 'PAYMENT_SERVICES': json.dumps({APP: {'1.0.0': cfg}}), 'PAYPAL_ACCOUNTS': '{}', 'PAYPAL_SANDBOX_ACCOUNTS': '{}'}
ROOT.joinpath('artifacts').mkdir(exist_ok=True)
log = open(ROOT / 'artifacts/payment-merchant.log', 'w')
server = None
started = kernel_ledger.started()
try:
    server = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=env, stdout=log, stderr=log)
    await_ready(server, lambda: call('/health'), 'see artifacts/payment-merchant.log')
    call('/api/apps', {'manifest': manifest()}, AH)
    call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': key(), 'approve': True}, AH)
    activate([CARD, READER])
    attempt, order = disputes(fixture)
    payouts(fixture, attempt, order)
    subscriptions(fixture)
    agreed_plan(fixture)
    renewed_access(fixture)
    terminal(fixture)
    # Later suites buy `notebook` as a one-off product: deactivate the plan this suite created.
    plan = next(p for p in call('/api/payments/subscription-plans', h=AH)['plans'] if p['productId'] == 'notebook')
    call('/api/payments/subscription-plans/notebook', {'revision': plan['revision'], 'plan': {**plan['plan'], 'active': False}}, AH, 'PUT')
    kernel_ledger.report('workshop', started, 'dispute, subscription and terminal')
finally:
    if server and server.poll() is None:
        server.terminate()
        server.wait(timeout=15)
    fixture.stop()
    log.close()
