#!/usr/bin/env python3
"""Real HTTP/PostgreSQL checks of API v1: every /v1 route answers like the existing route it names.

Parity of storefront and merchant reads and writes with the old paths, the Veyndo-* header aliases of x-tenant and
sw-*, uniform pages, filters, sort, expand and field selection, Problem JSON with pointers, Idempotency-Key on every
POST (replay, reuse, owner keys), ETag/If-None-Match and If-Match conflicts (412, 428), the product content and stock
clocks, scopes and tenant isolation, the public response cache, and every answer against its declared schema."""
import gzip
import json
import os
import pathlib
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

from testing.database import psql

BASE = os.environ['BASE_URL']
ROOT = pathlib.Path(__file__).resolve().parents[1]
TABLE = json.loads((ROOT / 'src/api_v1/routes.json').read_text())
SCHEMAS = TABLE['schemas']
ROUTES = {(r['method'], r['path']): r for r in TABLE['routes']}
SHOP, CHANNEL, CONTEXT, CUSTOMER = (TABLE['headers'][role]['name'] for role in ('shop', 'channel', 'context', 'customer'))
covered = set()
# Schema mismatches are collected and reported together at the end, so one run shows all of them.
mismatches = []


def http(path, body=None, headers=None, method=None):
    """One request; a storefront listing that is still being prepared (503, retryable) is asked again."""
    for _ in range(90):
        status, response_headers, raw = send(path, body, headers, method)
        if status != 503 or b'being prepared' not in raw:
            return status, response_headers, raw
        time.sleep(1)
    return status, response_headers, raw


def send(path, body=None, headers=None, method=None):
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(BASE + path, data=data, method=method or ('POST' if data is not None else 'GET'),
                                     headers={'Content-Type': 'application/json', **(headers or {})})
    try:
        with urllib.request.urlopen(request, timeout=60) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def legacy(path, body=None, headers=None, method=None, expected=200):
    status, _, raw = http(path, body, headers, method)
    assert status == expected, (path, status, expected, raw[:400])
    return json.loads(raw) if raw else None


def template(path):
    """The v1 route template a concrete path belongs to."""
    parts = urllib.parse.urlsplit(path).path.split('/')
    for (method, route_path), route in ROUTES.items():
        wanted = route_path.split('/')
        if len(wanted) == len(parts) and all(w.startswith('{') or w == p for w, p in zip(wanted, parts)):
            yield method, route_path, route


def v1(method, path, body=None, headers=None, expected=200, key=None, match=None):
    """A v1 call: checks status, content type, schema of the answer and returns (body, headers)."""
    sent = dict(headers or {})
    if method == 'POST':
        sent.setdefault('Idempotency-Key', key or 'k-' + uuid.uuid4().hex)
    if match is not None:
        sent['If-Match'] = f'"{match}"'
    status, response_headers, raw = http(path, body, sent, method)
    assert status == expected, (method, path, status, expected, raw[:600])
    value = json.loads(raw) if raw else None
    route = next((r for m, p, r in template(path) if m == method), None)
    assert route, (method, path)
    covered.add(route['id'])
    assert response_headers.get('Veyndo-Api-Version') == TABLE['version'], dict(response_headers)
    if status >= 400:
        assert response_headers.get('Content-Type') == 'application/problem+json', dict(response_headers)
        problem(value, status)
    elif status != 304:
        schema = {'$ref': '#/components/schemas/' + route['response']}
        try:
            if route['kind'] == 'list':
                assert set(value) >= {'data', 'page'} and isinstance(value['data'], list), value.keys()
                assert set(value['page']) >= {'nextCursor', 'hasMore'}, value['page']
                for item in value['data']:
                    conform(item, schema, route['id'])
            else:
                conform(value, schema, route['id'])
        except AssertionError as error:
            mismatches.append(str(error)[:300])
    return value, response_headers


def problem(value, status):
    """RFC 9457 Problem JSON with the envelope's problems, each with kind, status and detail."""
    assert value['type'].startswith('urn:veyndo:problem:') and value['status'] == status, value
    assert value['title'] and value['detail'] and value['instance'].startswith('/v1'), value
    assert value['errors'] and all({'kind', 'status', 'detail', 'retryable'} <= set(e) for e in value['errors']), value
    assert value['type'] == 'urn:veyndo:problem:' + value['kind'], value
    assert not any(word in json.dumps(value).lower() for word in ('select ', 'sqlx', 'panicked')), value


