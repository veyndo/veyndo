#!/usr/bin/env python3
"""Personal-agent gateway through real HTTP/PostgreSQL: OAuth account linking with PKCE for a registered personal
agent, explicit per-scope consent, Web Bot Auth identity binding with negative controls, privacy scope enforcement
(no history or profile without its scope), spending limits with shopper approval, revocation, profile deletion,
merchant visibility and MCP tool parity with OpenAI's commerce plugin guidance.

Synthetic keys, customers and tokens only."""
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives import serialization
from testing import composed_cart, published_sale
from testing.database import psql
import base64, hashlib, json, os, subprocess, time, urllib.error, urllib.parse, urllib.request, uuid

base = os.environ.get('BASE_URL', 'http://127.0.0.1:8787')
authority = urllib.parse.urlsplit(base).netloc
ah = {'Authorization': 'Bearer ' + os.environ['MERCHANT_TOKEN'], 'x-tenant': 'workshop'}
shop = {'x-tenant': 'workshop'}
CLIENT = 'https://agent.example.test/client'
REDIRECT = 'https://agent.example.test/callback'
DIRECTORY = 'https://agent.example.test/.well-known/http-message-signatures-directory'
suffix = uuid.uuid4().hex[:10]


def ok(message):
    print('PASS', message)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


opener = urllib.request.build_opener(NoRedirect)


def call(path, body=None, h=None, method=None, expected=200, form=False):
    data = None if body is None else (urllib.parse.urlencode(body) if form else json.dumps(body)).encode()
    ctype = 'application/x-www-form-urlencoded' if form else 'application/json'
    req = urllib.request.Request(base + path, data=data, headers={'Content-Type': ctype, **(h or {})},
                                 method=method or ('GET' if body is None else 'POST'))
    try:
        with opener.open(req, timeout=60) as r:
            code, raw, headers = r.status, r.read(), r.headers
    except urllib.error.HTTPError as e:
        code, raw, headers = e.code, e.read(), e.headers
    assert code == expected, (path, code, raw[:600], expected)
    try:
        value = json.loads(raw) if raw else {}
    except json.JSONDecodeError:
        value = {}
    return value, headers


def get(path, h=None, expected=200):
    return call(path, h=h, expected=expected)[0]


def sql(statement):
    return subprocess.check_output(psql(os.environ.get('DB_CONTAINER', 'rust-ai-commerce-postgres-1'), 'commerce',
                                        os.environ['TEST_DATABASE'], '-At', '-v', 'ON_ERROR_STOP=1'),
                                   input=statement, text=True).strip()


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b'=').decode()


key = Ed25519PrivateKey.from_private_bytes(bytes([21]) * 32)
raw = key.public_key().public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)
jwk = {'kty': 'OKP', 'crv': 'Ed25519', 'x': b64(raw)}
thumb = b64(hashlib.sha256(json.dumps({'crv': 'Ed25519', 'kty': 'OKP', 'x': jwk['x']}, separators=(',', ':')).encode()).digest())
identity = 'web_bot_auth:' + thumb


def bot(path='/mcp', created=None, window=60, nonce=True, cover_agent=True, signer=key, keyid=None, agent=DIRECTORY):
    """Web Bot Auth headers (draft-ietf-webbotauth-httpsig-protocol-01) for a request to `path`."""
    created = created or int(time.time()) - 2
    components = '("@authority" "signature-agent";key="sig1")' if cover_agent else '("@authority")'
    params = f'{components};created={created};expires={created + window};keyid="{keyid or thumb}";alg="ed25519";tag="web-bot-auth"'
    if nonce:
        params += f';nonce="{uuid.uuid4().hex}"'
    lines = [f'"@authority": {authority}']
    if cover_agent:
        lines.append(f'"signature-agent";key="sig1": "{agent}"')
    lines.append(f'"@signature-params": {params}')
    signature = base64.b64encode(signer.sign('\n'.join(lines).encode())).decode()
    return {'Signature-Input': f'sig1={params}', 'Signature': f'sig1=:{signature}:', 'Signature-Agent': f'sig1="{agent}"'}


