#!/usr/bin/env python3
"""Fraud and risk layer through real HTTP/PostgreSQL with the neutral contract-fixture payment provider and a
contract-fixture risk provider: approve, review and decline decisions before capture, the merchant review queue,
the fulfillment hold, a failed provider's safe default, agent-aware Rule Builder rules with velocity, tenant
isolation, exact money on void and refund, and the chargeback loop with a guarantee claim.

Synthetic credentials only; no PSP or fraud provider is called and no real money moves."""
from testing.app_approval import consent
from testing.database import psql
from testing.payment_merchant_fixture import Fixture
from testing.risk_fixture import RiskFixture
from testing import delegated_provider
import base64, copy, hashlib, hmac, http.client, json, os, pathlib, socket, subprocess, time, urllib.error, urllib.parse, urllib.request, uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
PAY_SECRET = 'synthetic-risk-payment-credential-789'
RISK_SECRET = 'synthetic-risk-provider-credential-321'
PAY = 'risk_pay_fixture'
SHIELD = 'shield_fixture'
BROKEN = 'broken_risk_fixture'
CARD, HOLD, WALLET = 'risk-pay-fixture-card', 'risk-pay-fixture-hold', 'risk-pay-fixture-wallet'
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    PORT = probe.getsockname()[1]
BASE = f'http://127.0.0.1:{PORT}'
AH = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN'], 'x-tenant': 'workshop'}
FOREIGN = {**AH, 'x-tenant': 'atelier'}
SHOP = {'x-tenant': 'workshop'}


class PaymentFixture(Fixture):
    """The merchant payment fixture plus provider-authorized receipts, confirmed voids, receipt risk signals and agent credentials."""

    def __init__(self, secret):
        super().__init__(secret)
        self.radar = None
        # attemptId -> the credential echo every later receipt repeats (docs/agent-payments.md#provider-contract)
        self.echo = {}

    def answer(self, path, b):
        if path == '/v1/onboarding':
            status, v = super().answer(path, b)
            v['methods'] = ['card', 'hold', 'wallet']
            return status, v
        return super().answer(path, b)

    def execute(self, b):
        attempt, op = b['attemptId'], b['operation']
        reply = {k: b[k] for k in ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'environment', 'accountRef',
                                   'attemptId', 'orderId', 'amountMinor', 'currency']}
        reply.update(reference=b.get('reference') or 'REF-' + attempt, status='ready', confirmed=True)
        if delegated_provider.respond(b, reply):
            status, v = 200, reply
            if 'delegatedCredential' in v:
                self.echo[attempt] = v['delegatedCredential']
        elif op == 'reconcile' and self.reference.get(attempt) == 'authorized':
            status, v = 200, {**reply, 'status': 'authorized', 'authorizationId': 'AUTH-' + attempt, 'authorizedAmountMinor': b['amountMinor']}
        elif op == 'void':
            status, v = 200, {**reply, 'status': 'voided'}
        else:
            status, v = super().execute(b)
        if attempt in self.echo:
            v.setdefault('delegatedCredential', self.echo[attempt])
        if self.radar and v.get('status') in ('approved', 'authorized', 'captured'):
            v['risk'] = self.radar
        return status, v


