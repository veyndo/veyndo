#!/usr/bin/env python3
"""Agent payments through real HTTP/PostgreSQL and the neutral contract-fixture provider: an ACP purchase with a
Shared Payment Token, an AP2-mandated UCP purchase, a Visa TAP-signed agent, and merchant policy refusals.

Synthetic keys and tokens only; the fixture provider moves no money."""
from testing.app_approval import consent
from testing.database import psql
from testing import delegated_provider, digital_download
from testing.runtime import await_ready, free_port
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey
from cryptography.hazmat.primitives import serialization
import base64, hashlib, json, os, pathlib, subprocess, threading, time, urllib.error, urllib.parse, urllib.request, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = pathlib.Path(__file__).resolve().parents[1]
APP = 'agent_payments_fixture'
METHOD = 'agent-payments-fixture-wallet'
calls, behavior = [], {}
secret = 'synthetic-agent-provider-credential-' + 'a' * 16


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        assert self.headers['Authorization'] == 'Bearer ' + secret
        b = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        calls.append(b)
        if self.path == '/v1/onboarding':
            v = {**{k: b[k] for k in ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'channel', 'environment']},
                 'accountRef': 'merchant-' + b['tenant'], 'ready': True, 'status': 'ready', 'methods': ['wallet'],
                 'capabilities': ['capture', 'authorize', 'void', 'refund', 'delegated_credential']}
        else:
            v = {**{k: b[k] for k in ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'attemptId', 'orderId', 'environment',
                                      'accountRef', 'amountMinor', 'currency']},
                 'reference': b.get('reference') or 'REF-' + b['attemptId'], 'status': 'ready', 'confirmed': True}
            if not delegated_provider.respond(b, v, behavior):
                if b['operation'] in ('cancel', 'void'):
                    v.update(status='cancelled')
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(json.dumps(v).encode())


fixture = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
threading.Thread(target=fixture.serve_forever, daemon=True).start()
PORT = free_port()
base = f'http://127.0.0.1:{PORT}'
cfg = {'url': f'http://127.0.0.1:{fixture.server_address[1]}', 'token': secret, 'environment': 'contract-fixture',
       'approvalOrigins': ['https://provider.example.test']}
env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{PORT}', 'PAYMENT_SERVICES': json.dumps({APP: {'1.0.0': cfg}}),
       'PAYPAL_ACCOUNTS': '{}', 'PAYPAL_SANDBOX_ACCOUNTS': '{}'}
ah = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN'], 'x-tenant': 'workshop'}
shop = {'x-tenant': 'workshop'}


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b'=').decode()


def call(path, body=None, h=None, method=None, expected=200):
    if path == '/api/apps' and isinstance(body, dict) and 'manifest' in body:
        body = consent(body)
    req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json', **(h or {})},
                                 method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            v, code = json.load(r), r.status
    except urllib.error.HTTPError as e:
        code, v = e.code, json.load(e)
    assert code == expected, (path, code, v, expected)
    return v