def rpc(method, params=None, h=None, expected=200):
    body = {'jsonrpc': '2.0', 'id': 1, 'method': method}
    if params is not None:
        body['params'] = params
    return call('/mcp', body, {**shop, **(h or {})}, expected=expected)[0]


def tool(name, arguments=None, h=None):
    v = rpc('tools/call', {'name': name, 'arguments': arguments or {}}, h)
    assert 'result' in v, v
    return v['result']


def agent_headers(token, signed=True):
    return {'Authorization': 'Bearer ' + token, **(bot() if signed else {})}


def pkce():
    verifier = b64(os.urandom(32))
    return verifier, b64(hashlib.sha256(verifier.encode()).digest())


def authorize(scope, challenge, expected=303, **extra):
    q = {'response_type': 'code', 'client_id': CLIENT, 'redirect_uri': REDIRECT, 'scope': scope, 'state': 'st-' + suffix,
         'code_challenge': challenge, 'code_challenge_method': 'S256', **extra}
    v, headers = call('/oauth/agent/authorize?' + urllib.parse.urlencode(q), h=shop, expected=expected)
    if expected != 303:
        return v
    location = headers['Location']
    request = urllib.parse.parse_qs(urllib.parse.urlsplit(location).query)['agent_link'][0]
    assert location.startswith('/?shop=workshop&agent_link=')
    return request


def consent(request, customer, scopes, controls=None, expected=200):
    body = {'approve': True, 'scopes': scopes, 'controls': controls or {'approvalMode': 'always', 'period': 'month'}}
    v, _ = call(f'/store-api/account/agent-links/requests/{request}', body, customer, expected=expected)
    return v


def code_of(redirect):
    q = urllib.parse.parse_qs(urllib.parse.urlsplit(redirect).query)
    assert redirect.startswith(REDIRECT + '?') and q['state'] == ['st-' + suffix] and q['iss'][0].startswith('http'), redirect
    return q['code'][0]


def token(code, verifier, expected=200, **extra):
    body = {'grant_type': 'authorization_code', 'code': code, 'code_verifier': verifier, 'redirect_uri': REDIRECT,
            'client_id': CLIENT, **extra}
    return call('/oauth/agent/token', body, shop, expected=expected, form=True)[0]


def link(customer, scope, granted, controls=None):
    verifier, challenge = pkce()
    request = authorize(scope, challenge)
    redirect = consent(request, customer, granted, controls)['redirectUrl']
    return token(code_of(redirect), verifier)


# ---------- discovery and registration --------------------------------------------------------
meta = get('/.well-known/oauth-authorization-server', shop)
assert meta['code_challenge_methods_supported'] == ['S256'] and meta['token_endpoint'].endswith('/oauth/agent/token')
assert meta['authorization_response_iss_parameter_supported'] is True and 'purchase' in meta['scopes_supported']
resource = get('/.well-known/oauth-protected-resource/mcp', shop)
assert resource['resource'].endswith('/mcp') and resource['authorization_servers'] == [meta['issuer']]
ok('OAuth authorization-server and protected-resource metadata name PKCE S256, the token endpoint and the MCP resource')

call('/api/agent-payments/agents', {'scheme': 'web_bot_auth', 'keyId': thumb, 'name': 'Fixture personal agent',
                                    'jwk': jwk, 'active': True, 'revision': 0}, ah, 'PUT')
agent = {'name': 'Fixture personal agent', 'clientId': CLIENT, 'redirectUris': [REDIRECT], 'identity': identity,
         'active': True, 'revision': 0}