def call(path, body=None, h=None, method=None, expected=200):
    if path == '/api/apps' and isinstance(body, dict) and 'manifest' in body:
        body = consent(body)
    req = urllib.request.Request(BASE + path, data=None if body is None else json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json', **(h or {})},
                                 method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            code, payload = r.status, r.read()
    except urllib.error.HTTPError as e:
        code, payload = e.code, e.read()
    assert code == expected, (path, code, payload[:500], expected)
    return json.loads(payload) if payload else None


def key():
    return uuid.uuid4().hex


def sql(statement):
    return subprocess.check_output(psql(os.getenv('DB_CONTAINER', 'rust-ai-commerce-postgres-1'), 'commerce', os.environ['TEST_DATABASE'],
                                        '-At', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True).strip()


def until(check, what, tries=200):
    for _ in range(tries):
        value = check()
        if value:
            return value
        time.sleep(0.15)
    raise AssertionError(what)


def state(attempt):
    return sql(f"SELECT state FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}';")


def assessment(attempt):
    raw = sql(f"SELECT row_to_json(r)::text FROM payment_risk_assessments r WHERE tenant='workshop' AND attempt_id='{attempt}';")
    return json.loads(raw) if raw else None


def decided(attempt):
    return until(lambda: (lambda a: a if a and a['status'] == 'decided' else None)(assessment(attempt)), 'risk decision ' + attempt)


def order_risk(order):
    return json.loads(sql(f"SELECT data->'payment'->'risk' FROM orders WHERE tenant='workshop' AND id='{order}';") or 'null')


def outbox(kind, value):
    return int(sql(f"SELECT count(*) FROM outbox WHERE tenant='workshop' AND kind='{kind}' AND data->>'attemptId'='{value}';"))


def jobs(attempt, op):
    return int(sql(f"SELECT count(*) FROM payment_jobs WHERE tenant='workshop' AND attempt_id='{attempt}' AND operation='{op}';"))


def address(country='DE'):
    return {'name': 'Risk Buyer', 'firstName': 'Risk', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
            'postalCode': '12345', 'city': 'Test', 'country': country}


def purchase(method=CARD, email=None, device=None):
    h = {**SHOP}
    c = call('/store-api/checkout/cart', {'session': key()}, h)
    h['sw-context-token'] = c['token']
    c = call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'notebook', 'quantity': 1}]}, h)
    s = c['checkout']
    s.update(paymentMethodId=method, customerEmail=email or f'risk-{key()[:8]}@example.test', billingAddress=address())
    call('/store-api/checkout/context', {'revision': c['revision'], 'checkout': s}, h, 'PUT')
    extra = {'x-risk-session': device} if device else {}
    o = call('/store-api/checkout/order', {}, {**h, 'Idempotency-Key': key(), **extra})
    return o, h, o['payment']['attemptId']


def approve_at_provider(attempt, h, provider_state='approved'):
    until(lambda: state(attempt) == 'ready', 'attempt ready')
    payments.reference[attempt] = provider_state
    call('/store-api/payments/' + attempt + '/reconcile', {}, {**h, 'Idempotency-Key': key()})


def policy(**fields):
    current = call('/api/payments/risk/settings', h=AH)
    body = {'enabled': True, 'providers': [SHIELD], 'paymentSignals': True, 'thresholds': {'review': 65, 'decline': 90},
            'failure': 'review', 'velocityHours': 24, 'rules': [], **fields}
    return call('/api/payments/risk/settings', {'revision': current['revision'], 'policy': body}, AH, 'PUT')


def signal(name, kind, op, value):
    return {'type': 'orderCustomField', 'config': {'renderedField': {'name': name, 'type': kind}, 'operator': op, 'renderedFieldValue': value}}


def rule(id, condition, decision):
    return {'id': id, 'name': {'en': id.replace('_', ' ')}, 'active': True, 'condition': condition, 'decision': decision, 'reason': id}


def manifests():
    m = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    m['id'] = PAY
    for action in m.get('actions', []):
        action.pop('paymentContract', None)
    wallet = copy.deepcopy(m['paymentProvider']['methods'][0])
    card = copy.deepcopy(wallet)
    card.pop('delegatedCredentials', None)
    card.update(id='card', checkout='redirect', intent='capture', capabilities=['capture', 'refund', 'void', 'disputes'])
    hold = copy.deepcopy(card)
    hold.update(id='hold', intent='authorize', capabilities=['capture', 'authorize', 'void', 'refund'])
    hold['name'] = {'en': 'Authorized card', 'de': 'Autorisierte Karte', 'fr': 'Carte autorisée', 'es': 'Tarjeta autorizada'}
    card['name'] = {'en': 'Risk card', 'de': 'Risikokarte', 'fr': 'Carte risque', 'es': 'Tarjeta de riesgo'}
    m['paymentProvider']['methods'] = [card, hold, wallet]

    def risk_app(id):
        return {'id': id, 'version': '1.0.0', 'coreApi': '1', 'runtime': 'service', 'category': 'payment',
                'name': {'en': 'Fixture risk', 'de': 'Fixture-Risiko', 'fr': 'Risque fixture', 'es': 'Riesgo fixture'},
                'permissions': ['payments.provider'], 'entities': [], 'slots': [], 'actions': []}
    return m, risk_app(SHIELD), risk_app(BROKEN)