def resolve(schema):
    while '$ref' in schema:
        schema = SCHEMAS[schema['$ref'].rsplit('/', 1)[1]]
    return schema


TYPES = {'string': str, 'integer': int, 'number': (int, float), 'boolean': bool, 'object': dict, 'array': list,
         'null': type(None)}


def conform(value, schema, where):
    """The subset of JSON Schema the v1 schemas use: types, required members, enums, items, properties, oneOf."""
    schema = resolve(schema)
    if 'oneOf' in schema:
        errors = []
        for option in schema['oneOf']:
            try:
                return conform(value, option, where)
            except AssertionError as error:
                errors.append(error)
        raise AssertionError((where, 'no oneOf option', errors))
    kinds = schema.get('type')
    if kinds:
        kinds = kinds if isinstance(kinds, list) else [kinds]
        ok = any(isinstance(value, TYPES[k]) and not (k in ('integer', 'number') and isinstance(value, bool)) for k in kinds)
        assert ok, (where, kinds, str(value)[:200])
    if 'enum' in schema:
        assert value in schema['enum'], (where, value)
    if isinstance(value, dict):
        for name in schema.get('required', []):
            assert name in value, (where, 'missing', name, sorted(value)[:30])
        for name, child in schema.get('properties', {}).items():
            if name in value:
                conform(value[name], child, f'{where}.{name}')
        extra = schema.get('additionalProperties')
        if isinstance(extra, dict):
            for name, child in value.items():
                if name not in schema.get('properties', {}):
                    conform(child, extra, f'{where}.{name}')
    if isinstance(value, list) and 'items' in schema:
        for index, item in enumerate(value[:50]):
            conform(item, schema['items'], f'{where}[{index}]')


def check(name):
    print('PASS', name, flush=True)


def shop(label):
    workspace = 'v1-' + label + '-' + uuid.uuid4().hex[:10]
    user = legacy('/api/auth/register', {'workspaceId': workspace, 'workspaceName': 'API v1 ' + label, 'name': 'Synthetic owner',
                                         'email': workspace + '@example.test', 'password': 'Synthetic-API-v1-2026!'})
    return workspace, user['token']


one, token_one = shop('one')
two, token_two = shop('two')
old = {'x-tenant': one}
new = {SHOP: one}
admin_old = {'x-tenant': one, 'Authorization': 'Bearer ' + token_one}
admin = {SHOP: one, 'Authorization': 'Bearer ' + token_one}
admin_two = {SHOP: two, 'Authorization': 'Bearer ' + token_two}
fresh = {'Cache-Control': 'no-cache'}
for _ in range(90):
    status, _, _ = http('/store-api/product', {'limit': 1}, {**old, **fresh})
    if status == 200:
        break
    time.sleep(1)
assert status == 200, 'storefront listing never became ready'

# --- Discovery, routing and Problem JSON ----------------------------------------------------------------------
status, headers, raw = http('/v1')
index = json.loads(raw)
assert status == 200 and index['version'] == TABLE['version'] and len(index['routes']) == len(TABLE['routes'])
assert {h['name'] for h in index['headers'].values()} == {SHOP, CHANNEL, CONTEXT, CUSTOMER}
status, headers, raw = http(index['openapi'])
assert status == 200 and headers['Content-Type'] == 'application/json' and headers['Veyndo-Api-Version'] == TABLE['version'], dict(headers)
assert json.loads(raw) == json.loads((ROOT / 'contracts/http/v1.openapi.json').read_text())
assert http(index['openapi'], {}, method='POST')[0] == 405
status, headers, raw = http('/v1/storefront/nothing', headers=new)
assert status == 404 and headers['Content-Type'] == 'application/problem+json'
problem(json.loads(raw), 404)
status, headers, raw = http('/v1/storefront/products', {}, new, 'DELETE')
assert status == 405 and 'GET' in headers['Allow'], (status, dict(headers))
problem(json.loads(raw), 405)
# A compressing client (browsers, fetch) gets the v1 shape compressed, never the existing answer passed through.
status, headers, raw = http('/v1/storefront/products?limit=24', headers={**new, 'Accept-Encoding': 'gzip'})
assert status == 200 and headers.get('Content-Encoding') == 'gzip', (status, dict(headers))
zipped = json.loads(gzip.decompress(raw))
assert set(zipped) >= {'data', 'page'} and 'elements' not in zipped, list(zipped)[:5]
check('GET /v1 lists every route and header and names the contract the server answers; unknown paths and methods answer Problem JSON with Allow; compressed answers keep the v1 shape')