call('/api/personal-agents/fixture-agent', {**agent, 'redirectUris': ['http://agent.example.test/cb']}, ah, 'PUT', expected=400)
call('/api/personal-agents/fixture-agent', {**agent, 'identity': 'anyone'}, ah, 'PUT', expected=400)
call('/api/personal-agents/fixture-agent', agent, ah, 'PUT')
call('/api/personal-agents/fixture-agent', agent, ah, 'PUT', expected=409)
call('/api/personal-agents/fixture-agent', agent, {'x-tenant': 'workshop'}, 'PUT', expected=401)
ok('Merchants register a personal agent with exact HTTPS redirects and a bound Web Bot Auth identity at its revision')

# ---------- the per-shop switch is off by default ----------------------------------------------
assert get('/api/personal-agents', ah)['linking'] == {'enabled': False, 'revision': 0}
_, off_challenge = pkce()
assert authorize('catalog', off_challenge, expected=400)['error'] == 'access_denied'
call('/api/personal-agents/settings', {'enabled': True, 'revision': 0}, {'x-tenant': 'workshop'}, 'PUT', expected=401)
call('/api/personal-agents/settings', {'enabled': True, 'revision': 0}, ah, 'PUT')
call('/api/personal-agents/settings', {'enabled': True, 'revision': 0}, ah, 'PUT', expected=409)
assert get('/api/personal-agents', ah)['linking'] == {'enabled': True, 'revision': 1}
ok('Account linking is off by default per shop; only a merchant with customers.write switches it on at its revision')

# ---------- authorization request validation --------------------------------------------------
_, challenge = pkce()
assert authorize('catalog', challenge, expected=401, client_id='https://unknown.example.test')['error'] == 'invalid_client'
assert authorize('catalog', challenge, expected=400, redirect_uri=REDIRECT + '/other')['error'] == 'invalid_request'
assert authorize('catalog', challenge, expected=400, code_challenge_method='plain')['error'] == 'invalid_request'
assert authorize('catalog admin', challenge, expected=400)['error'] == 'invalid_scope'
ok('Authorization requests need a registered client, an exact redirect URI, PKCE S256 and known scopes')

# ---------- consent ---------------------------------------------------------------------------
password = 'Synthetic-agent-buyer-2026!'
billing = {'firstName': 'Ada', 'lastName': 'Lovelace', 'name': 'Ada Lovelace', 'street': 'Agentenweg 1', 'postalCode': '10115',
           'city': 'Berlin', 'country': 'DE'}
email = f'linked-{suffix}@example.test'
reg = call('/store-api/account/register', {'name': 'Ada Lovelace', 'firstName': 'Ada', 'lastName': 'Lovelace', 'email': email,
                                           'password': password, 'billingAddress': billing, 'shippingAddress': billing}, shop)[0]
customer = {**shop, 'x-customer-token': reg['customerToken']}
verifier, challenge = pkce()
request = authorize('catalog cart purchase orders profile', challenge)
get(f'/store-api/account/agent-links/requests/{request}', shop, expected=401)
pending = get(f'/store-api/account/agent-links/requests/{request}', customer)
assert pending['agentName'] == 'Fixture personal agent' and pending['agentBound'] is True
assert pending['requestedScopes'] == ['catalog', 'cart', 'purchase', 'orders', 'profile'] and 'redirectUri' not in pending
consent(request, customer, ['catalog', 'payments'], expected=400)
consent(request, customer, ['cart'], {'approvalMode': 'never', 'period': 'month', 'orderLimitMinor': 100}, expected=400)
redirect = consent(request, customer, ['catalog', 'cart', 'purchase'],
                   {'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': 100000, 'periodLimitMinor': 200000, 'currency': 'EUR'})['redirectUrl']
consent(request, customer, ['catalog'], expected=404)
code = code_of(redirect)
ok('The signed-in shopper sees the agent and requested scopes, grants a subset with limits once; a limit needs its currency')

