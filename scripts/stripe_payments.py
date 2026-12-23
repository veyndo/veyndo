#!/usr/bin/env python3
"""Stripe provider through the real core, the real Rust connector binary, PostgreSQL and a deterministic Stripe API fixture; no real Stripe account or key."""
from testing.app_approval import consent
from testing.database import psql
from testing.runtime import ROOT, artifact_path, serve, stop
from testing import kernel_ledger, stripe_fixture
import base64, hashlib, hmac, json, os, socket, subprocess, time, urllib.error, urllib.request, uuid


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


opener = urllib.request.build_opener(NoRedirect)


def http(url, body=None, headers=None, method=None, expected=200, raw=False):
    data = None if body is None else (body if isinstance(body, bytes) else json.dumps(body).encode())
    req = urllib.request.Request(url, data=data, headers={'Content-Type': 'application/json', **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        r = opener.open(req, timeout=30)
        code, text, head = r.status, r.read(), r.headers
    except urllib.error.HTTPError as e:
        code, text, head = e.code, e.read(), e.headers
    assert code == expected, (url, code, text[:600], expected)
    if raw:
        return text.decode(), head
    return json.loads(text) if text else {}


def sql(statement):
    return subprocess.check_output(psql(os.getenv('DB_CONTAINER', os.getenv('TEST_DB_CONTAINER', 'veyndo-roadmap-postgres-1')), 'commerce', os.environ['TEST_DATABASE'], '-At', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True).strip()


fixture = stripe_fixture.start()
state = fixture.state
core_port, connector_port = port(), port()
core = f'http://127.0.0.1:{core_port}'
conn = f'http://127.0.0.1:{connector_port}'
token = 'synthetic-stripe-service-credential-' + uuid.uuid4().hex
whsec = 'whsec_synthetic_' + uuid.uuid4().hex
stripe_config = {'app': 'stripe', 'environments': {'contract-fixture': {
    'serviceToken': token, 'secretKey': 'sk_fixture_synthetic', 'publishableKey': 'pk_fixture_synthetic', 'webhookSecrets': [whsec],
    'coreUrl': core, 'publicUrl': conn + '/payments/stripe', 'apiBase': state.base, 'onboarding': 'express',
    'applicationFee': {'basisPoints': 100, 'fixedMinor': {}}, 'refundApplicationFee': True, 'cardFeatures': ['multicapture']}}}
VERSION = json.loads((ROOT / 'extensions/apps/stripe/manifest.json').read_text())['version']
services = {'stripe': {VERSION: {'url': conn + '/payments/stripe', 'token': token, 'environment': 'contract-fixture', 'approvalOrigins': [conn]}}}
core_env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{core_port}', 'BASE_URL': core, 'PAYMENT_SERVICES': json.dumps(services), 'PAYPAL_ACCOUNTS': '{}', 'PAYPAL_SANDBOX_ACCOUNTS': '{}'}
connector_env = {**os.environ, 'CONNECTOR_GATEWAY_TOKEN': 'fixture-gateway-' + uuid.uuid4().hex, 'CONNECTOR_SECRET_KEY': base64.urlsafe_b64encode(bytes([9]) * 32).decode(),
                 'CONNECTOR_DATABASE_URL': os.environ['DATABASE_URL'], 'CONNECTOR_PORT': str(connector_port), 'CONNECTOR_PUBLIC_URL': conn, 'STRIPE_PAYMENTS': json.dumps(stripe_config)}
ah = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN'], 'x-tenant': 'workshop'}
core_log = artifact_path('stripe/core.log').open('w')
connector_log = artifact_path('stripe/connectors.log').open('w')
server = connectors = None
waiting = []


def call(path, body=None, h=None, method=None, expected=200):
    if path == '/api/apps' and isinstance(body, dict):
        body = consent(body)
    return http(core + path, body, h, method, expected)


def rpc(path, body, expected=200, bearer=None, tenant=None):
    return http(conn + '/payments/stripe/v1/' + path, body, {'Authorization': 'Bearer ' + (bearer or token), 'x-tenant': tenant or body['tenant']}, expected=expected)


def wait(fn, what):
    for _ in range(150):
        v = fn()
        if v:
            return v
        time.sleep(.1)
    raise AssertionError('Timed out waiting for ' + what)


def payment(id, h):
    return call('/store-api/payments/' + id, h=h)


def state_of(id, h, wanted):
    return wait(lambda: (lambda v: v if v['state'] == wanted else None)(payment(id, h)), f'{id} {wanted}')


def purchase(method='stripe-card'):
    h = {'x-tenant': 'workshop'}
    c = call('/store-api/checkout/cart', {'session': uuid.uuid4().hex}, h)
    h['sw-context-token'] = c['token']
    c = call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'notebook', 'quantity': 1}]}, h)
    s = c['checkout']
    s.update(paymentMethodId=method, customerEmail='stripe-fixture@example.test', billingAddress={'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1', 'postalCode': '12345', 'city': 'Test', 'country': 'DE'})
    call('/store-api/checkout/context', {'revision': c['revision'], 'checkout': s}, h, 'PUT')
    o = call('/store-api/checkout/order', {}, {**h, 'Idempotency-Key': uuid.uuid4().hex})
    return o, h, o['payment']['attemptId']