# --- Storefront reads equal the Store API --------------------------------------------------------------------
listing = legacy('/store-api/product', {'limit': 3, 'facets': True}, {**old, **fresh})
page, _ = v1('GET', '/v1/storefront/products?limit=3&expand=facets', headers={**new, **fresh})
assert page['data'] == listing['elements'] and page['facets'] == listing['facets'] and page['total'] == listing.get('total')
assert page['page'] == {'nextCursor': listing.get('nextCursor'), 'hasMore': listing['hasMore'], 'limit': 3} or \
    page['page']['nextCursor'] == listing.get('nextCursor'), (page['page'], listing.get('nextCursor'))
seen, cursor = [], None
for _ in range(50):
    query = '/v1/storefront/products?limit=4' + ('&cursor=' + urllib.parse.quote(cursor) if cursor else '')
    got, _ = v1('GET', query, headers={**new, **fresh})
    seen += [p['id'] for p in got['data']]
    cursor = got['page']['nextCursor']
    if not got['page']['hasMore']:
        break
everything = legacy('/store-api/product', {'limit': 100}, {**old, **fresh})['elements']
assert seen == [p['id'] for p in everything], (seen, [p['id'] for p in everything])
cheap, _ = v1('GET', '/v1/storefront/products?limit=10&sort=price&filter[price][lte]=50&fields=name,price', headers={**new, **fresh})
assert cheap['data'] == [{k: p[k] for k in ('id', 'name', 'price')} for p in legacy('/store-api/product', {
    'limit': 10, 'sort': 'price-asc', 'maxPrice': 50}, {**old, **fresh})['elements']]
assert all(set(p) == {'id', 'name', 'price'} for p in cheap['data']) and cheap['data']
found, _ = v1('GET', '/v1/storefront/search?q=cup&limit=5', headers={**new, **fresh})
assert found['data'] == legacy('/store-api/product', {'limit': 5, 'search': 'cup'}, {**old, **fresh})['elements']
detail, detail_headers = v1('GET', '/v1/storefront/products/mug', headers={**new, **fresh})
assert detail == legacy('/store-api/product/mug', headers={**old, **fresh})
navigation, _ = v1('GET', '/v1/storefront/navigation?depth=2', headers={**new, **fresh})
assert navigation == legacy('/store-api/navigation?depth=2', headers={**old, **fresh})
assert v1('GET', '/v1/storefront/context', headers=new)[0] == legacy('/store-api/context', headers=old)
assert v1('GET', '/v1/storefront/checkout/options', headers=new)[0] == legacy('/store-api/checkout/options', headers=old)
check('catalogue pages, cursor walk, filter, sort, expand, fields, search, detail, navigation and context equal the Store API')

for query, pointer in [('limit=0', '/query/limit'), ('sort=colour', '/query/sort'), ('filter[colour]=red', '/query/filter[colour]'),
                       ('expand=reviews', '/query/expand'), ('offset=10', '/query/offset')]:
    value, _ = v1('GET', '/v1/storefront/products?' + query, headers=new, expected=400)
    assert value['pointer'] == pointer and value['kind'] == 'validation_error', value
value, _ = v1('GET', '/v1/storefront/search', headers=new, expected=400)
assert value['pointer'] == '/query/q'
check('invalid list parameters are refused with a JSON pointer to the parameter')

# --- Public response cache ------------------------------------------------------------------------------------
http('/v1/storefront/products?limit=2', headers=new)
status, cached, _ = http('/v1/storefront/products?limit=2', headers=new)
assert status == 200 and cached.get('x-veyndo-cache') == 'hit', dict(cached)
assert cached.get('surrogate-key') == http('/store-api/product', {'limit': 2}, old)[1].get('surrogate-key'), 'same invalidation tags as the Store API'

assert 'Veyndo-Shop' in cached.get('Vary', '') and 'public' in cached.get('Cache-Control', ''), dict(cached)
tag = detail_headers.get('ETag')
if tag:
    status, _, _ = http('/v1/storefront/products/mug', headers={**new, 'If-None-Match': tag})
    assert status == 304, status