# ---------- token exchange --------------------------------------------------------------------
assert token(code, verifier + 'x', expected=400)['error'] == 'invalid_grant'
assert token(code, verifier, expected=400)['error'] == 'invalid_grant'
ok('A wrong PKCE verifier spends the code; it cannot be retried')
tokens = link(customer, 'catalog cart purchase orders profile', ['catalog', 'cart', 'purchase'],
              {'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': 100000, 'periodLimitMinor': 200000, 'currency': 'EUR'})
assert tokens['token_type'] == 'Bearer' and tokens['scope'] == 'catalog cart purchase' and tokens['access_token'].startswith('val_')
access = tokens['access_token']
assert sql(f"SELECT count(*) FROM agent_links WHERE tenant='workshop' AND access_digest IS NOT NULL AND position('{access}' in access_digest)>0") == '0'
ok('Code exchange with PKCE issues a Bearer link token for exactly the granted scopes; only digests are stored')

# ---------- Web Bot Auth identity binding and negative controls --------------------------------
unsigned = rpc('tools/list', h=agent_headers(access, signed=False), expected=401)
assert 'agent_identity_required' in json.dumps(unsigned)
_, headers = call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}, {**shop, **agent_headers(access, False)}, expected=401)
assert 'resource_metadata=' in headers['WWW-Authenticate'] and 'oauth-protected-resource/mcp' in headers['WWW-Authenticate']
for label, signed, code in [
    ('tampered', {**bot(), 'Signature-Agent': 'sig1="https://evil.example.test/keys"'}, 'agent_signature_invalid'),
    ('uncovered agent', bot(cover_agent=False), 'agent_signature_component_unsupported'),
    ('expired', bot(created=int(time.time()) - 600, window=60), 'agent_signature_expired'),
    ('window too long', bot(window=7200), 'agent_signature_window_too_long'),
    ('unknown key', bot(signer=Ed25519PrivateKey.generate(), keyid='unknown-' + suffix), 'agent_identity_required'),
    ('http signature agent', bot(agent='http://agent.example.test/keys'), 'agent_signature_agent_invalid'),
]:
    v = rpc('tools/list', h={'Authorization': 'Bearer ' + access, **signed}, expected=401)
    assert code in json.dumps(v), (label, v)
# A Web Bot Auth key no registry or directory knows leaves a guest unverified, not refused.
assert rpc('ping', h=bot(signer=Ed25519PrivateKey.generate(), keyid='unknown-' + suffix))['result'] == {}
replayed = bot()
rpc('ping', h={'Authorization': 'Bearer ' + access, **replayed})
assert 'agent_signature_replayed' in json.dumps(rpc('ping', h={'Authorization': 'Bearer ' + access, **replayed}, expected=401))
assert 'agent_link_invalid' in json.dumps(rpc('ping', h=agent_headers('val_' + 'x' * 64), expected=401))
ok('A link bound to a Web Bot Auth identity needs its valid signature; tampered, uncovered, expired, overlong, non-HTTPS and replayed signatures are refused, an unknown key stays unverified')

# ---------- tool parity and privacy scopes ----------------------------------------------------
ah_agent = lambda: agent_headers(access)
names = {t['name']: t for t in rpc('tools/list', h=ah_agent())['result']['tools']}
for required in ['catalog.search', 'catalog.lookup', 'catalog.detail', 'cart.create', 'cart.quote', 'cart.replace',
                 'checkout.options', 'checkout.select', 'checkout.complete', 'checkout.continue']:
    assert required in names, required
for hidden in ['account.orders', 'account.reorder', 'account.profile']:
    assert hidden not in names, hidden
for cart_tool in ['cart.quote', 'cart.replace', 'checkout.select', 'checkout.complete', 'checkout.continue']:
    assert 'cartToken' in names[cart_tool]['inputSchema']['properties'], cart_tool