def acp_purchase():
    session = call('/store-api/acp/checkout_sessions', {'line_items': [{'id': 'notebook', 'quantity': 1}], 'currency': 'eur',
                   'buyer': {'email': f'agent-{key()[:8]}@example.test', 'first_name': 'Agent', 'last_name': 'Buyer'},
                   'fulfillment_details': {'name': 'Agent Buyer', 'address': {'name': 'Agent Buyer', 'line_one': 'Fixture Street 1',
                                                                            'city': 'Berlin', 'state': 'BE', 'country': 'DE', 'postal_code': '10115'}}},
                   SHOP, expected=201)
    path = f'/store-api/acp/checkout_sessions/{session["id"]}/complete'
    done = call(path, {'payment_data': {'token': 'spt_ok_' + key(), 'provider': 'stripe'}},
                {**SHOP, 'Idempotency-Key': key(), 'API-Version': '2026-04-17'})
    order = done['order']['id']
    attempt = sql(f"SELECT id FROM payment_attempts WHERE tenant='workshop' AND order_id='{order}';")
    return order, attempt


def webhook(attempt, topic):
    notice = {'apiVersion': '1', 'provider': PAY, 'adapterVersion': '1.0.0', 'tenant': 'workshop', 'attemptId': attempt,
              'environment': 'contract-fixture', 'accountRef': 'acct-workshop-default', 'reference': 'REF-' + attempt, 'eventId': key(), 'topic': topic}
    payload = json.dumps(notice).encode()
    stamp = str(int(time.time()))
    signature = hmac.new(PAY_SECRET.encode(), stamp.encode() + b'.' + payload, hashlib.sha256).hexdigest()
    req = urllib.request.Request(BASE + f'/store-api/payment-providers/{PAY}/webhooks', data=payload, method='POST',
                                 headers={'Content-Type': 'application/json', 'x-tenant': 'workshop', 'x-payment-timestamp': stamp,
                                          'x-payment-signature': signature})
    with urllib.request.urlopen(req, timeout=30) as r:
        assert r.status == 200


def ship(order, expected):
    current = call(f'/api/merchant/orders/{order}', h=AH)
    return call(f'/api/merchant/orders/{order}/transition', {'revision': current['revision'], 'kind': 'delivery', 'state': 'shipped',
                                                             'deliveryIndex': 0, 'trackingCode': 'RISK-1', 'requestKey': 'ship-' + key()},
                AH, expected=expected)


def settings_and_validation():
    s = call('/api/payments/risk/settings', h=AH)
    assert s['revision'] == 0 and s['policy']['enabled'] is False and 'orderCustomField' in s['conditions']
    assert any(x['name'] == 'risk_agent_verified' for x in s['signals'])
    base = {'enabled': True, 'providers': [SHIELD], 'failure': 'approve'}
    call('/api/payments/risk/settings', {'revision': 0, 'policy': base}, AH, 'PUT', expected=400)
    call('/api/payments/risk/settings', {'revision': 0, 'policy': {**base, 'failure': 'review', 'providers': ['missing_app']}}, AH, 'PUT', expected=409)
    stock = {'type': 'cartLineItemStock', 'config': {'operator': '>', 'stock': 1}}
    call('/api/payments/risk/settings', {'revision': 0, 'policy': {**base, 'failure': 'review', 'rules': [rule('stock', stock, 'review')]}},
         AH, 'PUT', expected=400)
    saved = policy()
    assert saved['revision'] == 1
    call('/api/payments/risk/settings', {'revision': 0, 'policy': saved['policy']}, AH, 'PUT', expected=409)
    assert call('/api/payments/risk/settings', h=FOREIGN)['revision'] == 0
    print('PASS risk policy: safe default never approve, only installed risk apps, only risk Rule Builder conditions, revisions, own shop only')


def approve_flow():
    shield.verdict = {'decision': 'approve', 'score': 5, 'guarantee': True}
    email = f'guaranteed-{key()[:8]}@example.test'
    o, h, attempt = purchase(email=email, device='beacon-123')
    assert o['payment']['risk']['status'] == 'pending' and o['payment']['risk']['hold'] is True
    approve_at_provider(attempt, h)
    until(lambda: state(attempt) == 'captured', 'approved order captured')
    a = decided(attempt)
    assert a['decision'] == 'approve' and a['action'] == 'proceed' and a['guarantee']['amountMinor'] == a['amount_minor']
    assess = shield.of(a['id'])
    assert len(assess) == 1 and assess[0]['signals']['deviceSession'] == 'beacon-123'
    assert 'token' not in (assess[0].get('order') or {}).get('cart', {}), 'the cart token never leaves Core'
    assert sum(1 for c in payments.calls if c.get('attemptId') == attempt and c['operation'] == 'capture') == 1
    risk = order_risk(o['id'])
    assert risk['decision'] == 'approve' and risk['hold'] is False and risk['guaranteed'] is True
    assert outbox('risk.assessed', attempt) == 1 and outbox('risk.review_required', attempt) == 0
    print('PASS approve: the capture waits for the assessment, the provider guarantee is stored, fulfillment is released')
    return email, attempt, a