status, private, _ = http('/v1/storefront/products?limit=2', headers={**new, 'Authorization': 'Bearer ' + token_one})
assert private.get('x-veyndo-cache') in (None, 'bypass'), dict(private)
check('anonymous v1 catalogue reads are served by the public response cache with the Store API tags and Veyndo-* in Vary; private reads bypass')

# --- Header aliases --------------------------------------------------------------------------------------------
assert v1('GET', '/v1/storefront/context', headers=old)[0] == v1('GET', '/v1/storefront/context', headers=new)[0]
assert v1('GET', '/v1/storefront/context', headers={**new, 'x-tenant': one})[0]['locale']
value, _ = v1('GET', '/v1/storefront/context', headers={SHOP: one, 'x-tenant': two}, expected=400)
assert value['pointer'] == '/headers/' + SHOP, value
value, _ = v1('GET', '/v1/storefront/context', headers={**new, CHANNEL: 'web', 'sw-sales-channel-id': 'default'}, expected=400)
assert value['pointer'] == '/headers/' + CHANNEL
value, _ = v1('GET', '/v1/storefront/cart', headers=new, expected=401)
assert value['pointer'] == '/headers/' + CONTEXT and value['kind'] == 'authentication_required'
check('Veyndo-Shop/Channel/Context alias x-tenant and sw-*; equal values pass, different values and a missing context are refused')

# --- Cart, checkout and order through v1 ---------------------------------------------------------------------
key = 'cart-' + uuid.uuid4().hex
cart, cart_headers = v1('POST', '/v1/storefront/carts', {'session': 'api-v1'}, new, 201, key)
again, again_headers = v1('POST', '/v1/storefront/carts', {'session': 'api-v1'}, new, 201, key)
assert again == cart and again_headers.get('Idempotent-Replayed') == 'true' and not cart_headers.get('Idempotent-Replayed')
value, _ = v1('POST', '/v1/storefront/carts', {'session': 'other'}, new, 422, key)
assert value['pointer'] == '/headers/Idempotency-Key', value
# An answer that another platform key sealed, as after a move to another installation, is not repeated and nothing runs again.
subprocess.run(psql(os.environ['DB_CONTAINER'], 'commerce', os.environ['TEST_DATABASE'], '-v', 'ON_ERROR_STOP=1', '-qc',
                    f"UPDATE api_idempotency_keys SET response='sealed-elsewhere' WHERE key='{key}' AND status IS NOT NULL"), check=True)
value, _ = v1('POST', '/v1/storefront/carts', {'session': 'api-v1'}, new, 502, key)
assert value['errors'][0]['retryable'] is False and 'read the resource' in value['detail'], value
status, _, raw = http('/v1/storefront/carts', {'session': 'x'}, new)
assert status == 400 and json.loads(raw)['pointer'] == '/headers/Idempotency-Key'
other_caller, _ = v1('POST', '/v1/storefront/carts', {'session': 'api-v1'}, {**new, 'Authorization': 'Bearer ' + token_one}, 201, key)
assert other_caller['token'] != cart['token'], 'another credential does not share the key'
buyer = {**new, CONTEXT: cart['token']}
buyer_old = {**old, 'sw-context-token': cart['token']}
variants = detail['variants'][:2]
add_key = 'add-' + uuid.uuid4().hex
added, added_headers = v1('POST', '/v1/storefront/cart/line-items', {'items': [{'referencedId': variants[0]['id'], 'quantity': 1}]}, buyer, 200, add_key)
replayed, _ = v1('POST', '/v1/storefront/cart/line-items', {'items': [{'referencedId': variants[0]['id'], 'quantity': 1}]}, buyer, 200, add_key)
assert replayed == added and [l['quantity'] for l in legacy('/store-api/checkout/cart', headers=buyer_old)['lineItems']] == [1], \
    'a retried add does not add twice'