assert names['catalog.lookup']['annotations']['readOnlyHint'] is True
assert names['checkout.complete']['annotations']['destructiveHint'] is True
guest = {t['name'] for t in rpc('tools/list')['result']['tools']}
assert 'catalog.lookup' in guest and 'checkout.continue' in guest and 'account.orders' not in guest
ok('MCP tools cover lookup, cart CRUD, checkout and continue_url headless; cart tools take cartToken; account tools need their scopes')

listing = tool('catalog.search', {'limit': 5}, ah_agent())['structuredContent']
product = next(p for p in listing['elements'] if p.get('stock', 0) > 0)
lookup = tool('catalog.lookup', {'productId': product['id'], 'country': 'DE', 'postalCode': '10115'}, ah_agent())['structuredContent']
assert lookup['availability']['status'] in ('in_stock', 'out_of_stock') and lookup['availability']['basis'] == 'shop_stock_and_country_delivery'
assert isinstance(lookup['price']['amount'], str) and lookup['location'] == {'country': 'DE', 'postalCode': '10115'}
assert lookup['fulfillment'][0]['available'] is True and isinstance(lookup['variants'], list)
far = tool('catalog.lookup', {'productId': product['id'], 'country': 'ZZ'}, ah_agent())['structuredContent']
assert far['availability']['status'] == 'unavailable_in_location' and far['checkoutable'] is False
ok('Product lookup returns price, availability by delivery country (postal code echoed), variants and fulfillment')

orders_call = rpc('tools/call', {'name': 'account.orders', 'arguments': {}}, ah_agent())
assert 'error' in orders_call or orders_call['result']['isError'], orders_call
created = tool('cart.create', {}, ah_agent())
cart = created['structuredContent']
text = created['content'][0]['text']
for secret in [email, 'Agentenweg', 'Lovelace']:
    assert secret not in text and secret not in json.dumps(cart), secret
bound = sql(f"SELECT data->>'customer_id' FROM carts WHERE tenant='workshop' AND token='{cart['token']}'")
assert bound and bound == sql(f"SELECT id FROM customers WHERE tenant='workshop' AND email='{email}'")
ok('Without orders or profile scope the agent sees no history and no email, name or address, while the cart is bound to the shopper')

replaced = tool('cart.replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': [{'id': product['id'], 'quantity': 1}]}, ah_agent())
assert not replaced['isError'], replaced
mismatch = rpc('tools/call', {'name': 'cart.quote', 'arguments': {'cartToken': cart['token']}}, {**ah_agent(), 'sw-context-token': 'other'})
assert 'error' in mismatch, mismatch
handoff = tool('checkout.continue', {'cartToken': cart['token']}, ah_agent())['structuredContent']
assert handoff['continueUrl'].startswith('https://') and '/checkout' in handoff['continueUrl'] and handoff['singleUse'] is True
ok('The cart token works as an argument (a conflicting header is refused) and checkout.continue hands over a single-use continue_url')

# ---------- spending gate, approvals and agent purchase ----------------------------------------
quote = tool('cart.quote', {'cartToken': cart['token']}, ah_agent())['structuredContent']
total = int(quote['price']['totalMinor'])
placed = tool('checkout.complete', {'cartToken': cart['token'], 'idempotency_key': 'link-' + uuid.uuid4().hex}, ah_agent())
assert not placed['isError'], placed
order_id = placed['structuredContent']['id']
assert sql(f"SELECT status||'|'||amount_minor||'|'||order_id FROM agent_link_purchases WHERE tenant='workshop' AND order_id='{order_id}'") == f'placed|{total}|{order_id}'
assert sql(f"SELECT agent||'|'||protocol FROM agent_payments WHERE tenant='workshop' AND order_id='{order_id}'") in ('', f'{identity}|mcp')
ok('Within its limits a linked agent buys for the shopper through the merchant policy and native checkout; the purchase counts against the link')