def stripe_intent(attempt):
    return wait(lambda: next((p for p in state.intents.values() if p['metadata'].get('veyndo_attempt') == attempt), None), 'PaymentIntent of ' + attempt)


def event(kind, obj, account, event_id=None, stamp=None, secret=None):
    body = json.dumps({'id': event_id or 'evt_' + uuid.uuid4().hex[:20], 'object': 'event', 'type': kind, 'account': account, 'livemode': False, 'data': {'object': obj}}).encode()
    stamp = stamp or int(time.time())
    signature = hmac.new((secret or whsec).encode(), str(stamp).encode() + b'.' + body, hashlib.sha256).hexdigest()
    return body, {'Stripe-Signature': f't={stamp},v1={signature}'}


def deliver(kind, obj, account, expected=200, **k):
    body, headers = event(kind, obj, account, **k)
    return http(conn + '/payments/stripe/webhooks/contract-fixture', body, headers, expected=expected)


def public(pi):
    return stripe_fixture.view(state, pi)


def pays_out(expected):
    seen = call('/api/merchant/commerce/records/splits', h=ah)['payoutProvider']
    assert seen is expected, f'payout provider verified: {seen}, expected {expected}'


def onboard(ref_holder):
    pays_out(False)
    start = {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True}
    pending = call('/api/payment-providers/stripe/onboarding', start, ah)
    assert not pending['ready'] and pending['onboardingUrl'].startswith(conn + '/payments/stripe/connect/'), pending
    pays_out(False)
    created = next(c for c in state.calls if c['path'] == '/v1/accounts')
    assert created['params']['type'] == 'express' and created['params']['metadata[veyndo_tenant]'] == 'workshop' and created['account'] is None
    assert created['auth'] == 'Bearer sk_fixture_synthetic' and created['version'] == '2025-09-30.clover'
    _, head = http(pending['onboardingUrl'], expected=303, raw=True)
    http(head['Location'])
    ready = call('/api/payment-providers/stripe/onboarding', {**start, 'operation': 'status', 'requestKey': uuid.uuid4().hex}, ah)
    assert ready['ready'] and ready['accountRef'] == pending['accountRef'], ready
    accounts = call('/api/payment-providers', h=ah)['accounts']
    stored = next(a for a in accounts if a['provider'] == 'stripe')
    assert stored['ready'] and 'private-owner' not in json.dumps(ready)
    ref_holder['accountRef'] = ready['accountRef']
    ref_holder['account'] = next(iter(state.accounts))
    # Shares of partners are paid out only while Stripe itself says that the account pays out.
    status = lambda: call('/api/payment-providers/stripe/onboarding', {**start, 'operation': 'status', 'requestKey': uuid.uuid4().hex}, ah)
    pays_out(True)
    state.accounts[ref_holder['account']]['payouts_enabled'] = False
    assert status()['ready'], 'an account without payouts still takes payments'
    pays_out(False)
    state.accounts[ref_holder['account']]['payouts_enabled'] = True
    status()
    pays_out(True)
    print('PASS Payout provider: verified by the connected account alone, and withdrawn while Stripe does not pay it out')
    print('PASS Connect Express onboarding: platform-created account, signed Account Link redirect, readiness and enabled methods without personal data')


def activate(methods, mode=None):
    config = call('/api/merchant/commerce', h=ah)
    for m in config['data']['payments']:
        if m['id'] in methods:
            m['active'] = True
            if mode:
                m['captureMode'] = mode
    call('/api/merchant/commerce', {'data': config['data'], 'revision': config['revision']}, ah, 'PUT')