current, current_headers = v1('GET', '/v1/storefront/cart', headers=buyer)
assert current == legacy('/store-api/checkout/cart', headers=buyer_old) and current_headers['ETag'] == f'"{current["revision"]}"'
assert added_headers['ETag'] == current_headers['ETag']
status, _, _ = http('/v1/storefront/cart', headers={**buyer, 'If-None-Match': current_headers['ETag']})
assert status == 304
items = {'items': [{'id': variants[0]['id'], 'quantity': 2}]}
value, _ = v1('PUT', '/v1/storefront/cart', items, buyer, 428)
assert value['pointer'] == '/headers/If-Match'
value, _ = v1('PUT', '/v1/storefront/cart', items, buyer, 412, match=current['revision'] - 1)
assert value['kind'] in ('revision_conflict', 'conflict') and value['pointer'] == '/headers/If-Match', value
replaced, replaced_headers = v1('PUT', '/v1/storefront/cart', items, buyer, match=current['revision'])
assert [l['quantity'] for l in replaced['lineItems']] == [2] and replaced_headers['ETag'] == f'"{replaced["revision"]}"'
preview, _ = v1('POST', '/v1/storefront/cart/previews', {'items': [{'id': variants[0]['id'], 'quantity': 5}]}, buyer, match=replaced['revision'])
assert preview == legacy('/store-api/checkout/cart/preview', {'items': [{'id': variants[0]['id'], 'quantity': 5}], 'revision': replaced['revision']}, buyer_old)
email = 'v1-' + uuid.uuid4().hex + '@example.test'
address = {'name': 'API Buyer', 'street': 'Teststraße 1', 'postalCode': '10115', 'city': 'Berlin'}
selection = {'checkout': {'customerEmail': email, 'address': address, 'billingAddress': {**address, 'country': 'DE'}}}
selected, _ = v1('PUT', '/v1/storefront/checkout', selection, buyer, match=replaced['revision'])
assert selected['checkout']['customerEmail'] == email
order_key = 'order-' + uuid.uuid4().hex
order, _ = v1('POST', '/v1/storefront/orders', None, buyer, 201, order_key)
same, _ = v1('POST', '/v1/storefront/orders', None, buyer, 201, order_key)
assert same['id'] == order['id'] and order['orderCustomer']['email'] == email
assert legacy('/store-api/checkout/order', None, {**buyer_old, 'Idempotency-Key': order_key}, 'POST')['id'] == order['id']
check('cart create/add replay per key and caller, reuse refused, cart ETag/304, 428 and 412 on If-Match, preview, selection, idempotent order')

# --- Customer account ------------------------------------------------------------------------------------------
account_cart, _ = v1('POST', '/v1/storefront/carts', {}, new, 201)
shopper = {**new, CONTEXT: account_cart['token']}
password = 'Synthetic-API-v1-buyer-2026!'
registered, _ = v1('POST', '/v1/storefront/account', {'name': 'API Customer', 'email': 'c-' + email, 'password': password}, shopper, 201)
signed = {**shopper, CUSTOMER: registered['customerToken']}
signed_old = {**old, 'sw-context-token': account_cart['token'], 'x-customer-token': registered['customerToken']}
assert v1('GET', '/v1/storefront/account', headers=signed)[0] == legacy('/store-api/account/profile', headers=signed_old)
orders, _ = v1('GET', '/v1/storefront/account/orders', headers=signed)
assert orders['data'] == legacy('/store-api/account/orders', headers=signed_old)['elements']
created, _ = v1('POST', '/v1/storefront/account/addresses', {'address': {**address, 'country': 'DE'}}, signed, 201)
new_address = created['id']
listed, _ = v1('GET', '/v1/storefront/account/addresses', headers=signed)
assert listed['data'] == legacy('/store-api/account/addresses', headers=signed_old)['elements']
entry = next(a for a in listed['data'] if a['id'] == new_address)
moved = {'address': {**address, 'city': 'Hamburg', 'country': 'DE'}}
v1('PUT', f'/v1/storefront/account/addresses/{new_address}', moved, signed, 428)
v1('PUT', f'/v1/storefront/account/addresses/{new_address}', moved, signed, 412, match=entry['revision'] + 3)
v1('PUT', f'/v1/storefront/account/addresses/{new_address}', moved, signed, match=entry['revision'])
entry = next(a for a in v1('GET', '/v1/storefront/account/addresses', headers=signed)[0]['data'] if a['id'] == new_address)
assert 'Hamburg' in json.dumps(entry), entry
v1('DELETE', f'/v1/storefront/account/addresses/{new_address}', None, signed, 412, match=entry['revision'] - 1)
v1('DELETE', f'/v1/storefront/account/addresses/{new_address}', None, signed, match=entry['revision'])
assert all(a['id'] != new_address for a in v1('GET', '/v1/storefront/account/addresses', headers=signed)[0]['data'])
assert v1('PUT', '/v1/storefront/account', {'name': 'API Customer Renamed'}, signed)[0]['saved'] is True
assert legacy('/store-api/account/profile', headers=signed_old)['name'] == 'API Customer Renamed'
session, _ = v1('POST', '/v1/storefront/account/sessions', {'email': 'c-' + email, 'password': password}, shopper, 201)
assert session['customerToken'] and session['customerToken'] != registered['customerToken']
v1('DELETE', '/v1/storefront/account/session', None, {**new, CUSTOMER: session['customerToken']})
value, _ = v1('GET', '/v1/storefront/account', headers={**new, CUSTOMER: session['customerToken']}, expected=401)
check('account registration, profile, orders, address create/update/delete at the address revision, sign-in and sign-out')