overview = get('/store-api/account/agent-links', customer)
mine = overview['links'][0]
low = {'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': 1, 'periodLimitMinor': None, 'currency': 'EUR'}
call(f'/store-api/account/agent-links/{mine["id"]}', {'revision': mine['revision'], 'controls': low}, customer, 'PUT')
call(f'/store-api/account/agent-links/{mine["id"]}', {'revision': mine['revision'], 'controls': low}, customer, 'PUT', expected=409)
cart2 = tool('cart.create', {}, ah_agent())['structuredContent']
tool('cart.replace', {'cartToken': cart2['token'], 'revision': cart2['revision'], 'items': [{'id': product['id'], 'quantity': 1}]}, ah_agent())
key2 = 'link-' + uuid.uuid4().hex
waiting = tool('checkout.complete', {'cartToken': cart2['token'], 'idempotency_key': key2}, ah_agent())
assert waiting['isError'] and 'link_approval_required' in json.dumps(waiting), waiting
purchases = get('/store-api/account/agent-links', customer)['purchases']
pending_purchase = next(p for p in purchases if p['status'] == 'awaiting_approval')
assert pending_purchase['reason'] == 'link_order_limit_exceeded' and pending_purchase['summary'][0]['quantity'] == 1
call(f'/store-api/account/agent-links/purchases/{pending_purchase["id"]}', {'approve': True}, shop, expected=401)
call(f'/store-api/account/agent-links/purchases/{pending_purchase["id"]}', {'approve': True}, customer)
approved = tool('checkout.complete', {'cartToken': cart2['token'], 'idempotency_key': key2}, ah_agent())
assert not approved['isError'], approved
ok('Above the order limit an over_limit link waits for the shopper; only the shopper approves, then the agent completes')

never = {**low, 'approvalMode': 'never'}
revision = get('/store-api/account/agent-links', customer)['links'][0]['revision']
call(f'/store-api/account/agent-links/{mine["id"]}', {'revision': revision, 'controls': never}, customer, 'PUT')
cart3 = tool('cart.create', {}, ah_agent())['structuredContent']
tool('cart.replace', {'cartToken': cart3['token'], 'revision': cart3['revision'], 'items': [{'id': product['id'], 'quantity': 1}]}, ah_agent())
refused = tool('checkout.complete', {'cartToken': cart3['token'], 'idempotency_key': 'link-' + uuid.uuid4().hex}, ah_agent())
assert refused['isError'] and 'link_order_limit_exceeded' in json.dumps(refused), refused
always = {**never, 'approvalMode': 'always', 'orderLimitMinor': None}
revision = get('/store-api/account/agent-links', customer)['links'][0]['revision']
call(f'/store-api/account/agent-links/{mine["id"]}', {'revision': revision, 'controls': always}, customer, 'PUT')
asked = tool('checkout.complete', {'cartToken': cart3['token'], 'idempotency_key': 'link-' + uuid.uuid4().hex}, ah_agent())
assert asked['isError'] and 'link_approval_required' in json.dumps(asked), asked
declined = next(p for p in get('/store-api/account/agent-links', customer)['purchases'] if p['status'] == 'awaiting_approval')
call(f'/store-api/account/agent-links/purchases/{declined["id"]}', {'approve': False}, customer)
again = tool('checkout.complete', {'cartToken': cart3['token'], 'idempotency_key': 'link-' + uuid.uuid4().hex}, ah_agent())
assert again['isError'] and 'link_purchase_declined' in json.dumps(again), again
ok('A never link refuses above its limit; an always link waits for every purchase and a declined one stays refused')