def review_flow():
    shield.verdict = {'decision': 'review', 'score': 70}
    o, h, attempt = purchase()
    approve_at_provider(attempt, h)
    a = decided(attempt)
    assert a['decision'] == 'review' and a['review'] == 'open' and a['action'] == 'hold' and a['held_operation'] == 'capture'
    time.sleep(1)
    assert state(attempt) == 'approved' and jobs(attempt, 'capture') == 0, 'review holds the capture'
    assert order_risk(o['id'])['hold'] is True
    assert 'risk' in json.dumps(ship(o['id'], 409)).lower()
    call(f'/api/payments/{attempt}/capture', {'approve': True}, {**AH, 'Idempotency-Key': key()}, expected=409)
    queue = call('/api/payments/risk?filter=open', h=AH)
    item = next(x for x in queue['assessments'] if x['id'] == a['id'])
    assert item['canReview'] and item['hold'] and queue['open'] >= 1
    assert outbox('risk.review_required', attempt) == 1
    call(f'/api/payments/risk/{a["id"]}/review', {'decision': 'approve', 'revision': item['revision'] - 1}, AH, expected=409)
    call(f'/api/payments/risk/{a["id"]}/review', {'decision': 'approve', 'revision': item['revision']}, FOREIGN, expected=404)
    assert assessment(attempt)['review'] == 'open', 'a foreign shop changes nothing'
    done = call(f'/api/payments/risk/{a["id"]}/review', {'decision': 'approve', 'revision': item['revision']}, AH)
    assert done['action'] == 'proceed'
    until(lambda: state(attempt) == 'captured', 'merchant approval releases the capture')
    after = assessment(attempt)
    assert after['review'] == 'approved' and after['decided_by'] and order_risk(o['id'])['hold'] is False
    call(f'/api/payments/risk/{a["id"]}/review', {'decision': 'decline', 'revision': after['revision']}, AH, expected=409)
    assert outbox('risk.approved', attempt) == 1
    until(lambda: shield.of(a['id'], 'feedback'), 'provider learns the merchant decision')
    ship(o['id'], 200)
    print('PASS review: the capture and shipping wait, merchant capture is refused, the merchant approves once, then capture and shipping proceed')


def decline_flows():
    shield.verdict = {'decision': 'decline', 'score': 95, 'reasons': ['stolen_card_pattern']}
    o, h, attempt = purchase()
    approve_at_provider(attempt, h)
    until(lambda: state(attempt) == 'cancelled', 'declined before capture: cancelled')
    a = assessment(attempt)
    assert a['decision'] == 'decline' and a['action'] == 'cancel' and 'app:shield_fixture:stolen_card_pattern' in a['reasons']
    assert jobs(attempt, 'capture') == 0 and outbox('risk.declined', attempt) == 1
    assert sql(f"SELECT count(*) FROM inventory_reservations WHERE tenant='workshop' AND attempt_id='{attempt}' AND NOT released;") == '0'
    print('PASS decline before capture: no capture, the payment is cancelled and the reserved stock released')

    # Provider-side authorization (authorize intent): the decline voids it, no money is captured or refunded.
    shield.verdict = {'decision': 'review', 'score': 40}
    o, h, attempt = purchase(method=HOLD)
    approve_at_provider(attempt, h, 'authorized')
    a = decided(attempt)
    assert state(attempt) == 'authorized' and a['review'] == 'open'
    call(f'/api/payments/risk/{a["id"]}/review', {'decision': 'decline', 'revision': a['revision']}, AH)
    until(lambda: state(attempt) == 'cancelled', 'declined authorization voided')
    row = sql(f"SELECT refunded_minor||'|'||coalesce(capture_id,'') FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}';")
    assert row == '0|' and jobs(attempt, 'void') == 1 and assessment(attempt)['action'] == 'void'
    print('PASS merchant decline of an authorization: exactly one void, nothing captured or refunded')