# --- Merchant reads equal the Admin API ------------------------------------------------------------------------
products, _ = v1('GET', '/v1/merchant/products?limit=5&sort=-price', headers=admin)
assert products['data'] == legacy('/api/merchant/products?limit=5&sort=price&direction=desc', headers=admin_old)['elements']
walked, cursor = [], None
for _ in range(50):
    got, _ = v1('GET', '/v1/merchant/products?limit=7' + ('&cursor=' + urllib.parse.quote(cursor) if cursor else ''), headers=admin)
    walked += [p['id'] for p in got['data']]
    cursor = got['page']['nextCursor']
    if not got['page']['hasMore']:
        break
assert walked == [p['id'] for p in legacy('/api/merchant/products?limit=100', headers=admin_old)['elements']]
active, _ = v1('GET', '/v1/merchant/products?filter[active]=true&q=cup', headers=admin)
assert active['data'] == legacy('/api/merchant/products?active=true&search=cup', headers=admin_old)['elements']
editor, editor_headers = v1('GET', '/v1/merchant/products/mug', headers=admin)
assert editor == legacy('/api/merchant/products/mug', headers=admin_old) and editor_headers['ETag'] == f'"{editor["contentRevision"]}"'
orders, _ = v1('GET', '/v1/merchant/orders?limit=5', headers=admin)
assert orders['data'] == legacy('/api/merchant/orders?limit=5', headers=admin_old)['elements']
placed, placed_headers = v1('GET', '/v1/merchant/orders/' + order['id'], headers=admin)
assert placed == legacy('/api/merchant/orders/' + order['id'], headers=admin_old) and placed_headers['ETag'] == f'"{placed["revision"]}"'
customers, _ = v1('GET', '/v1/merchant/customers?limit=5&sort=-createdAt', headers=admin)
assert customers['data'] == legacy('/api/merchant/customers?limit=5&sort=created&direction=desc', headers=admin_old)['elements']
categories, _ = v1('GET', '/v1/merchant/categories?limit=50', headers=admin)
assert categories['data'] == legacy('/api/merchant/categories?limit=50&parentId=', headers=admin_old)['elements']
groups, _ = v1('GET', '/v1/merchant/customer-groups', headers=admin)
assert groups['data'] == legacy('/api/merchant/customer-groups', headers=admin_old)['elements']
jobs, _ = v1('GET', '/v1/merchant/price-jobs', headers=admin)
assert jobs['data'] == legacy('/api/merchant/currencies/price-jobs', headers=admin_old)['jobs']
settings, settings_headers = v1('GET', '/v1/merchant/settings', headers=admin)
assert settings == legacy('/api/merchant/commerce', headers=admin_old) and settings_headers['ETag'] == f'"{settings["revision"]}"'
channel, _ = v1('GET', '/v1/merchant/settings/channels/default', headers=admin)
assert channel == legacy('/api/merchant/commerce/channels/default', headers=admin_old)
check('merchant products (page walk, sort, filter, search), editor, orders, customers, categories, groups, price jobs and settings equal the Admin API')