# ---------- order history, reorder and profile with their scopes -------------------------------
history = link(customer, 'catalog cart orders', ['cart', 'orders'])
hist = history['access_token']
hh = lambda: agent_headers(hist)
names = {t['name'] for t in rpc('tools/list', h=hh())['result']['tools']}
assert {'account.orders', 'account.reorder'} <= names and 'account.profile' not in names and 'checkout.complete' not in names
past = tool('account.orders', {}, hh())
assert not past['isError'], past
past_orders = past['structuredContent']['orders']
assert any(o['orderId'] == order_id for o in past_orders)
assert email not in past['content'][0]['text'] and 'Agentenweg' not in past['content'][0]['text']
fresh = tool('cart.create', {}, hh())['structuredContent']
again_cart = tool('account.reorder', {'orderId': order_id, 'cartToken': fresh['token']}, hh())['structuredContent']
assert again_cart['status'] == 'added' and again_cart['cart']['lineItems'], again_cart
missing = tool('account.reorder', {'orderId': 'no-such-order', 'cartToken': fresh['token']}, hh())
assert missing['isError'] and 'Order not found' in json.dumps(missing), missing
# What was ordered before does not join an offer of several parts, which is ordered on its own.
bundle = published_sale.publish(lambda path, body, h: call(path, body, h)[0], ah, 'agent-bundle-' + suffix,
                                [published_sale.part(published_sale.ACCESS, 'mug'), published_sale.part(published_sale.GOODS, 'chair')])
offered = composed_cart.named(published_sale.cart_lines(None, None, 'workshop', bundle))
alone = tool('cart.create', {}, hh())['structuredContent']
alone = tool('cart.replace', {'cartToken': alone['token'], 'revision': alone['revision'], 'items': offered}, hh())['structuredContent']
beside = tool('account.reorder', {'orderId': order_id, 'cartToken': alone['token']}, hh())['structuredContent']
assert beside == {'status': 'not_added', 'message': composed_cart.ALONE}, beside
kept = tool('cart.replace', {'cartToken': alone['token'], 'revision': alone['revision'], 'items': offered}, hh())
assert not kept['isError'] and len(kept['structuredContent']['lineItems']) == 2, kept
ok('With the orders scope the agent reads history without personal data and reorders into the shopper cart; profile and purchase stay hidden')

# An offer is bought again as the shop sells it now: whole, in the version on sale, or not at all.
buying = link(customer, 'catalog cart purchase orders', ['catalog', 'cart', 'purchase', 'orders'],
              {'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': 100000, 'periodLimitMinor': 300000, 'currency': 'EUR'})['access_token']
buyer = lambda: agent_headers(buying)
opened = lambda: tool('cart.create', {}, buyer())['structuredContent']


def ordered(cart_token):
    placed = tool('checkout.complete', {'cartToken': cart_token, 'idempotency_key': 'link-' + uuid.uuid4().hex}, buyer())
    assert not placed['isError'], placed
    return placed['structuredContent']['id']


def reordered(cart_token, **wanted):
    return tool('account.reorder', {'orderId': whole, 'cartToken': cart_token, **wanted}, buyer())['structuredContent']


first = opened()
first = tool('cart.replace', {'cartToken': first['token'], 'revision': first['revision'], 'items': offered}, buyer())['structuredContent']
whole = ordered(first['token'])
[bought] = [o for o in tool('account.orders', {}, buyer())['structuredContent']['orders'] if o['orderId'] == whole]
assert {(i['productId'], i['offerId']) for i in bought['items']} == {('mug', bundle['id']), ('chair', bundle['id'])}, bought
terms = {'digital-access:digital-unlock': {'days': 30, 'maxUses': 2}}
call('/api/merchant/commerce/offers/revise', {'offerId': bundle['id'], 'expectedVersion': 1, 'accessTerms': terms}, ah)
for wanted, quantity in (({}, 1), ({'lineItemId': 'mug', 'quantity': 2}, 2)):
    basket = opened()
    added = reordered(basket['token'], **wanted)
    assert added['status'] == 'added' and {(i['productId'], i['quantity'], i['offerId']) for i in added['items']} == {
        ('mug', quantity, bundle['id']), ('chair', quantity, bundle['id'])}, added
    assert sorted((l['id'], l['quantity'], l['offer']['offerId'], l['offer']['offerVersion']) for l in added['cart']['lineItems']) == [
        ('chair', quantity, bundle['id'], 2), ('mug', quantity, bundle['id'], 2)], added