def failure_flows():
    policy(providers=[BROKEN])
    shield.verdict = {'decision': 'approve', 'score': 1}
    o, h, attempt = purchase()
    approve_at_provider(attempt, h)
    a = decided(attempt)
    assert a['decision'] == 'review' and 'source_failed:app:broken_risk_fixture' in a['reasons'] and state(attempt) == 'approved'
    policy(providers=[SHIELD], failure='decline')
    shield.malformed = True
    o, h, attempt = purchase()
    approve_at_provider(attempt, h)
    until(lambda: state(attempt) == 'cancelled', 'malformed answer counts as the safe default decline')
    shield.malformed = False
    assert jobs(attempt, 'capture') == 0
    policy()
    print('PASS a failed or malformed risk provider never approves: review by default, decline when configured')


def receipt_signals():
    policy(providers=[])
    payments.radar = {'score': 80, 'reasons': ['elevated_risk_level'], 'instrumentFingerprint': 'fp-' + key()}
    o, h, attempt = purchase()
    approve_at_provider(attempt, h)
    a = decided(attempt)
    payments.radar = None
    assert a['decision'] == 'review' and a['score'] == 80 and a['instrument_key'].startswith('instrument:')
    assert 'payment:risk_pay_fixture:elevated_risk_level' in a['reasons']
    policy()
    print('PASS payment provider receipt signals (Radar-style score and fingerprint) take part in the decision')


def agent_default_policy():
    """Earlier suites may leave a shop-wide agent rule (for example a required mandate); risk rules judge what it admits."""
    rows = call('/api/agent-payments', h=AH)['policies']
    for row in rows:
        if row['agent'] in ('*', 'unverified'):
            call(f"/api/agent-payments/policies/{urllib.parse.quote(row['agent'], safe='')}", {'revision': row['revision']}, AH, 'DELETE')


def agent_rules():
    agent_default_policy()
    unverified = {'type': 'andContainer', 'config': {'children': [
        signal('risk_agent_present', 'bool', '=', True), signal('risk_agent_verified', 'bool', '=', False),
        {'type': 'cartCartAmount', 'config': {'operator': '>', 'amount': 1}}]}}
    policy(providers=[], rules=[rule('unverified_agent_over_limit', unverified, 'review')])
    order, attempt = acp_purchase()
    a = decided(attempt)
    assert state(attempt) == 'captured' and a['decision'] == 'review' and 'rule:unverified_agent_over_limit' in a['reasons']
    assert json.loads(sql(f"SELECT signals::text FROM payment_risk_assessments WHERE attempt_id='{attempt}'"))['agent']['credential'] is True
    assert order_risk(order)['hold'] is True

    mandate = {'type': 'andContainer', 'config': {'children': [
        signal('risk_credential_present', 'bool', '=', True), signal('risk_mandate_present', 'bool', '=', False)]}}
    policy(providers=[], rules=[rule('mandate_missing', mandate, 'decline')])
    order, attempt = acp_purchase()
    until(lambda: state(attempt) == 'refunded', 'declined agent purchase refunded')
    row = sql(f"SELECT amount_minor||'|'||refunded_minor FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}';")
    amount, refunded = map(int, row.split('|'))
    assert amount == refunded > 0, row
    refunds = [c for c in payments.calls if c.get('attemptId') == attempt and c['operation'] == 'refund']
    assert len(refunds) == 1 and refunds[0]['input']['amountMinor'] == amount
    a = assessment(attempt)
    assert a['action'] == 'refund' and 'rule:mandate_missing' in a['reasons']
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': 1}, {**AH, 'Idempotency-Key': key()}, expected=409)
    print('PASS agent rules through Rule Builder: an unverified agent over the limit is reviewed; a credential without mandate is declined and refunded exactly once, in full')

    velocity = signal('risk_velocity_customer', 'int', '>=', 2)
    policy(providers=[], rules=[rule('customer_velocity', velocity, 'review')])
    email = f'velocity-{key()[:8]}@example.test'
    decisions = []
    for _ in range(3):
        o, h, attempt = purchase(email=email)
        approve_at_provider(attempt, h)
        decisions.append(decided(attempt)['decision'])
    assert decisions == ['approve', 'approve', 'review'], decisions
    policy()
    print('PASS velocity per customer: the third purchase of one buyer inside the window is reviewed')