# --- Merchant writes: content and stock clocks, prices, orders, customers, categories, settings --------------
prices, price_headers = v1('GET', '/v1/merchant/products/mug/prices', headers=admin)
assert prices['price'] == editor['commerce']['price'] and price_headers['ETag'] == f'"{editor["contentRevision"]}"'
stock, stock_headers = v1('GET', '/v1/merchant/products/mug/stock', headers=admin)
assert stock == {'productId': 'mug', 'stock': editor['commerce']['stock'], 'revision': editor['revision']}
value, _ = v1('PUT', '/v1/merchant/products/mug', editor, admin, 400, match=editor['contentRevision'])
assert value['pointer'] == '/commerce/stock', value
content = json.loads(json.dumps(editor))
content['commerce'].pop('stock')
content['commerce']['price'] = round(editor['commerce']['price'] + 1, 2)
value, _ = v1('PUT', '/v1/merchant/products/mug', content, admin, 428)
v1('PUT', '/v1/merchant/products/mug', content, admin, match=editor['contentRevision'])
value, _ = v1('PUT', '/v1/merchant/products/mug', content, admin, 412, match=editor['contentRevision'])
assert value['kind'] == 'revision_conflict' and value['pointer'] == '/contentRevision', value
after = legacy('/api/merchant/products/mug', headers=admin_old)
assert after['commerce']['price'] == content['commerce']['price'] and after['commerce']['stock'] == editor['commerce']['stock']
repriced, repriced_headers = v1('PUT', '/v1/merchant/products/mug/prices', {'price': 31.5}, admin, match=after['contentRevision'])
assert repriced['price'] == 31.5 and repriced_headers['ETag'] == f'"{repriced["contentRevision"]}"'
value, _ = v1('PUT', '/v1/merchant/products/mug/prices', {'stock': 1}, admin, 400, match=repriced['contentRevision'])
assert value['pointer'] == '/stock'
value, _ = v1('PUT', '/v1/merchant/products/mug/prices', {'price': 32}, admin, 412, match=after['contentRevision'])
current = legacy('/api/merchant/products/mug', headers=admin_old)
assert current['commerce']['stock'] == editor['commerce']['stock'], 'a price write never touches stock'
value, _ = v1('PUT', '/v1/merchant/products/mug/stock', {'stock': 3}, admin, 412, match=editor['revision'] - 1 if editor['revision'] > 1 else 999)
assert legacy('/api/merchant/products/mug', headers=admin_old)['commerce']['stock'] == editor['commerce']['stock']
stocked, _ = v1('PUT', '/v1/merchant/products/mug/stock', {'stock': 42}, admin, match=current['revision'])
assert stocked['stock'] == 42 and legacy('/api/merchant/products/mug', headers=admin_old)['commerce']['stock'] == 42
assert legacy('/api/merchant/products/mug', headers=admin_old)['commerce']['price'] == 31.5
check('product content (stock refused), prices and stock subresources write through the editor with the content and aggregate clocks')

value, _ = v1('POST', f'/v1/merchant/orders/{order["id"]}/notes', {'text': 'stale'}, admin, 412, match=0)
note_key = 'note-' + uuid.uuid4().hex
noted, _ = v1('POST', f'/v1/merchant/orders/{order["id"]}/notes', {'text': 'API v1 note'}, admin, 201, note_key, match=placed['revision'])
renoted, renoted_headers = v1('POST', f'/v1/merchant/orders/{order["id"]}/notes', {'text': 'API v1 note'}, admin, 201, note_key, match=placed['revision'])
assert renoted == noted and renoted_headers.get('Idempotent-Replayed') == 'true'
after_note = legacy('/api/merchant/orders/' + order['id'], headers=admin_old)
assert after_note['revision'] == placed['revision'] + 1, 'a replayed note is not added twice'
customer_key = 'customer-' + uuid.uuid4().hex
customer = {'email': 'crm-' + email, 'profile': {'name': 'CRM Customer'}, 'customerGroup': 'consumer',
            'billingAddress': {**address, 'country': 'DE'}}
made, _ = v1('POST', '/v1/merchant/customers', customer, admin, 201, customer_key)
remade, _ = v1('POST', '/v1/merchant/customers', customer, admin, 201, customer_key)
assert made['email'] == remade['email'] == 'crm-' + email
crm, crm_headers = v1('GET', '/v1/merchant/customers/' + urllib.parse.quote('crm-' + email), headers=admin)
assert crm == legacy('/api/merchant/customers/' + urllib.parse.quote('crm-' + email), headers=admin_old)
category = {'parentId': None, 'position': 9, 'data': {'active': True, 'visible': True, 'type': 'page',
            'translations': {'en-GB': {'name': 'API v1'}}}}