second = ordered(basket['token'])
uses = sql(f"SELECT max_uses||'|'||(valid_until-valid_from)/86400 FROM order_entitlements WHERE tenant='workshop' AND order_id='{second}'")
assert uses == '4|30', uses
call('/api/merchant/commerce/offers/withdraw', {'offerId': bundle['id'], 'expectedVersion': 2}, ah)
basket = opened()
assert reordered(basket['token']) == {'status': 'not_added', 'message': 'This offer is no longer sold, so it cannot be ordered again'}
assert not tool('cart.quote', {'cartToken': basket['token']}, buyer())['structuredContent']['lineItems']
ok('An agent buys an offer again whole and in the version on sale; an offer the shop withdrew is refused with the reason')

profiled = link(customer, 'profile', ['profile'])['access_token']
me = tool('account.profile', {}, agent_headers(profiled))['structuredContent']
assert me['email'] == email and me['addresses']
ok('Only the profile scope reveals the shopper email and addresses')

# ---------- merchant visibility --------------------------------------------------------------
seen = get('/api/personal-agents', ah)
assert any(a['id'] == 'fixture-agent' for a in seen['agents']) and any(l['customerEmail'] == email for l in seen['links'])
assert get('/api/personal-agents', {**ah, 'x-tenant': 'atelier'})['links'] == []
ok('Studio lists registered agents and every link of the own shop only')

# ---------- revocation and profile deletion --------------------------------------------------
call(f'/store-api/account/agent-links/{mine["id"]}/revoke', {}, customer)
assert 'agent_link_invalid' in json.dumps(rpc('ping', h=ah_agent(), expected=401))
assert call('/oauth/agent/token', {'grant_type': 'refresh_token', 'refresh_token': tokens['refresh_token'], 'client_id': CLIENT},
            shop, expected=400, form=True)[0]['error'] == 'invalid_grant'
assert sql(f"SELECT session_digest IS NULL FROM agent_links WHERE tenant='workshop' AND id='{mine['id']}'") == 't'
rotated = call('/oauth/agent/token', {'grant_type': 'refresh_token', 'refresh_token': history['refresh_token'], 'client_id': CLIENT},
               shop, form=True)[0]
assert 'agent_link_invalid' in json.dumps(rpc('ping', h=hh(), expected=401))
hist = rotated['access_token']
assert rpc('ping', h=hh())['result'] == {}
call('/oauth/agent/revoke', {'token': rotated['refresh_token']}, shop, form=True)
assert 'agent_link_invalid' in json.dumps(rpc('ping', h=hh(), expected=401))
ok('Revocation by the shopper or the agent (RFC 7009) ends tokens, refresh and the link session at once; refresh rotates the access token')

# Switching linking off pauses every link at once; switching it on again resumes active ones.
paused = link(customer, 'catalog', ['catalog'])['access_token']
settings = get('/api/personal-agents', ah)['linking']
call('/api/personal-agents/settings', {'enabled': False, 'revision': settings['revision']}, ah, 'PUT')
assert 'agent_linking_disabled' in json.dumps(rpc('ping', h=agent_headers(paused), expected=403))
call('/api/personal-agents/settings', {'enabled': True, 'revision': settings['revision'] + 1}, ah, 'PUT')
assert rpc('ping', h=agent_headers(paused))['result'] == {}
ok('Switching account linking off pauses existing links immediately; switching it on resumes them')

links_before = get('/store-api/account/agent-links', customer)['links']
for l in links_before:
    call(f'/store-api/account/agent-links/{l["id"]}', None, customer, 'DELETE')
assert get('/store-api/account/agent-links', customer) == {'links': [], 'purchases': []}
assert sql(f"SELECT count(*) FROM orders WHERE tenant='workshop' AND id='{order_id}'") == '1'
ok('Deleting the agent profile removes links and approvals; placed orders stay in the order history')