def sql(statement):
    return subprocess.check_output(psql(os.getenv('DB_CONTAINER', 'rust-ai-commerce-postgres-1'), 'commerce', os.environ['TEST_DATABASE'],
                                        '-At', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True).strip()


def detail(v):
    return v.get('message') or json.dumps(v)


# ---------- keys -------------------------------------------------------------------------------
agent_key = Ed25519PrivateKey.from_private_bytes(bytes([11]) * 32)
platform_key = Ed25519PrivateKey.from_private_bytes(bytes([12]) * 32)
holder_key = Ed25519PrivateKey.from_private_bytes(bytes([13]) * 32)


def jwk(key, kid=''):
    raw = key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
    out = {'kty': 'OKP', 'crv': 'Ed25519', 'x': b64(raw)}
    if kid:
        out['kid'] = kid
    return out


def tap(path, nonce=None, created=None, window=300, key=agent_key, keyid='tap-agent-1'):
    created = created or int(time.time()) - 5
    nonce = nonce or uuid.uuid4().hex
    params = (f'("@authority" "@path");created={created};expires={created + window};keyid="{keyid}";'
              f'alg="Ed25519";nonce="{nonce}";tag="agent-payer-auth"')
    base_string = f'"@authority": 127.0.0.1:{PORT}\n"@path": {path}\n"@signature-params": {params}'
    signature = base64.b64encode(key.sign(base_string.encode())).decode()
    return {'Signature-Input': f'sig2={params}', 'Signature': f'sig2=:{signature}:'}


def jwt(key, header, payload):
    h, p = b64(json.dumps(header).encode()), b64(json.dumps(payload).encode())
    return f'{h}.{p}.{b64(key.sign(f"{h}.{p}".encode()))}'


def checkout_mandate(checkout, aud='workshop', exp=None, jti=None):
    disclosure = b64(json.dumps([uuid.uuid4().hex, 'checkout', checkout]).encode())
    digest = b64(hashlib.sha256(disclosure.encode()).digest())
    issued = jwt(platform_key, {'alg': 'EdDSA', 'kid': 'ap2-platform-1', 'typ': 'vc+sd-jwt'},
                 {'iss': 'https://platform.example.test', 'exp': exp or int(time.time()) + 600, 'jti': jti or uuid.uuid4().hex,
                  '_sd': [digest], '_sd_alg': 'sha-256', 'cnf': {'jwk': jwk(holder_key)}})
    presented = f'{issued}~{disclosure}~'
    kb = jwt(holder_key, {'alg': 'EdDSA', 'typ': 'kb+jwt'},
             {'iat': int(time.time()), 'aud': aud, 'nonce': checkout['id'], 'sd_hash': b64(hashlib.sha256(presented.encode()).digest())})
    return presented + kb


def payment_mandate(amount, payee='workshop', currency='EUR'):
    return jwt(platform_key, {'alg': 'EdDSA', 'kid': 'ap2-platform-1'},
               {'exp': int(time.time()) + 600, 'payment': {'payee': payee, 'amount': amount, 'currency': currency}})


ADDRESS = {'name': 'Agent Buyer', 'line_one': 'Fixture Street 1', 'city': 'Berlin', 'state': 'BE', 'country': 'DE', 'postal_code': '10115'}
NATIVE_ADDRESS = {'name': 'Agent Buyer', 'street': 'Fixture Street 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}


def shown_total(checkout):
    return next(t['amount'] for t in checkout['totals'] if t['type'] == 'total')


def charged(order_id):
    """What the provider was asked to collect for an order, once it did."""
    wait_payment(order_id, 'captured')
    return int(next(c for c in calls if c.get('orderId') == order_id and c['operation'] == 'create')['amountMinor'])


def download():
    """A new article that nobody ships: 119.00 with 19 % in Germany, 120.00 with 20 % in Austria."""
    sku = str(uuid.uuid4())
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': 'AP2-' + sku[:8], 'options': {}, 'categoryIds': []},
        'commerce': {'price': 119, 'taxRate': 19, 'stock': 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 1,
                     'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {'digital': True}, 'translations': {'en': {'name': 'A download', 'description': 'A download'}}}, ah)
    digital_download.publish(base, ah, sku, 'A text to read')
    return sku


def acp_session(items=None):
    s = call('/store-api/acp/checkout_sessions', {'line_items': items or [{'id': 'notebook', 'quantity': 1}], 'currency': 'eur',
             'buyer': {'email': 'agent-buyer@example.test', 'first_name': 'Agent', 'last_name': 'Buyer'},
             'fulfillment_details': {'name': 'Agent Buyer', 'address': ADDRESS}}, shop, expected=201)
    assert s['status'] == 'ready_for_payment', s
    total = shown_total(s)
    assert total > 0 and s['currency'] == 'eur' and s['line_items'][0]['item']['id'] == 'notebook'
    return s, total


def acp_complete(s, token, signed=True, expected=200, allowance=None, billing=None):
    path = f'/store-api/acp/checkout_sessions/{s["id"]}/complete'
    headers = {**shop, 'Idempotency-Key': uuid.uuid4().hex, 'API-Version': '2026-04-17', **(tap(path) if signed else {})}
    payment = {'token': token, 'provider': 'stripe'}
    if allowance:
        payment['allowance'] = allowance
    if billing:
        payment['billing_address'] = billing
    return call(path, {'payment_data': payment}, headers, expected=expected)


def wait_payment(order_id, state):
    for _ in range(100):
        rows = sql(f"SELECT a.state FROM payment_attempts a WHERE a.tenant='workshop' AND a.order_id='{order_id}'")
        if rows == state:
            return
        time.sleep(.15)
    raise AssertionError((order_id, state, rows))


def policy(agent, revision=0, **fields):
    body = {'revision': revision, 'allowed': True, 'maxOrderMinor': None, 'maxDayMinor': None, 'mandateRequired': False,
            'approvalThresholdMinor': None, 'blockedCategories': [], **fields}
    return call(f'/api/agent-payments/policies/{urllib.parse.quote(agent, safe="")}', body, ah, 'PUT')['revision']


log = open(ROOT / 'artifacts/agent-payments.log', 'w') if (ROOT / 'artifacts').exists() else open(os.devnull, 'w')
p = None
try:
    p = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=env, stdout=log, stderr=log)
    await_ready(p, lambda: call('/health'), 'see artifacts/agent-payments.log')
    m = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    m['id'] = APP
    for action in m.get('actions', []):
        action.pop('paymentContract', None)
    call('/api/apps', {'manifest': m}, ah)
    call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE',
                                                       'requestKey': uuid.uuid4().hex, 'approve': True}, ah)
    config = call('/api/merchant/commerce', h=ah)
    method = next(x for x in config['data']['payments'] if x['id'] == METHOD)
    method['active'] = True
    call('/api/merchant/commerce', {'data': config['data'], 'revision': config['revision']}, ah, 'PUT')
    profile = call('/.well-known/ucp', h=shop)
    handler = f'veyndo.{APP}.wallet'
    assert handler in profile['ucp']['payment_handlers'], profile['ucp']['payment_handlers']
    assert profile['ucp']['payment_handlers'][handler]['config']['credential_kinds'] == ['shared_payment_token', 'ap2_payment_mandate']
    assert 'dev.ucp.common.payment.ap2_mandate' in profile['ucp']['capabilities'] and profile['keys'][0]['crv'] == 'Ed25519'
    print('PASS UCP profile advertises one payment handler per connected credential-capable method, the AP2 extension and the shop key')

    # ---------- ACP purchase with a Shared Payment Token, TAP-signed ------------------------------
    agent = {'scheme': 'visa_tap', 'keyId': 'tap-agent-1', 'name': 'Fixture shopping agent', 'jwk': jwk(agent_key), 'active': True, 'revision': 0}
    call('/api/agent-payments/agents', agent, ah, 'PUT')
    call('/api/agent-payments/agents', {**agent, 'jwk': {**jwk(agent_key), 'd': 'secret'}}, ah, 'PUT', expected=400)
    s, total = acp_session()
    token = 'spt_ok_' + uuid.uuid4().hex
    done = acp_complete(s, token)
    assert done['status'] == 'completed' and done['order']['id'], done
    order = done['order']['id']
    wait_payment(order, 'captured')
    create = next(c for c in calls if c.get('orderId') == order and c['operation'] == 'create')
    credential = create['input']['delegatedCredential']
    assert credential['token'] == token and credential['kind'] == 'shared_payment_token'
    assert credential['constraints']['seller'] == 'workshop' and credential['constraints']['maxAmountMinor'] == total
    assert credential['agent']['agentId'] == 'visa_tap:tap-agent-1' and credential['agent']['verified']
    row = sql(f"SELECT state||'|'||agent||'|'||protocol||'|'||provider_ref FROM agent_payments WHERE tenant='workshop' AND order_id='{order}'")
    assert row.startswith('consumed|visa_tap:tap-agent-1|acp|PI-'), row
    assert sql(f"SELECT provider_context->'delegatedCredential' ? 'token' FROM payment_attempts WHERE tenant='workshop' AND order_id='{order}'") == 'f'
    assert token not in sql(f"SELECT provider_context::text FROM payment_attempts WHERE tenant='workshop' AND order_id='{order}'")
    again = call(f'/store-api/acp/checkout_sessions/{s["id"]}', h=shop)
    assert again['status'] == 'completed' and again['order']['id'] == order
    print('PASS ACP purchase: Shared Payment Token reaches the provider once, exact echo settles the native ledger, token erased')

    # ---------- ACP: the address of the card is that of the invoice, not where the goods go ---------
    hamburg = {**ADDRESS, 'line_one': 'Card Street 2', 'city': 'Hamburg', 'postal_code': '20095', 'state': 'HH'}
    vienna = {**ADDRESS, 'line_one': 'Kartenring 2', 'city': 'Wien', 'postal_code': '1010', 'state': '', 'country': 'AT'}
    places = lambda order: [(order[key] or {}).get('city') for key in ('shippingAddress', 'billingAddress')]
    ordered = lambda paid: call('/api/merchant/orders/' + paid['order']['id'], h=ah)
    for card in (hamburg, vienna):
        s, total = acp_session()
        paid = acp_complete(s, 'spt_ok_' + uuid.uuid4().hex, billing=card)
        order = ordered(paid)
        assert places(order) == ['Berlin', card['city']] and order['cart']['checkout']['country'] == 'DE', places(order)
        assert charged(order['id']) == total == shown_total(paid), (total, paid['totals'])
    # Goods that are shipped need the address of the session: that of the card does not stand in for it. Who collects them needs none.
    waiting = {option: call('/store-api/acp/checkout_sessions', {'line_items': [{'id': 'notebook', 'quantity': 1}], 'fulfillment_option_id': option,
                                                                'buyer': {'email': 'agent-buyer@example.test'}}, shop, expected=201) for option in ('standard', 'pickup')}
    refused = acp_complete(waiting['standard'], 'spt_ok_' + uuid.uuid4().hex, billing=hamburg, expected=400)
    assert waiting['standard']['status'] == 'not_ready_for_payment' and refused['message'] == 'Delivery address required', refused
    ready = call('/store-api/acp/checkout_sessions/' + waiting['standard']['id'], {'fulfillment_details': {'address': ADDRESS}}, shop)
    assert places(ordered(acp_complete(ready, 'spt_ok_' + uuid.uuid4().hex, billing=hamburg))) == ['Berlin', 'Hamburg'], ready
    assert places(ordered(acp_complete(waiting['pickup'], 'spt_ok_' + uuid.uuid4().hex, billing=hamburg))) == [None, 'Hamburg']
    # A download goes nowhere, so the card decides its tax. The token pays no more than the session showed when it came.
    for allowed in (None, {'max_amount': 11900, 'currency': 'eur', 'merchant_id': 'workshop', 'expires_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(time.time() + 600))}):
        s = call('/store-api/acp/checkout_sessions', {'line_items': [{'id': download(), 'quantity': 1}], 'buyer': {'email': 'agent-buyer@example.test'}}, shop, expected=201)
        assert s['status'] == 'ready_for_payment' and shown_total(s) == 11900, s
        refused = acp_complete(s, 'spt_ok_' + uuid.uuid4().hex, billing=vienna, allowance=allowed, expected=402)
        assert refused['code'] == 'credential_amount_exceeded', refused
        s = call('/store-api/acp/checkout_sessions/' + s['id'], h=shop)
        assert s['status'] == 'ready_for_payment' and shown_total(s) == 12000, s['totals']
        paid = acp_complete(s, 'spt_ok_' + uuid.uuid4().hex, billing=vienna, allowance=allowed and {**allowed, 'max_amount': 12000})
        assert places(ordered(paid)) == [None, 'Wien'] and charged(paid['order']['id']) == 12000, paid['totals']
    print('PASS ACP: the address of the card is that of the invoice; goods go where the session said, and a download costs no more than it showed')

    s2, _ = acp_session()
    refused = acp_complete(s2, token, expected=402)
    assert refused['code'] == 'credential_already_used', refused
    print('PASS a delegated credential is single use across purchases')

    s3, _ = acp_session()
    declined = acp_complete(s3, 'spt_declined_' + uuid.uuid4().hex)
    wait_payment(declined['order']['id'], 'cancelled')
    assert sql(f"SELECT state||'|'||refusal FROM agent_payments WHERE tenant='workshop' AND order_id='{declined['order']['id']}'") == 'refused|credential_declined'
    print('PASS a provider refusal cancels the attempt and records the refusal code as evidence')

    s4, _ = acp_session()
    behavior['dropEcho'] = True
    dropped = acp_complete(s4, 'spt_ok_' + uuid.uuid4().hex)
    time.sleep(1.5)
    behavior.clear()
    state = sql(f"SELECT state FROM payment_attempts WHERE tenant='workshop' AND order_id='{dropped['order']['id']}'")
    assert state != 'captured', state
    print('PASS a receipt without the exact credential echo never marks the order paid')

    # ---------- TAP negative controls ------------------------------------------------------------
    s5, _ = acp_session()
    path = f'/store-api/acp/checkout_sessions/{s5["id"]}/complete'
    signed = tap(path, nonce='fixed-nonce-1')
    body = {'payment_data': {'token': 'spt_ok_' + uuid.uuid4().hex}}
    wrong_path = tap('/store-api/acp/checkout_sessions/other/complete')
    assert call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **wrong_path}, expected=401)['code'] == 'agent_signature_invalid'
    expired = tap(path, created=int(time.time()) - 900)
    assert call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **expired}, expected=401)['code'] == 'agent_signature_expired'
    long = tap(path, window=3600)
    assert call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **long}, expected=401)['code'] == 'agent_signature_window_too_long'
    unknown = tap(path, key=platform_key, keyid='unregistered')
    assert call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **unknown}, expected=401)['code'] == 'agent_key_unknown'
    call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **signed})
    assert call(path, body, {**shop, 'Idempotency-Key': uuid.uuid4().hex, **signed}, expected=401)['code'] == 'agent_signature_replayed'
    print('PASS Visa TAP signatures: wrong path, expired, over-long window, unknown key and replayed nonce are refused')

    # ---------- merchant policy refusals -------------------------------------------------------
    rev = policy('*', maxOrderMinor=1)
    s6, _ = acp_session()
    assert acp_complete(s6, 'spt_ok_' + uuid.uuid4().hex, expected=403)['code'] == 'agent_order_limit_exceeded'
    rev = policy('*', rev, allowed=True)
    unverified = policy('unverified', allowed=False)
    s7, _ = acp_session()
    assert acp_complete(s7, 'spt_ok_' + uuid.uuid4().hex, signed=False, expected=403)['code'] == 'agent_not_allowed'
    acp_complete(s7, 'spt_ok_' + uuid.uuid4().hex)
    rev = policy('*', rev, mandateRequired=True)
    s8, _ = acp_session()
    assert acp_complete(s8, 'spt_ok_' + uuid.uuid4().hex, expected=403)['code'] == 'agent_mandate_required'
    category = sql("SELECT category_id FROM product_categories WHERE tenant='workshop' AND product_id='notebook' LIMIT 1")
    if category:
        rev = policy('*', rev, blockedCategories=[category])
        s9, _ = acp_session()
        assert acp_complete(s9, 'spt_ok_' + uuid.uuid4().hex, expected=403)['code'] == 'agent_category_blocked'
    rev = policy('*', rev)
    tap_rev = policy('visa_tap:tap-agent-1', maxDayMinor=1)
    s10, _ = acp_session()
    assert acp_complete(s10, 'spt_ok_' + uuid.uuid4().hex, expected=403)['code'] == 'agent_daily_limit_exceeded'
    tap_rev = policy('visa_tap:tap-agent-1', tap_rev, approvalThresholdMinor=1)
    s11, _ = acp_session()
    pending = acp_complete(s11, 'spt_ok_' + uuid.uuid4().hex, expected=409)
    assert pending['code'] == 'agent_approval_required', pending
    overview = call('/api/agent-payments', h=ah)
    approval = next(x for x in overview['approvals'] if x['state'] == 'pending')
    call(f'/api/agent-payments/approvals/{approval["id"]}', {'approve': True}, {**ah, 'x-tenant': 'atelier'}, expected=409)
    assert sql(f"SELECT state FROM agent_payment_approvals WHERE tenant='workshop' AND id='{approval['id']}'") == 'pending'
    call(f'/api/agent-payments/approvals/{approval["id"]}', {'approve': True}, ah)
    approved = acp_complete(s11, 'spt_ok_' + uuid.uuid4().hex)
    assert approved['status'] == 'completed'
    assert sql(f"SELECT state FROM agent_payment_approvals WHERE tenant='workshop' AND id='{approval['id']}'") == 'used'
    call(f'/api/agent-payments/policies/{urllib.parse.quote("visa_tap:tap-agent-1", safe="")}', {'revision': tap_rev}, ah, 'DELETE')
    call(f'/api/agent-payments/policies/unverified', {'revision': unverified}, ah, 'DELETE')
    print('PASS merchant policy: per-order, daily, unverified-agent, mandate, blocked-category refusals and the approval threshold with merchant approval')

    # ---------- AP2-mandated UCP purchase --------------------------------------------------------
    call('/api/agent-payments/agents', {'scheme': 'ap2_platform', 'keyId': 'ap2-platform-1', 'name': 'Fixture AP2 platform',
                                         'jwk': jwk(platform_key), 'active': True, 'revision': 0}, ah, 'PUT')
    ucp = {**shop, 'x-veyndo-ucp-ap2-version': '2026-08-25'}
    created = call('/ucp/v1/checkout-sessions', {'line_items': [{'item': {'id': 'notebook'}, 'quantity': 1}],
                                                 'buyer': {'email': 'ap2-buyer@example.test'}}, ucp)
    auth = created['ap2']['merchant_authorization']
    header, signature = auth.split('..')
    unsigned = {k: v for k, v in created.items() if k not in ('ap2', 'context_token')}

    def jcs(v):
        if isinstance(v, dict):
            return '{' + ','.join(json.dumps(k, ensure_ascii=False) + ':' + jcs(v[k]) for k in sorted(v, key=lambda k: k.encode('utf-16-be'))) + '}'
        if isinstance(v, list):
            return '[' + ','.join(jcs(x) for x in v) + ']'
        return json.dumps(v, ensure_ascii=False)
    shop_key = Ed25519PublicKey.from_public_bytes(base64.urlsafe_b64decode(profile['keys'][0]['x'] + '=='))
    shop_key.verify(base64.urlsafe_b64decode(signature + '=='), f'{header}.{b64(jcs(unsigned).encode())}'.encode())
    print('PASS UCP checkout responses carry a merchant authorization verifiable with the shop key over JCS')
    uh = {**ucp, 'sw-context-token': created['context_token']}
    total = next(t['amount'] for t in created['totals'] if t['type'] == 'total')
    embedded = {k: v for k, v in created.items() if k != 'context_token'}
    instrument = {'handler_id': handler, 'credential': {'type': 'ap2_payment_mandate', 'token': payment_mandate(total)},
                  'billing_address': NATIVE_ADDRESS}
    complete = f'/ucp/v1/checkout-sessions/{created["id"]}/complete'
    missing = call(complete, {'payment': {'instruments': [instrument]}}, {**uh, 'Idempotency-Key': uuid.uuid4().hex}, expected=409)
    assert 'mandate_required' in json.dumps(missing), missing
    altered = json.loads(json.dumps(embedded))
    next(t for t in altered['totals'] if t['type'] == 'total')['amount'] = total - 1
    bad = call(complete, {'ap2': {'checkout_mandate': checkout_mandate(altered)}, 'payment': {'instruments': [instrument]}},
               {**uh, 'Idempotency-Key': uuid.uuid4().hex}, expected=403)
    assert 'merchant_authorization_invalid' in json.dumps(bad) or 'mandate_scope_mismatch' in json.dumps(bad), bad
    other = call(complete, {'ap2': {'checkout_mandate': checkout_mandate(embedded, aud='atelier')}, 'payment': {'instruments': [instrument]}},
                 {**uh, 'Idempotency-Key': uuid.uuid4().hex}, expected=403)
    assert 'mandate_scope_mismatch' in json.dumps(other), other
    expired_mandate = call(complete, {'ap2': {'checkout_mandate': checkout_mandate(embedded, exp=int(time.time()) - 1)}, 'payment': {'instruments': [instrument]}},
                           {**uh, 'Idempotency-Key': uuid.uuid4().hex}, expected=403)
    assert 'mandate_expired' in json.dumps(expired_mandate), expired_mandate
    cheap = {**instrument, 'credential': {'type': 'ap2_payment_mandate', 'token': payment_mandate(total - 1)}}
    wrong_payment = call(complete, {'ap2': {'checkout_mandate': checkout_mandate(embedded)}, 'payment': {'instruments': [cheap]}},
                         {**uh, 'Idempotency-Key': uuid.uuid4().hex}, expected=403)
    assert 'mandate_scope_mismatch' in json.dumps(wrong_payment), wrong_payment
    mandate = checkout_mandate(embedded, jti='mandate-' + uuid.uuid4().hex)
    signed_path = tap(complete)
    result = call(complete, {'ap2': {'checkout_mandate': mandate}, 'payment': {'instruments': [instrument]}},
                  {**uh, 'Idempotency-Key': uuid.uuid4().hex, **signed_path})
    assert result['status'] == 'completed' and result['order']['id'], result
    ucp_order = result['order']['id']
    wait_payment(ucp_order, 'captured')
    create = next(c for c in calls if c.get('orderId') == ucp_order and c['operation'] == 'create')
    assert create['input']['delegatedCredential']['kind'] == 'ap2_payment_mandate'
    assert create['input']['delegatedCredential']['mandates']['checkoutMandateDigest'].startswith('sha256:')
    evidence = json.loads(sql(f"SELECT json_build_object('state',state,'mandate',mandate_id,'mandates',mandates,'agent',agent)::text FROM agent_payments WHERE tenant='workshop' AND order_id='{ucp_order}'"))
    assert evidence['state'] == 'consumed' and evidence['mandate'].startswith('mandate-') and evidence['agent'] == 'visa_tap:tap-agent-1'
    assert evidence['mandates']['signer'] == 'ap2-platform-1' and evidence['mandates']['paymentMandate'].startswith('sha256:')
    print('PASS AP2-mandated UCP purchase: altered amount, wrong seller, expired and underpaying mandates refused; the verified mandate is stored with the attempt')

    # A download goes nowhere, so the address of the card decides its tax. The agent pays no more than was agreed: it is
    # refused, reads the checkout with the new total and has that one approved. It pays less without being asked.
    def offered():
        """A checkout of one new download, with the headers and the completion of a card from a given country."""
        checkout = call('/ucp/v1/checkout-sessions', {'line_items': [{'item': {'id': download()}, 'quantity': 1}],
                                                      'buyer': {'email': 'ap2-buyer@example.test'}}, ucp)
        headers = {**ucp, 'sw-context-token': checkout.pop('context_token')}

        def pay(checkout, country, expected=200):
            card = {**instrument, 'credential': {'type': 'ap2_payment_mandate', 'token': payment_mandate(shown_total(checkout))},
                    'billing_address': {**NATIVE_ADDRESS, 'country': country}}
            return call(f'/ucp/v1/checkout-sessions/{checkout["id"]}/complete',
                        {'ap2': {'checkout_mandate': checkout_mandate(checkout)}, 'payment': {'instruments': [card]}},
                        {**headers, 'Idempotency-Key': uuid.uuid4().hex}, expected=expected)
        return checkout, headers, pay

    for card, total in (('AT', 12000), ('DE', 11900)):
        checkout, headers, pay = offered()
        exceeded = pay(checkout, 'AT', 402)
        assert 'credential_amount_exceeded' in json.dumps(exceeded), exceeded
        agreed = call(f'/ucp/v1/checkout-sessions/{checkout["id"]}', h=headers)
        assert (shown_total(checkout), shown_total(agreed)) == (11900, 12000), agreed['totals']
        assert charged(pay(agreed, card)['order']['id']) == total
    print('PASS a download is taxed by the address of the card, and the agent is asked again before it pays more than it agreed to')

    overview = call('/api/agent-payments', h=ah)
    assert any(x['orderId'] == ucp_order and x['mandates'] for x in overview['payments'])
    assert any(x['scheme'] == 'visa_tap' for x in overview['agents'])
    assert call('/api/agent-payments', h={**ah, 'x-tenant': 'atelier'})['payments'] == []
    assert sql(f"SELECT count(*) FROM agent_payments WHERE tenant='atelier'") == '0'
    print('PASS the merchant overview lists agents, policies and agent payments with their evidence, own shop only')
finally:
    if p and p.poll() is None:
        p.terminate()
        p.wait(timeout=15)
    fixture.shutdown()
    log.close()