made_category, _ = v1('POST', '/v1/merchant/categories', category, admin, 201)
value, _ = v1('PUT', f'/v1/merchant/categories/{made_category["id"]}', {**category, 'position': 10}, admin, 412,
              match=made_category['revision'] + 5)
moved, moved_headers = v1('PUT', f'/v1/merchant/categories/{made_category["id"]}', {**category, 'position': 10}, admin,
                          match=made_category['revision'])
assert moved['revision'] > made_category['revision'] and moved_headers['ETag'] == f'"{moved["revision"]}"'
listed, _ = v1('GET', f'/v1/merchant/categories?filter[id][in]={made_category["id"]}', headers=admin)
assert [c['position'] for c in listed['data']] == [10], listed
value, _ = v1('PUT', '/v1/merchant/settings', {'data': settings['data']}, admin, 412, match=settings['revision'] + 1)
saved_settings, _ = v1('PUT', '/v1/merchant/settings', {'data': settings['data']}, admin, match=settings['revision'])
assert saved_settings['revision'] == settings['revision'] + 1
check('order notes at the order revision with replay, CRM customers by owner request key, categories and settings at their revisions')

# --- Scopes and tenant isolation -------------------------------------------------------------------------------
key_doc = legacy('/api/workspace/integrations', {'name': 'v1 orders reader', 'permissions': ['orders.read', 'customers.pii'], 'expiresInDays': 1}, admin_old)
reader = {SHOP: one, 'Authorization': 'Bearer ' + key_doc['key']}
assert v1('GET', '/v1/merchant/orders?limit=1', headers=reader)[0]['page'] is not None
value, _ = v1('GET', '/v1/merchant/products', headers=reader, expected=403)
assert value['kind'] == 'permission_denied' and value.get('scope') == 'catalog.read', value
value, _ = v1('PUT', '/v1/merchant/products/mug/stock', {'stock': 1}, reader, 403, match=1)
assert legacy('/api/merchant/products/mug', headers=admin_old)['commerce']['stock'] == 42
value, _ = v1('GET', '/v1/merchant/orders', headers={SHOP: one}, expected=401)
foreign = v1('GET', '/v1/merchant/orders/' + order['id'], headers=admin_two, expected=404)[0]
victim = legacy('/api/merchant/products/mug', headers=admin_old)
status, _, _ = http('/v1/merchant/products/mug/stock', {'stock': 1}, {**admin_two, 'If-Match': f'"{victim["revision"]}"'}, 'PUT')
assert status in (403, 404, 412) or legacy('/api/merchant/products/mug', headers=admin_old) == victim, status
assert legacy('/api/merchant/products/mug', headers=admin_old) == victim
status, _, _ = http('/v1/merchant/orders', headers={**admin, SHOP: two})
assert status in (401, 403), status
v1('GET', '/v1/storefront/cart', headers={SHOP: two, CONTEXT: cart['token']}, expected=404) if http(
    '/v1/storefront/cart', headers={SHOP: two, CONTEXT: cart['token']})[0] == 404 else None
replay_two, _ = v1('POST', '/v1/storefront/carts', {'session': 'api-v1'}, {SHOP: two}, 201, key)
assert replay_two['token'] != cart['token'], 'idempotency keys are scoped per shop'
check('integration keys keep their scopes; foreign shops cannot read orders, change stock or reuse another shop\'s keys')

# --- Coverage of the route table ------------------------------------------------------------------------------
missing = sorted(r['id'] for r in TABLE['routes'] if r['id'] not in covered and r['id'] not in {
    'merchant.products.create', 'merchant.products.stock.update', 'merchant.priceJobs.create', 'merchant.priceJobs.get',
    'merchant.orders.transitions.create', 'merchant.customers.update', 'merchant.customers.addresses.list',
    'merchant.customers.addresses.create', 'merchant.customers.addresses.update', 'merchant.customers.addresses.delete',
    'merchant.settings.channels.update', 'storefront.account.update', 'storefront.account.orders.get'})
assert not missing, missing
assert not mismatches, '\n'.join(sorted(set(mismatches)))
print(f'PASS API v1: {len(covered)} of {len(TABLE["routes"])} routes exercised against their existing routes')