def linked_buyer():
    """A shopper with an account who connected a personal agent to it: the headers of the shopper and those of the agent."""
    client, back = 'https://risk-agent.example.test/client', 'https://risk-agent.example.test/callback'
    call('/api/personal-agents/risk-agent', {'name': 'Risk agent', 'clientId': client, 'redirectUris': [back], 'active': True, 'revision': 0}, AH, 'PUT')
    linking = call('/api/personal-agents', h=AH)['linking']
    if not linking['enabled']:
        call('/api/personal-agents/settings', {'enabled': True, 'revision': linking['revision']}, AH, 'PUT')
    made = call('/store-api/account/register', {'name': 'Risk Buyer', 'firstName': 'Risk', 'lastName': 'Buyer', 'email': f'linked-{key()[:8]}@example.test',
                                                'password': 'Synthetic-risk-buyer-2026!', 'billingAddress': address(), 'shippingAddress': address()}, SHOP)
    shopper = {**SHOP, 'x-customer-token': made['customerToken']}
    verifier = key() + key()
    challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b'=').decode()
    query = urllib.parse.urlencode({'response_type': 'code', 'client_id': client, 'redirect_uri': back, 'scope': 'catalog cart purchase', 'state': 'risk',
                                    'code_challenge': challenge, 'code_challenge_method': 'S256'})
    asked = http.client.HTTPConnection('127.0.0.1', PORT, timeout=30)
    asked.request('GET', '/oauth/agent/authorize?' + query, headers=SHOP)
    answer = asked.getresponse()
    assert answer.status == 303, answer.read()
    wanted = urllib.parse.parse_qs(urllib.parse.urlsplit(answer.headers['Location']).query)['agent_link'][0]
    given = call(f'/store-api/account/agent-links/requests/{wanted}', {'approve': True, 'scopes': ['catalog', 'cart', 'purchase'], 'controls': {
        'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': 100000, 'periodLimitMinor': 200000, 'currency': 'EUR'}}, shopper)
    code = urllib.parse.parse_qs(urllib.parse.urlsplit(given['redirectUrl']).query)['code'][0]
    form = urllib.parse.urlencode({'grant_type': 'authorization_code', 'code': code, 'code_verifier': verifier, 'redirect_uri': back, 'client_id': client})
    exchange = urllib.request.Request(BASE + '/oauth/agent/token', data=form.encode(), headers={**SHOP, 'Content-Type': 'application/x-www-form-urlencoded'})
    with urllib.request.urlopen(exchange, timeout=30) as response:
        access = json.load(response)['access_token']
    return shopper, {**SHOP, 'Authorization': 'Bearer ' + access}


def linked_agent():
    """The rule for an agent the shopper connected to the account sees that agent, and no other one."""
    policy(providers=[], rules=[rule('linked_agent', signal('risk_agent_linked', 'bool', '=', True), 'review')])
    shopper, agent = linked_buyer()

    def tool(name, arguments):
        answer = call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, agent)
        assert 'result' in answer and not answer['result'].get('isError'), answer
        return answer['result']['structuredContent']

    cart = tool('cart.create', {})
    tool('cart.replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': [{'id': 'notebook', 'quantity': 1}]})
    h = {**shopper, 'sw-context-token': cart['token']}
    chosen = call('/store-api/checkout/cart', h=h)
    call('/store-api/checkout/context', {'revision': chosen['revision'], 'checkout': {**chosen['checkout'], 'paymentMethodId': CARD}}, h, 'PUT')
    order = tool('checkout.complete', {'cartToken': cart['token'], 'idempotency_key': 'risk-' + key()})
    attempt = sql(f"SELECT id FROM payment_attempts WHERE tenant='workshop' AND order_id='{order['id']}';")
    approve_at_provider(attempt, h)
    a = decided(attempt)
    seen = json.loads(sql(f"SELECT signals::text FROM payment_risk_assessments WHERE attempt_id='{attempt}'"))['agent']
    assert seen['present'] and seen['linked'] and a['decision'] == 'review' and 'rule:linked_agent' in a['reasons'], (seen, a)
    _, attempt = acp_purchase()
    a = decided(attempt)
    assert a['decision'] == 'approve' and 'rule:linked_agent' not in a['reasons'], a
    policy()
    print('PASS an agent the shopper connected to the account is seen as linked, and an agent without a connection is not')


