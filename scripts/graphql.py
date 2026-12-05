#!/usr/bin/env python3
"""Real HTTP/PostgreSQL checks that GraphQL storefront and merchant fields answer exactly as their REST routes.

Same auth, scopes, tenant isolation, revisions and idempotency; depth, complexity and delegation limits; one batched
read per list relation; the public response cache only for anonymous reads."""
import json
import os
import pathlib
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

BASE = os.environ['BASE_URL']
ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
from testing.runtime import serve, stop  # noqa: E402


def http(path, body=None, headers=None, method=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(BASE + path, data=data, method=method or ('POST' if data else 'GET'),
                                     headers={'Content-Type': 'application/json', **(headers or {})})
    try:
        with urllib.request.urlopen(request, timeout=60) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def rest(path, body=None, headers=None, method=None, expected=200):
    status, _, raw = http(path, body, headers, method)
    assert status == expected, (path, status, expected, raw[:400])
    return json.loads(raw) if raw[:1] in (b'{', b'[') else raw


def gql(query, headers, variables=None, path='/graphql', expected=200):
    """The whole GraphQL response (data, errors, extensions) and its HTTP headers."""
    status, response_headers, raw = http(path, {'query': query, 'variables': variables or {}}, headers)
    assert status == expected, (path, status, raw[:400])
    return json.loads(raw), response_headers


def data(query, headers, variables=None, path='/graphql'):
    body, _ = gql(query, headers, variables, path)
    assert not body.get('errors'), (query, body.get('errors'))
    return body['data']


def error(query, headers, variables=None, path='/graphql'):
    body, _ = gql(query, headers, variables, path)
    assert body.get('errors'), (query, body)
    return body['errors'][0]


def calls(body):
    return body['extensions']['veyndo']['delegatedCalls']


def check(name):
    print('PASS', name, flush=True)


def shop(label):
    workspace = 'gql-' + label + '-' + uuid.uuid4().hex[:10]
    user = rest('/api/auth/register', {'workspaceId': workspace, 'workspaceName': 'GraphQL ' + label,
                                       'name': 'Synthetic owner', 'email': workspace + '@example.test',
                                       'password': 'Synthetic-GraphQL-2026!'})
    return workspace, {'x-tenant': workspace}, {'x-tenant': workspace, 'Authorization': 'Bearer ' + user['token']}


one, public, admin = shop('one')
two, public_two, admin_two = shop('two')
fresh = {'Cache-Control': 'no-cache'}

# --- Schema, introspection, alias and published SDL -------------------------------------------------------------
assert data('{ __schema { queryType { name } mutationType { name } } }', public)['__schema']['mutationType']['name'] == 'Mutation'
assert data('{ __typename }', public, path='/store-api/graphql') == {'__typename': 'Query'}
for path, file, headers in [('/store-api/graphql/schema.graphql', 'storefront.graphql', public),
                            ('/api/graphql/schema.graphql', 'merchant.graphql', admin)]:
    status, _, raw = http(path, headers=headers)
    assert status == 200 and raw.decode() == (ROOT / 'contracts/graphql' / file).read_text(), path
status, _, raw = http('/graphql?query=' + urllib.parse.quote('{ __typename }'), headers=public)
assert status == 200 and json.loads(raw)['data'] == {'__typename': 'Query'}
status, _, _ = http('/graphql?query=' + urllib.parse.quote('mutation { cartCreate { id } }'), headers=public)
assert status == 405
status, _, raw = http('/graphql', [{'query': '{ __typename }'}], public)
assert status == 400, raw[:200]
check('introspection, /graphql alias, GET queries, POST-only mutations, no batches, served SDL equals contract')

# --- Storefront reads equal their REST routes ------------------------------------------------------------------
search = {'limit': 5, 'facets': True}
for _ in range(60):
    status, _, raw = http('/store-api/product', search, {**public, **fresh})
    if status == 200:
        break
    time.sleep(1)
listing = json.loads(raw)
assert status == 200, raw[:300]
page = data('''query($input: ProductSearch) { products(input: $input) {
    total hasMore nextCursor facets { complete available properties { name values { value count } } }
    elements { id name productNumber price stock media { url } document } document } }''',
            {**public, **fresh}, {'input': search})['products']
assert page['document'] == listing and [e['document'] for e in page['elements']] == listing['elements']
assert page['facets']['available'] == listing['facets']['available'] and page['total'] == listing['total']
assert page['elements'][0]['productNumber'] == listing['elements'][0]['product_number']
detail = rest('/store-api/product/mug', headers={**public, **fresh})
got = data('{ product(id: "mug") { product { id name price } variants { id parentId } variantsPagination { hasMore } document } }',
           {**public, **fresh})['product']
assert got['document'] == detail and got['product']['name'] == detail['product']['name'] and len(got['variants']) == len(detail['variants'])
navigation = rest('/store-api/navigation', headers={**public, **fresh})
assert data('{ navigation { complete elements { id name type } document } }', {**public, **fresh})['navigation']['document'] == navigation
assert data('{ currencies }', public)['currencies'] == rest('/store-api/currencies', headers=public)
missing = error('{ product(id: "no-such-product") { product { id } } }', public)
assert missing['extensions']['code'] == 'NOT_FOUND' and missing['extensions']['status'] == 404
check('products with facets, product detail, navigation and currencies equal the Store API documents')

# --- Cart, checkout, idempotent order ---------------------------------------------------------------------------
cart = data('mutation { cartCreate(session: "graphql") { token revision lineItems { id } } }', public)['cartCreate']
buyer = {**public, 'sw-context-token': cart['token']}
lines = [{'productId': v['id'], 'quantity': 1} for v in detail['variants'][:3]]
added = data('mutation($items: [CartItemInput!]!) { cartAddItems(items: $items) { revision document } }', buyer, {'items': lines})['cartAddItems']
assert added['document'] == rest('/store-api/checkout/cart', headers=buyer)
body, _ = gql('{ cart { lineItems { referencedId parentId product { id name } } } }', buyer)
assert not body.get('errors') and all(l['product']['id'] == (l['parentId'] or l['referencedId']) for l in body['data']['cart']['lineItems']), body
assert calls(body) == 2, body['extensions']
check('cart lines load their products in one batched catalogue read')
stale = error('mutation($items: [CartItemInput!]!, $r: Int!) { cartSetItems(items: $items, revision: $r) { revision } }',
              buyer, {'items': lines[:1], 'r': added['revision'] - 1})
assert stale['extensions']['status'] == 409, stale
set_items = data('mutation($items: [CartItemInput!]!, $r: Int!) { cartSetItems(items: $items, revision: $r) { revision lineItems { quantity } } }',
                 buyer, {'items': [{'productId': lines[0]['productId'], 'quantity': 2}], 'r': added['revision']})['cartSetItems']
assert [l['quantity'] for l in set_items['lineItems']] == [2]
address = {'name': 'GraphQL Buyer', 'street': 'Teststraße 1', 'postalCode': '10115', 'city': 'Berlin'}
email = 'graphql-' + uuid.uuid4().hex + '@example.test'
selected = data('mutation($r: Int!, $c: CheckoutSelectionInput!) { checkoutSelect(revision: $r, checkout: $c) }', buyer,
                {'r': set_items['revision'], 'c': {'customerEmail': email, 'address': address, 'billingAddress': {**address, 'country': 'DE'}}})['checkoutSelect']
assert selected['checkout']['customerEmail'] == email
key = 'graphql-order-' + uuid.uuid4().hex
first = data('mutation($k: String!) { checkoutComplete(idempotencyKey: $k) }', buyer, {'k': key})['checkoutComplete']
again = data('mutation($k: String!) { checkoutComplete(idempotencyKey: $k) }', buyer, {'k': key})['checkoutComplete']
assert first['id'] == again['id'] and first['orderCustomer']['email'] == email
check('cart CAS, checkout selection and idempotent order placement through the Store API owners')
anonymous = error('{ customer { email } }', public)
assert anonymous['extensions']['status'] == 401, anonymous
customer = rest('/store-api/account/register', {'name': 'GraphQL Customer', 'email': 'c-' + email, 'password': 'Synthetic-GraphQL-buyer-2026!'}, public)
signed = {**public, 'x-customer-token': customer['customerToken']}
assert data('{ customer { email document } customerOrders { document } }', signed) == {
    'customer': {'email': 'c-' + email, 'document': rest('/store-api/account/profile', headers=signed)},
    'customerOrders': {'document': rest('/store-api/account/orders', headers=signed)}}
check('customer account fields require and use the customer session like REST')

# --- Merchant reads and writes equal the REST routes and operations ------------------------------------------
status, _, _ = http('/api/graphql', {'query': '{ __typename }'}, public)
assert status == 401
products = rest('/api/merchant/products?limit=20', headers=admin)
body, _ = gql('{ products(input: {limit: 20}) { hasMore elements { id categoryIds categories { id revision } } document } }', admin, path='/api/graphql')
assert not body.get('errors') and body['data']['products']['document'] == products
assert calls(body) == 2, body['extensions']
assert all([c['id'] for c in e['categories']] == e['categoryIds'] for e in body['data']['products']['elements'])
check('merchant products equal REST and load every category of the page in one batched read')
editor = rest('/api/merchant/products/mug', headers=admin)
content = data('{ product(id: "mug") { revision contentRevision commerce { price stock } catalog { categoryIds } document } }',
               admin, path='/api/graphql')['product']
assert content['document'] == editor and content['commerce']['stock'] == editor['commerce']['stock']
order = data('{ orders(input: {limit: 5}) { elements { id orderNumber } document } }', admin, path='/api/graphql')['orders']
assert order['document'] == rest('/api/merchant/orders?limit=5', headers=admin)
placed = data('query($id: String!) { order(id: $id) { id revision document } }', admin, {'id': first['id']}, '/api/graphql')['order']
assert placed['document'] == rest('/api/merchant/orders/' + first['id'], headers=admin)
customers = data('{ customers(input: {limit: 5}) { elements { email } document } }', admin, path='/api/graphql')['customers']
assert customers['document'] == rest('/api/merchant/customers?limit=5', headers=admin)
check('merchant product editor, orders, order detail and customers equal their REST routes')

price = round(editor['commerce']['price'] + 1, 2)
changed = json.loads(json.dumps(editor))
changed['commerce']['price'] = price
changed['commerce'].pop('stock')
saved = data('mutation($p: JSON!) { productSave(id: "mug", product: $p) }', admin, {'p': changed}, '/api/graphql')['productSave']
assert rest('/api/merchant/products/mug', headers=admin)['commerce']['price'] == price, saved
stale = dict(changed, contentRevision=changed['contentRevision'])
conflict = error('mutation($p: JSON!) { productSave(id: "mug", product: $p) }', admin, {'p': stale}, '/api/graphql')
assert conflict['extensions']['code'] == 'REVISION_CONFLICT' and conflict['extensions']['pointer'] == '/contentRevision', conflict
explicit = json.loads(json.dumps(editor))
explicit['commerce']['stock'] = 5
stock_conflict = error('mutation($p: JSON!) { productSave(id: "mug", product: $p) }', admin, {'p': explicit}, '/api/graphql')
assert stock_conflict['extensions']['code'] == 'REVISION_CONFLICT', stock_conflict
assert rest('/api/merchant/products/mug', headers=admin)['commerce']['stock'] == editor['commerce']['stock']
note = error('mutation($id: String!) { orderNote(id: $id, revision: 0, text: "stale") }', admin, {'id': first['id']}, '/api/graphql')
assert note['extensions']['status'] == 409, note
noted = data('mutation($id: String!, $r: Int!) { orderNote(id: $id, revision: $r, text: "GraphQL note") }', admin,
             {'id': first['id'], 'r': placed['revision']}, '/api/graphql')['orderNote']
assert rest('/api/merchant/orders/' + first['id'], headers=admin)['revision'] > placed['revision'], noted
check('merchant writes run the native operations with their content/stock clocks and order revision')

# --- Scopes and tenant isolation --------------------------------------------------------------------------------
key = rest('/api/workspace/integrations', {'name': 'GraphQL orders reader', 'permissions': ['orders.read', 'customers.pii'], 'expiresInDays': 1}, admin)
reader = {'x-tenant': one, 'Authorization': 'Bearer ' + key['key']}
assert data('{ orders(input: {limit: 1}) { hasMore } }', reader, path='/api/graphql')['orders']['hasMore'] is not None
body, _ = gql('{ products(input: {limit: 1}) { hasMore } }', reader, path='/api/graphql')
denied = body['errors'][0]
assert denied['path'] == ['products'] and denied['extensions']['code'] == 'PERMISSION_DENIED', body
write = error('mutation($p: JSON!) { productSave(id: "mug", product: $p) }', reader, {'p': changed}, '/api/graphql')
assert write['extensions']['code'] == 'PERMISSION_DENIED'
check('an integration key reads only its scopes and cannot write through GraphQL')
status, _, _ = http('/api/graphql', {'query': '{ products { hasMore } }'}, {**admin, 'x-tenant': two})
assert status in (401, 403)
foreign = error('query($id: String!) { order(id: $id) { id } }', admin_two, {'id': first['id']}, '/api/graphql')
assert foreign['extensions']['status'] == 404, foreign
foreign_cart = error('{ cart { id } }', {**public_two, 'sw-context-token': cart['token']})
assert foreign_cart['extensions']['status'] in (401, 403, 404), foreign_cart
created = data('mutation($p: JSON!) { productCreate(product: $p) }', admin, {'p': {
    'revision': 0, 'extra': {}, 'translations': {'en': {'name': 'GraphQL only', 'description': 'Shop one'}},
    'catalog': {'active': True, 'parentId': None, 'productNumber': 'GQL-' + uuid.uuid4().hex[:8], 'options': {}, 'categoryIds': []},
    'commerce': {'price': 15, 'taxRate': 19, 'stock': 10, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                 'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}}, '/api/graphql')
own = created['productCreate']['id']
victim = rest('/api/merchant/products/' + own, headers=admin)
error('query($id: String!) { product(id: $id) { id } }', admin_two, {'id': own}, '/api/graphql')
error('mutation($id: String!, $p: JSON!) { productSave(id: $id, product: $p) }', admin_two, {'id': own, 'p': victim}, '/api/graphql')
assert rest('/api/merchant/products/' + own, headers=admin) == victim, created
check('foreign shops cannot read orders, carts or change products through GraphQL')

# --- Limits ------------------------------------------------------------------------------------------------------
deep = '{ __schema { types { fields { type { ' + 'ofType { ' * 8 + 'name' + ' }' * 8 + ' } } } } }'
assert 'nested too deep' in error(deep, public)['message'].lower()
wide = '{ ' + ' '.join(f'p{i}: products(input: {{limit: 100}}) {{ elements {{ id name price stock productNumber description }} }}' for i in range(10)) + ' }'
assert 'complex' in error(wide, public)['message'].lower()
many = '{ ' + ' '.join(f'p{i}: product(id: "mug") {{ product {{ id }} }}' for i in range(45)) + ' }'
body, _ = gql(many, public)
assert any(e['extensions'].get('code') == 'QUOTA_EXCEEDED' for e in body['errors']) and calls(body) <= 41
check('depth, complexity and delegated-call limits refuse unbounded queries')

# --- Public response cache --------------------------------------------------------------------------------------
cached = '{ products(input: {limit: 3}) { elements { id price } } }'
_, first_headers = gql(cached, public)
_, second_headers = gql(cached, public)
status, rest_headers, _ = http('/store-api/product', {'limit': 3}, public)
status, rest_again, _ = http('/store-api/product', {'limit': 3}, public)
assert second_headers.get('x-veyndo-cache') == rest_again.get('x-veyndo-cache'), (second_headers, rest_again)
if rest_again.get('x-veyndo-cache') == 'hit':
    assert second_headers.get('etag') and 'public' in second_headers.get('cache-control', '')
_, private_headers = gql('{ cart { id } }', buyer)
assert private_headers.get('x-veyndo-cache') == 'bypass'
_, mixed = gql('{ products { hasMore } cart { id } }', public)
assert mixed.get('x-veyndo-cache') == 'bypass'
gql('{ products(input: {limit: 1}) { hasMore } }', admin, path='/api/graphql')
_, after_read = gql(cached, public)
assert after_read.get('x-veyndo-cache') == second_headers.get('x-veyndo-cache')
check('anonymous catalogue queries share the public cache like REST; carts, mixed queries bypass; merchant reads keep it')

# --- Operator settings -------------------------------------------------------------------------------------------
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    port = probe.getsockname()[1]
restricted = {**os.environ, 'PROCESS_ROLE': 'http', 'BASE_URL': f'http://127.0.0.1:{port}', 'BIND_ADDR': f'127.0.0.1:{port}',
              'GRAPHQL': 'storefront', 'GRAPHQL_INTROSPECTION': 'off', 'GRAPHQL_MAX_CALLS': '2'}
log_path = ROOT / 'artifacts/graphql-restricted.log'
log_path.parent.mkdir(exist_ok=True)
with log_path.open('w') as log:
    server = serve(restricted, restricted['BASE_URL'], log)
    try:
        BASE, main = restricted['BASE_URL'], BASE
        status, _, raw = http('/api/graphql', {'query': '{ products { hasMore } }'}, admin)
        assert status == 404 and b'not enabled' in raw, (status, raw[:200])
        assert http('/store-api/graphql/schema.graphql', headers=public)[0] == 404
        assert gql('{ __schema { queryType { name } } }', public)[0]['data']['__schema'] is None
        body, _ = gql('{ a: product(id: "mug") { product { id } } b: product(id: "mug") { product { id } } '
                      'c: product(id: "mug") { product { id } } }', public)
        assert sum(e['extensions'].get('code') == 'QUOTA_EXCEEDED' for e in body['errors']) == 1, body
        assert data('{ navigation { complete } }', public)['navigation']['complete'] is not None
    finally:
        BASE = main
        stop(server)
broken = {**restricted, 'GRAPHQL': 'yes'}
started = subprocess.run([str(ROOT / 'target/debug/veyndo')], env=broken, capture_output=True, text=True, timeout=120)
assert started.returncode != 0 and 'GRAPHQL must be on, storefront, merchant or off' in started.stderr, started.stderr[-500:]
check('GRAPHQL switches endpoints and introspection off, lowers the call budget, and refuses invalid values at startup')
print('PASS GraphQL storefront and merchant adapter')