def checkout_capture(ids):
    o, h, attempt = purchase()
    state_of(attempt, h, 'ready')
    pi = stripe_intent(attempt)
    created = next(c for c in state.calls if c['path'] == '/v1/payment_intents' and c['params'].get('metadata[veyndo_attempt]') == attempt)
    assert created['account'] == ids['account'] and created['params']['capture_method'] == 'automatic_async'
    assert created['params']['amount'] == str(o['money']['minor']) and created['params']['application_fee_amount'] == str(o['money']['minor'] // 100)
    session = call(f'/store-api/payments/{attempt}/session', h=h)
    assert session['uiUrl'].startswith(conn + '/payments/stripe/checkout?parent=') and session['readySignal'] and session['expiresIn'] == 600
    page, head = http(session['uiUrl'], raw=True)
    assert "frame-ancestors https://studio.example.test" in head['Content-Security-Policy'] and 'js.stripe.com/v3' in page
    origin = {'Origin': conn}
    http(conn + '/payments/stripe/session', {'sessionToken': session['sessionToken']}, expected=401)
    config = http(conn + '/payments/stripe/session', {'sessionToken': session['sessionToken']}, origin)
    assert config['stripeAccount'] == ids['account'] and config['amount'] == pi['amount'] and config['publishableKey'] == 'pk_fixture_synthetic'
    http(conn + '/payments/stripe/session', {'sessionToken': session['sessionToken'][:-2] + 'xx'}, origin, expected=401)
    assert http(conn + '/payments/stripe/confirm', {'sessionToken': session['sessionToken'], 'confirmationToken': 'ctoken_decline'}, origin)['next'] == 'retry'
    assert http(conn + '/payments/stripe/confirm', {'sessionToken': session['sessionToken'], 'confirmationToken': 'ctoken_ok'}, origin)['next'] == 'done'
    assert payment(attempt, h)['state'] == 'ready', 'a browser confirmation alone never settles the order'
    print('PASS Payment Element frame: parent-bound CSP, origin-bound session, server-side ConfirmationToken confirmation; the browser cannot settle')
    first = 'evt_' + uuid.uuid4().hex[:20]
    deliver('payment_intent.succeeded', public(pi), ids['account'], event_id=first)
    v = state_of(attempt, h, 'captured')
    assert deliver('payment_intent.succeeded', public(pi), ids['account'], event_id=first) == {'duplicate': True}
    deliver('payment_intent.succeeded', public(pi), ids['account'], expected=400, secret='whsec_attacker_secret')
    deliver('payment_intent.succeeded', public(pi), ids['account'], expected=400, stamp=int(time.time()) - 900)
    assert deliver('payment_intent.succeeded', public(pi), 'acct_foreign', )['ignored'] == 'account_mismatch'
    assert sql(f"SELECT count(*) FROM connector_stripe_events WHERE tenant='workshop' AND event_id='{first}' AND forwarded_at IS NOT NULL;") == '1'
    print('PASS Webhooks: verified Connect event forwarded once as signed core notification; forged, stale, replayed and foreign-account events change nothing')
    return attempt, h, pi, v


def refunds(attempt, h, pi, v, ids):
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': 100}, {**ah, 'Idempotency-Key': uuid.uuid4().hex})
    assert state_of(attempt, h, 'partially_refunded')['refundedMinor'] == 100
    made = [r for r in state.refunds.values() if r['payment_intent'] == pi['id']]
    assert len(made) == 1 and made[0]['amount'] == 100 and made[0]['refund_application_fee'] == 'true' and made[0]['metadata']['veyndo_attempt'] == attempt
    call(f'/api/payments/{attempt}/refund', {'approve': True, 'amountMinor': v['amountMinor']}, {**ah, 'Idempotency-Key': uuid.uuid4().hex}, expected=409)
    body = {'apiVersion': '1', 'provider': 'stripe', 'adapterVersion': VERSION, 'tenant': 'workshop', 'attemptId': attempt, 'orderId': v.get('orderId') or sql(f"SELECT order_id FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}';"),
            'environment': 'contract-fixture', 'accountRef': ids['accountRef'], 'method': 'card', 'intent': 'capture', 'amountMinor': v['amountMinor'], 'currency': v['currency'], 'currencyScale': v['currencyScale'],
            'reference': pi['id'], 'context': {'channel': 'default'}, 'operation': 'refund', 'requestKey': 'lost-refund-' + uuid.uuid4().hex[:8], 'input': {'amountMinor': 50}}
    state.behavior['lose:/v1/refunds'] = True
    rpc('payments/execute', body, expected=502)
    again = rpc('payments/execute', body)
    assert again['status'] == 'refunded' and again['refund']['amountMinor'] == 50
    assert len([r for r in state.refunds.values() if r['payment_intent'] == pi['id']]) == 2, 'a lost reply is recovered with the same idempotency key'
    print('PASS Refunds: exact partial refund with application fee refund, over-refund refused, lost Stripe reply recovered without a second refund')
    return body


def negative_controls(body, ids, pi):
    reconcile = {**body, 'operation': 'reconcile', 'requestKey': 'neg-' + uuid.uuid4().hex[:8], 'input': {}}
    rpc('payments/execute', reconcile, expected=401, bearer='wrong-credential-' + 'x' * 24)
    rpc('payments/execute', reconcile, expected=400, tenant='atelier')
    rpc('payments/execute', {**reconcile, 'accountRef': 'sa_foreign'}, expected=400)
    rpc('payments/execute', {**reconcile, 'amountMinor': reconcile['amountMinor'] + 1}, expected=400)
    rpc('payments/execute', {**reconcile, 'currency': 'USD'}, expected=400)
    rpc('payments/execute', {**reconcile, 'reference': 'pi_other'}, expected=400)
    rpc('payments/execute', {**reconcile, 'environment': 'live'}, expected=401)
    print('PASS RPC negative controls: wrong credential, tenant, account, amount, currency, reference and environment are refused')


def authorization(ids):
    activate({'stripe-card'}, 'authorize')
    o, h, attempt = purchase()
    state_of(attempt, h, 'ready')
    pi = stripe_intent(attempt)
    assert pi['capture_method'] == 'manual' and pi['_multicapture']
    # A pending 3DS step finishes on the standalone approval page; the redirect step goes straight to Stripe.
    approval = payment(attempt, h)['approvalUrl']
    assert approval.startswith(conn + '/payments/stripe/go/')
    pi['status'], pi['next_action'] = 'requires_action', {'type': 'use_stripe_sdk'}
    page, head = http(approval, raw=True)
    assert "frame-ancestors 'none'" in head['Content-Security-Policy'] and "data-standalone='true'" in page
    session = page.split("data-session='", 1)[1].split("'", 1)[0]
    pending = http(conn + '/payments/stripe/session', {'sessionToken': session}, {'Origin': conn})
    assert pending['action'] == 'sdk' and pending['clientSecret'] == pi['client_secret']
    pi['next_action'] = {'type': 'redirect_to_url', 'redirect_to_url': {'url': 'https://hooks.stripe.com/fixture/redirect/' + pi['id']}}
    _, head = http(approval, expected=303, raw=True)
    assert head['Location'] == 'https://hooks.stripe.com/fixture/redirect/' + pi['id']
    stripe_fixture.settle(pi)
    deliver('payment_intent.amount_capturable_updated', public(pi), ids['account'])
    state_of(attempt, h, 'authorized')
    total = pi['amount']
    call(f'/api/payments/{attempt}/capture', {'approve': True, 'amountMinor': 500, 'finalCapture': False}, {**ah, 'Idempotency-Key': uuid.uuid4().hex})
    assert state_of(attempt, h, 'partially_captured')
    call(f'/api/payments/{attempt}/capture', {'approve': True, 'amountMinor': total - 500, 'finalCapture': True}, {**ah, 'Idempotency-Key': uuid.uuid4().hex})
    state_of(attempt, h, 'captured')
    captures = [c for c in state.calls if c['path'].endswith(pi['id'] + '/capture')]
    assert [c['params']['amount_to_capture'] for c in captures] == ['500', str(total - 500)] and captures[0]['params']['final_capture'] == 'false'
    o2, h2, second = purchase()
    state_of(second, h2, 'ready')
    pi2 = stripe_intent(second)
    stripe_fixture.settle(pi2)
    deliver('payment_intent.amount_capturable_updated', public(pi2), ids['account'])
    state_of(second, h2, 'authorized')
    call(f'/api/payments/{second}/void', {'approve': True}, {**ah, 'Idempotency-Key': uuid.uuid4().hex})
    state_of(second, h2, 'cancelled')
    assert pi2['status'] == 'canceled'
    activate({'stripe-card'}, 'capture')
    print('PASS Manual capture: authorization, multicapture in two exact parts, and void releasing the authorization')


def sent(path):
    """The idempotency keys of every POST to one Stripe path."""
    return [c['key'] for c in state.calls if c['method'] == 'POST' and c['path'] == path]


def asked_later(attempt, operation):
    """The provider did not know the operation; so much time passes that it cannot arrive any more."""
    where = f"tenant='workshop' AND attempt_id='{attempt}' AND operation='{operation}' AND state='uncertain'"
    wait(lambda: sql(f"SELECT count(*) FROM payment_jobs WHERE {where} AND checks>0 AND lease_until IS NULL;") == '1', operation + ' asked about')
    sql(f"UPDATE payment_jobs SET unclear_since=now()-interval '2 minutes',available_at=now() WHERE {where};")


def unheard(ids):
    """Stripe's answers get lost: the core asks, Stripe's own records answer, and nothing is charged or refunded twice."""
    activate({'stripe-card'}, 'authorize')
    o, h, attempt = purchase()
    state_of(attempt, h, 'ready')
    pi = stripe_intent(attempt)
    stripe_fixture.settle(pi)
    deliver('payment_intent.amount_capturable_updated', public(pi), ids['account'])
    total = state_of(attempt, h, 'authorized')['amountMinor']
    path = f"/v1/payment_intents/{pi['id']}/capture"

    def ask(operation, **body):
        call(f'/api/payments/{attempt}/{operation}', {'approve': True, **body}, {**ah, 'Idempotency-Key': uuid.uuid4().hex})

    state.behavior['lose:' + path] = True
    ask('capture', amountMinor=500, finalCapture=False)
    assert state_of(attempt, h, 'partially_captured')['capturedMinor'] == 500
    assert len(sent(path)) == 1 and pi['amount_received'] == 500
    state.behavior['swallow:' + path] = True
    ask('capture', amountMinor=total - 500, finalCapture=True)
    asked_later(attempt, 'capture')
    state_of(attempt, h, 'captured')
    first, second, again = sent(path)
    assert second == again != first and pi['amount_received'] == total
    print('PASS Lost capture answers: Stripe is asked with the same payment, a part it has is booked once, a part it never got is sent again with its key')

    one = {'captureId': pi['_charge'] + '.1'}
    made = lambda: [r['amount'] for r in state.refunds.values() if r['payment_intent'] == pi['id']]
    before = len(sent('/v1/refunds'))
    state.behavior['lose:/v1/refunds'] = True
    ask('refund', amountMinor=100, **one)
    assert state_of(attempt, h, 'partially_refunded')['refundedMinor'] == 100 and made() == [100] and len(sent('/v1/refunds')) == before + 1
    state.behavior['swallow:/v1/refunds'] = True
    ask('refund', amountMinor=200, **one)
    asked_later(attempt, 'refund')
    wait(lambda: payment(attempt, h)['refundedMinor'] == 300, 'the second refund')
    assert made() == [100, 200] and len(sent('/v1/refunds')) == before + 3
    activate({'stripe-card'}, 'capture')
    print('PASS Lost refund answers: a refund Stripe lists is booked once, one it does not list is made once')


def unheard_creation(create, credential):
    """A charge without the buyer whose creation nobody heard: Stripe's list of payments answers for it."""
    def new(prefix):
        token = f'{prefix}_{uuid.uuid4().hex[:8]}'
        given = {**credential, 'token': token, 'tokenDigest': 'sha256:' + hashlib.sha256(token.encode()).hexdigest()}
        return {**create, 'attemptId': 'agent-' + uuid.uuid4().hex[:10], 'requestKey': 'lost-' + uuid.uuid4().hex[:8], 'input': {'delegatedCredential': given}}

    def question(body, age=5):
        effect = {'operation': 'create', 'requestKey': body['requestKey'], 'ageSeconds': age}
        return {**body, 'operation': 'reconcile', 'requestKey': 'ask-' + uuid.uuid4().hex[:8], 'input': {**body['input'], 'effect': effect}}

    lost = new('spt_fixture')
    state.behavior['lose:/v1/payment_intents'] = True
    rpc('payments/execute', lost, expected=502)
    # Other payments are newer than the one that is looked for, and Stripe lists them page by page.
    rpc('payments/execute', new('spt_fixture'))
    state.behavior['page'] = 1
    found = rpc('payments/execute', question(lost))
    mine = [pi for pi in state.intents.values() if pi['metadata'].get('veyndo_attempt') == lost['attemptId']]
    assert len(mine) == 1 and found['status'] == 'captured' and found['reference'] == mine[0]['id'] and found['delegatedCredential']['consumed'], found
    assert rpc('payments/execute', question(lost))['reference'] == mine[0]['id'], 'the service knows the payment now'
    declined = new('spt_declined')
    state.behavior['swallow:/v1/payment_intents'] = True
    rpc('payments/execute', declined, expected=502)
    unknown = rpc('payments/execute', question(declined))
    assert unknown['effect'] == {'requestKey': declined['requestKey'], 'state': 'none'} and unknown['reference'] == 'unissued:' + declined['attemptId'], unknown
    assert question(declined, 3600) and rpc('payments/execute', question(lost, 3600))['status'] == 'captured'
    state.behavior.pop('page')
    print('PASS Lost creation answers: a charge without the buyer is found by its attempt in the payments of that time, or reported as never made')


def merchant_contracts(body, ids, pi):
    stripe_fixture.dispute(state, pi['id'])
    sync = rpc('payments/execute', {**body, 'operation': 'dispute_sync', 'requestKey': 'dsync-' + uuid.uuid4().hex[:8], 'input': {}})
    d = sync['disputes'][0]
    assert d['status'] == 'needs_response' and d['fundsWithdrawnMinor'] == d['amountMinor'] and d['fees'][0]['amountMinor'] == 1500
    submitted = rpc('payments/execute', {**body, 'operation': 'dispute_evidence', 'requestKey': 'dev-' + uuid.uuid4().hex[:8], 'input': {'disputeId': d['id'], 'submit': True, 'evidence': {'productDescription': 'Notebook', 'customerCommunication': 'Synthetic mail'}}})
    assert submitted['dispute']['status'] == 'under_review' and submitted['dispute']['evidenceSubmittedAt']
    rpc('payments/execute', {**body, 'operation': 'dispute_evidence', 'requestKey': 'dev2-' + uuid.uuid4().hex[:8], 'input': {'disputeId': d['id'], 'submit': True, 'evidence': {}}}, expected=409)
    account = {'apiVersion': '1', 'provider': 'stripe', 'adapterVersion': VERSION, 'tenant': 'workshop', 'channel': 'default', 'environment': 'contract-fixture', 'accountRef': ids['accountRef'], 'requestKey': uuid.uuid4().hex, 'input': {}}
    assert rpc('payments/account', {**account, 'operation': 'balances'})['balances'][0] == {'currency': 'EUR', 'currencyScale': 2, 'availableMinor': 120000, 'pendingMinor': 3400, 'reservedMinor': 0}
    assert rpc('payments/account', {**account, 'operation': 'payouts'})['payouts'][0]['status'] == 'paid'
    detail = rpc('payments/account', {**account, 'operation': 'payout', 'input': {'payoutId': 'po_fixture1'}})
    assert detail['transactions'][0]['attemptId'] and detail['transactions'][0]['netMinor'] == 1895
    reader = rpc('terminal', {**account, 'operation': 'register_reader', 'input': {'registrationCode': 'simulated-wpe', 'label': 'Front desk', 'location': 'tml_fixture'}})['reader']
    assert rpc('terminal', {**account, 'operation': 'list_readers'})['readers'] == [reader]
    rpc('terminal', {**account, 'operation': 'register_reader', 'tenant': 'atelier', 'input': {'registrationCode': 'x', 'location': 'tml_fixture'}}, expected=400)
    print('PASS Merchant contracts: dispute sync and evidence submission, balances, payouts with attempt attribution, Terminal reader registration')


def delegated(body, ids):
    attempt = 'agent-' + uuid.uuid4().hex[:10]
    spt = 'spt_fixture_' + uuid.uuid4().hex[:8]
    credential = {'credentialId': 'dcr_fixture', 'kind': 'shared_payment_token', 'scheme': 'stripe', 'token': spt, 'tokenDigest': 'sha256:' + hashlib.sha256(spt.encode()).hexdigest(),
                  'constraints': {'seller': 'workshop', 'sellerAccountRef': ids['accountRef'], 'maxAmountMinor': body['amountMinor'], 'currency': body['currency'], 'expiresAt': int(time.time()) + 600}}
    create = {**body, 'attemptId': attempt, 'reference': None, 'operation': 'create', 'requestKey': 'spt-' + uuid.uuid4().hex[:8], 'input': {'delegatedCredential': credential}}
    v = rpc('payments/execute', create)
    assert v['status'] == 'captured' and v['delegatedCredential'] == {'credentialId': 'dcr_fixture', 'tokenDigest': credential['tokenDigest'], 'consumed': True, 'providerRef': v['reference']}
    sent = next(c for c in state.calls if c['params'].get('metadata[veyndo_attempt]') == attempt)
    assert sent['params']['payment_method_data[shared_payment_granted_token]'] == spt and 'setup_future_usage' not in sent['params']
    assert spt not in sql(f"SELECT data::text FROM connector_stripe_intents WHERE tenant='workshop' AND attempt_id='{attempt}';")
    declined = 'spt_declined_' + uuid.uuid4().hex[:6]
    refused = rpc('payments/execute', {**create, 'attemptId': 'agent-' + uuid.uuid4().hex[:10], 'input': {'delegatedCredential': {**credential, 'token': declined, 'tokenDigest': 'sha256:' + hashlib.sha256(declined.encode()).hexdigest()}}})
    refusal = lambda v: (v['status'], v['confirmed'], v['delegatedCredential']['consumed'], v['delegatedCredential']['refusal'])
    assert refusal(refused) == ('cancelled', True, False, 'credential_declined'), refused
    assert state.intents[refused['reference']]['status'] == 'canceled', 'nothing can charge the refused payment later'
    # The notice about it changes nothing: asked again, the payment says the same.
    again = rpc('payments/execute', {**create, 'attemptId': refused['attemptId'], 'operation': 'reconcile', 'requestKey': 'again-' + uuid.uuid4().hex[:8], 'input': {}})
    assert refusal(again) == refusal(refused), again
    before = len(state.intents)
    for change, reason in (({'maxAmountMinor': body['amountMinor'] - 1}, 'credential_amount_exceeded'), ({'expiresAt': 1}, 'credential_expired'),
                           ({'currency': 'USD'}, 'credential_currency_mismatch'), ({'seller': 'atelier'}, 'credential_seller_mismatch')):
        short = {**credential, 'constraints': {**credential['constraints'], **change}}
        v = rpc('payments/execute', {**create, 'attemptId': 'agent-' + uuid.uuid4().hex[:10], 'input': {'delegatedCredential': short}})
        assert refusal(v) == ('cancelled', True, False, reason) and v['reference'].startswith('unissued:'), v
    assert len(state.intents) == before, 'a credential that does not reach never gets to Stripe'
    # The method that offers everything the account has takes the credential as well.
    any_method = 'spt_fixture_' + uuid.uuid4().hex[:8]
    given = {**credential, 'token': any_method, 'tokenDigest': 'sha256:' + hashlib.sha256(any_method.encode()).hexdigest()}
    v = rpc('payments/execute', {**create, 'method': 'checkout', 'attemptId': 'agent-' + uuid.uuid4().hex[:10], 'input': {'delegatedCredential': given}})
    assert v['status'] == 'captured' and v['delegatedCredential']['consumed'], v
    rpc('payments/execute', {**create, 'attemptId': 'agent-' + uuid.uuid4().hex[:10], 'input': {'delegatedCredential': {**credential, 'tokenDigest': 'sha256:' + '0' * 64}}}, expected=400)
    unheard_creation(create, credential)
    print('PASS Shared Payment Tokens: confirmed once with exact echo, token never stored; a refused credential cancels the payment and names its reason, a forged one is invalid')


def address():
    return {'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1', 'postalCode': '12345', 'city': 'Test', 'country': 'DE'}


def declared(ids):
    """What the package declares works from the shop: the bank's dispute, the account's payouts and an agent's token."""
    _, h, attempt = purchase()
    state_of(attempt, h, 'ready')
    pi = stripe_intent(attempt)
    stripe_fixture.settle(pi)
    deliver('payment_intent.succeeded', public(pi), ids['account'])
    state_of(attempt, h, 'captured')
    dispute = stripe_fixture.dispute(state, pi['id'])
    deliver('charge.dispute.created', dispute, ids['account'])
    listed = wait(lambda: call('/api/payments/disputes?attemptId=' + attempt, h=ah)['disputes'], 'the dispute in the shop')
    assert len(listed) == 1 and listed[0]['status'] == 'needs_response' and listed[0]['canRespond'], listed
    where = '/api/payments/disputes/' + listed[0]['id']
    evidence = {**call(where, h=ah)['suggestedEvidence'], 'customerCommunication': 'Synthetic mail'}
    revision = call(where + '/evidence', {'revision': 0, 'evidence': evidence}, ah, 'PUT')['evidenceRevision']
    call(where + '/submit', {'approve': True, 'requestKey': uuid.uuid4().hex, 'revision': revision}, ah)
    wait(lambda: call(where, h=ah)['status'] == 'under_review', 'the submitted evidence')
    assert dispute['status'] == 'under_review' and 'Synthetic mail' in dispute['evidence']['evidence[uncategorized_text]'], dispute
    balances = next(a for a in call('/api/payments/balances', h=ah)['accounts'] if a['account']['provider'] == 'stripe')
    assert balances['balances'][0]['availableMinor'] == 120000, balances
    assert [p['id'] for p in call('/api/payments/payouts?provider=stripe&channel=default', h=ah)['payouts']] == ['po_fixture1']
    paid = call('/api/payments/payouts/po_fixture1?provider=stripe&channel=default', h=ah)
    assert paid['totals']['netMinor'] == 1895 and paid['transactions'][0]['orderNumber'], paid
    print('PASS Declared for the shop: a dispute notice opens the dispute and its evidence reaches Stripe; balances, payouts and the orders behind them are read')


def agent_order(token):
    shop = {'x-tenant': 'workshop'}
    s = call('/store-api/acp/checkout_sessions', {'line_items': [{'id': 'notebook', 'quantity': 1}], 'currency': 'eur',
             'buyer': {'email': 'agent-buyer@example.test', 'first_name': 'Agent', 'last_name': 'Buyer'},
             'fulfillment_details': {'name': 'Agent Buyer', 'address': {'name': 'Agent Buyer', 'line_one': 'Fixture Street 1', 'city': 'Berlin', 'state': 'BE', 'country': 'DE', 'postal_code': '10115'}}}, shop, expected=201)
    done = call(f"/store-api/acp/checkout_sessions/{s['id']}/complete", {'payment_data': {'token': token, 'provider': 'stripe'}},
                {**shop, 'Idempotency-Key': uuid.uuid4().hex, 'API-Version': '2026-04-17'})
    order = done['order']['id']
    ended = lambda: sql(f"SELECT state FROM payment_attempts WHERE tenant='workshop' AND order_id='{order}' AND state IN ('captured','cancelled');")
    result = wait(ended, 'the payment of the agent')
    return result, sql(f"SELECT state||'|'||coalesce(refusal,'') FROM agent_payments WHERE tenant='workshop' AND order_id='{order}';")


def agent_purchase():
    assert 'veyndo.stripe.card' in call('/.well-known/ucp', h={'x-tenant': 'workshop'})['ucp']['payment_handlers']
    assert agent_order('spt_fixture_' + uuid.uuid4().hex[:8]) == ('captured', 'consumed|')
    assert agent_order('spt_declined_' + uuid.uuid4().hex[:8]) == ('cancelled', 'refused|credential_declined')
    print('PASS Agent purchase: a Shared Payment Token pays the order through Stripe, and a declined one cancels the payment with its reason')


def at_the_till(ids):
    """A card sale of a register: the reader is paired with its code alone and the sale is collected on it."""
    channel = {'name': {'en-GB': 'Stripe register'}, 'kind': 'pos', 'active': True, 'locales': ['en-GB'], 'productIds': [],
               'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {}}}
    call('/api/automation/channels/stripe_pos', {'revision': 0, 'data': channel}, ah, 'PUT')
    start = {'operation': 'start', 'channel': 'stripe_pos', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True}
    pending = call('/api/payment-providers/stripe/onboarding', start, ah)
    _, head = http(pending['onboardingUrl'], expected=303, raw=True)
    http(head['Location'])
    ready = call('/api/payment-providers/stripe/onboarding', {**start, 'operation': 'status', 'requestKey': uuid.uuid4().hex}, ah)
    assert ready['ready'] and 'terminal' in ready['methods'], ready
    account = list(state.accounts)[-1]
    activate({'stripe-terminal'})
    assert not any(m['id'] == 'stripe-terminal' for m in call('/store-api/checkout/options', h={'x-tenant': 'workshop'})['payments'])
    pos = lambda op, body=None, expected=200: call('/api/pos/stripe_pos/' + op, body or {}, ah, expected=expected)
    pair = lambda: {'registrationCode': 'simulated-wpe', 'label': 'Front desk', 'requestKey': uuid.uuid4().hex}
    for places in ([], ['tml_one', 'tml_two']):
        state.locations[account] = places
        pos('reader_register', pair(), expected=502)
    state.locations[account] = ['tml_one']
    reader = pos('reader_register', pair())
    assert next(r for r in state.readers.values() if r['_account'] == account)['location'] == 'tml_one'
    cart = pos('create')['cart']
    cart = pos('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': [{'id': 'mug', 'quantity': 1}]})
    cart = pos('select', {'cartToken': cart['token'], 'revision': cart['revision'], 'checkout': {**cart['checkout'], 'paymentMethodId': 'stripe-terminal', 'customerEmail': 'till@example.test', 'billingAddress': address()}})
    order = pos('complete', {'cartToken': cart['token'], 'revision': cart['revision'], 'requestKey': uuid.uuid4().hex, 'totalMinor': cart['price']['totalMinor']})
    attempt = order['payment']['attemptId']
    pi = stripe_intent(attempt)
    assert pi['payment_method_types'] == ['card_present'] and pi['_account'] == account
    at = lambda wanted: wait(lambda: sql(f"SELECT state FROM payment_attempts WHERE tenant='workshop' AND id='{attempt}' AND state='{wanted}';"), 'the sale ' + wanted)
    at('ready')
    pos('terminal_collect', {'cartToken': cart['token'], 'readerId': reader['id'], 'requestKey': uuid.uuid4().hex})
    wait(lambda: any(c['path'].endswith('/process_payment_intent') and c['params'].get('payment_intent') == pi['id'] for c in state.calls), 'the reader')
    stripe_fixture.settle(pi)
    deliver('terminal.reader.action_succeeded', {'object': 'terminal.reader', 'action': {'process_payment_intent': {'payment_intent': pi['id']}}}, account)
    at('captured')
    # The buyer left with the goods: nothing waits for a parcel once the card was charged.
    taken = wait(lambda: sql(f"SELECT o.data->>'state' FROM orders o JOIN payment_attempts p ON p.tenant=o.tenant AND p.order_id=o.id WHERE p.tenant='workshop' AND p.id='{attempt}' AND o.data->>'state'='completed';"), 'the completed sale')
    assert taken == 'completed'
    pos('reader_remove', {'readerId': reader['id'], 'requestKey': uuid.uuid4().hex})
    ended = call('/api/payment-providers/stripe/onboarding', {**start, 'operation': 'disconnect', 'requestKey': uuid.uuid4().hex}, ah)
    assert not ended['ready'], ended
    print('PASS Card at the till: a reader is paired with its code where the account has one location, and collects a sale that Stripe confirms')


started = kernel_ledger.started()
try:
    server = serve(core_env, core, core_log)
    # The shop is shared with other suites. Their provider accounts wait, so only Stripe decides here.
    waiting = sql("UPDATE payment_provider_accounts SET ready=false WHERE tenant='workshop' AND app<>'stripe' AND ready RETURNING app||'/'||channel;").splitlines()
    waiting = [row for row in waiting if '/' in row]
    connectors = subprocess.Popen([str(ROOT / 'target/debug/connectors')], cwd=ROOT, env=connector_env, stdout=connector_log, stderr=connector_log)
    def healthy():
        if connectors.poll() is not None:
            raise RuntimeError('Connector service exited; see artifacts/stripe/connectors.log')
        try:
            return http(conn + '/health').get('status') == 'healthy'
        except (OSError, AssertionError):
            return False
    wait(healthy, 'connector service')
    assert sql("SELECT count(*) FROM commerce_migrations WHERE version='connectors/0004-stripe-payments';") == '1'
    assert sql("SELECT bool_and(relrowsecurity AND relforcerowsecurity) FROM pg_class WHERE relname LIKE 'connector_stripe_%' AND relkind='r';") == 't'
    call('/api/apps', {'builtIn': 'stripe'}, ah)
    methods = call('/api/merchant/commerce', h=ah)['data']['payments']
    assert all(not m['active'] for m in methods if m['id'].startswith('stripe-')) and {'stripe-card', 'stripe-sepa-debit', 'stripe-bank-transfer'} <= {m['id'] for m in methods}
    call('/api/payment-providers/stripe/onboarding', {'operation': 'status', 'channel': 'default', 'requestKey': uuid.uuid4().hex}, ah, expected=502)
    ids = {}
    onboard(ids)
    activate({'stripe-card'})
    attempt, h, pi, v = checkout_capture(ids)
    body = refunds(attempt, h, pi, v, ids)
    negative_controls(body, ids, pi)
    authorization(ids)
    unheard(ids)
    merchant_contracts(body, ids, pi)
    delegated(body, ids)
    declared(ids)
    agent_purchase()
    at_the_till(ids)
    gone = call('/api/payment-providers/stripe/onboarding', {'operation': 'disconnect', 'channel': 'default', 'requestKey': uuid.uuid4().hex, 'approve': True}, ah)
    assert not gone['ready'] and not any(m['id'] == 'stripe-card' for m in call('/store-api/checkout/options', h={'x-tenant': 'workshop'})['payments'])
    pays_out(False)
    refund_after = {**body, 'operation': 'refund', 'requestKey': 'post-disconnect-' + uuid.uuid4().hex[:6], 'input': {'amountMinor': 10}}
    assert rpc('payments/execute', refund_after)['status'] == 'refunded', 'old payments stay refundable after disconnect'
    print('PASS Disconnect hides Stripe methods from checkout while earlier payments stay refundable')
    kernel_ledger.report('workshop', started, 'Stripe')
finally:
    if waiting:
        names = ','.join(f"'{row}'" for row in waiting)
        sql(f"UPDATE payment_provider_accounts SET ready=true WHERE tenant='workshop' AND app||'/'||channel IN ({names});")
    if connectors:
        stop(connectors)
    if server:
        stop(server)
    fixture.shutdown()
    core_log.close()
    connector_log.close()