def chargeback_loop(email, attempt, first):
    payments.dispute(attempt, first['amount_minor'])
    payments.disputes[attempt][0]['reason'] = 'fraudulent'
    webhook(attempt, 'dispute')
    claimed = until(lambda: (lambda a: a if a['claim'] and a['claim'].get('status') == 'submitted' else None)(assessment(attempt)), 'guarantee claim')
    assert claimed['outcome'] == 'chargeback' and claimed['claim']['amountMinor'] == first['amount_minor']
    assert shield.of(first['id'], 'claim')
    # The claim and the feedback are two jobs of one dispute; either may run first.
    until(lambda: shield.of(first['id'], 'feedback'), 'chargeback feedback')
    assert outbox('risk.chargeback', attempt) == 1 and outbox('risk.claim_submitted', attempt) == 1
    payments.dispute(attempt, first['amount_minor'], status='lost')
    payments.disputes[attempt][0]['reason'] = 'fraudulent'
    webhook(attempt, 'dispute')
    until(lambda: assessment(attempt)['outcome'] == 'chargeback_lost', 'lost chargeback recorded')
    until(lambda: len(shield.of(first['id'], 'feedback')) >= 2, 'provider learns the lost chargeback')
    assert len(shield.of(first['id'], 'claim')) == 1, 'one claim per guaranteed order'

    prior = signal('risk_prior_chargebacks', 'int', '>=', 1)
    policy(providers=[], rules=[rule('prior_chargeback', prior, 'decline')])
    o, h, next_attempt = purchase(email=email)
    approve_at_provider(next_attempt, h)
    until(lambda: state(next_attempt) == 'cancelled', 'buyer with a chargeback declined')
    policy()
    print('PASS chargeback loop: the dispute outcome reaches the risk history and the providers, the guarantee is claimed once, and a rule on prior chargebacks declines the next purchase')


def isolation(first):
    assert all(x['id'] != first['id'] for x in call('/api/payments/risk', h=FOREIGN)['assessments'])
    call(f'/api/payments/risk/{first["id"]}', h=FOREIGN, expected=404)
    assert call(f'/api/payments/risk/{first["id"]}', h=AH)['id'] == first['id']
    call('/api/payments/risk?filter=bogus', h=AH, expected=400)
    print('PASS tenant isolation: another shop cannot list, read or decide this shop\'s assessments')


payments = PaymentFixture(PAY_SECRET)
shield = RiskFixture(RISK_SECRET)
fixture_cfg = {'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
services = {PAY: {'1.0.0': {**fixture_cfg, 'url': payments.url, 'token': PAY_SECRET}},
            SHIELD: {'1.0.0': {**fixture_cfg, 'url': shield.url, 'token': RISK_SECRET}},
            BROKEN: {'1.0.0': {**fixture_cfg, 'url': 'http://127.0.0.1:9', 'token': RISK_SECRET}}}
env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{PORT}', 'PAYMENT_SERVICES': json.dumps(services), 'PAYPAL_ACCOUNTS': '{}', 'PAYPAL_SANDBOX_ACCOUNTS': '{}'}
ROOT.joinpath('artifacts').mkdir(exist_ok=True)
log = open(ROOT / 'artifacts/risk.log', 'w')
server = None
try:
    server = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=env, stdout=log, stderr=log)
    for _ in range(150):
        if server.poll() is not None:
            raise RuntimeError('See artifacts/risk.log')
        try:
            call('/health')
            break
        except OSError:
            time.sleep(0.2)
    pay, shield_app, broken_app = manifests()
    for m in (pay, shield_app, broken_app):
        call('/api/apps', {'manifest': m}, AH)
    call(f'/api/payment-providers/{PAY}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': key(), 'approve': True}, AH)
    config = call('/api/merchant/commerce', h=AH)
    for method in config['data']['payments']:
        if method['id'] in (CARD, HOLD, WALLET):
            method['active'] = True
    call('/api/merchant/commerce', {'data': config['data'], 'revision': config['revision']}, AH, 'PUT')
    settings_and_validation()
    first_email, first_attempt, first = approve_flow()
    review_flow()
    decline_flows()
    failure_flows()
    receipt_signals()
    agent_rules()
    linked_agent()
    isolation(first)
    chargeback_loop(first_email, first_attempt, first)
    call('/api/payments/risk/settings', {'revision': call('/api/payments/risk/settings', h=AH)['revision'],
                                         'policy': {'enabled': False}}, AH, 'PUT')
finally:
    if server and server.poll() is None:
        server.terminate()
        server.wait(timeout=15)
    payments.stop()
    shield.stop()
    log.close()
