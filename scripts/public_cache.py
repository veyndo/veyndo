#!/usr/bin/env python3
"""Two real Rust replicas test the public response cache: shop/channel/language/currency isolation,
private bypass, ETag/304, committed-notice invalidation, the 5-second freshness bound and origin fallback."""
from testing.database import psql
from testing.runtime import ROOT, serve, stop
import gzip
import json
import os
import socket
import subprocess
import time
import urllib.error
import urllib.request
import uuid

env = dict(os.environ)
env['PROCESS_ROLE'] = 'http'
run = uuid.uuid4().hex[:8]
shop_a, shop_b = 'cache-a-' + run, 'cache-b-' + run
FRESH = 5.0


def sql(text):
    return subprocess.check_output(psql(env['TEST_DB_CONTAINER'], 'commerce', env['TEST_DATABASE'], '-qAt', '-v', 'ON_ERROR_STOP=1'),
                                   input=text, text=True).strip()


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def http(base, path, body=None, headers=None, method=None, tenant=shop_a):
    """Status, headers and raw body; `tenant=None` sends no shop header."""
    h = {'Content-Type': 'application/json', **({'x-tenant': tenant} if tenant else {}), **(headers or {})}
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(), headers=h, method=method)
    try:
        with urllib.request.urlopen(request, timeout=30) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def call(base, path, body=None, headers=None, method=None, expected=200, tenant=shop_a):
    status, _, raw = http(base, path, body, headers, method, tenant)
    assert status == expected, (path, status, raw[:300])
    return json.loads(raw) if raw else None


def start(label, extra=None):
    current = {**env, **(extra or {})}
    current['BASE_URL'] = f'http://127.0.0.1:{port()}'
    current['BIND_ADDR'] = current['BASE_URL'][7:]
    path = ROOT / ('artifacts/public-cache-' + label + '.log')
    path.parent.mkdir(exist_ok=True)
    log = path.open('w')
    return serve(current, current['BASE_URL'], log), log, current['BASE_URL']


def close(server):
    stop(server[0])
    server[1].close()


def listening(base, timeout=10):
    """Waits until the replica's change listener is connected and the cache serves hits."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        http(base, '/store-api/product/mug')
        if http(base, '/store-api/product/mug')[1]['x-veyndo-cache'] == 'hit':
            return
        time.sleep(.1)
    raise AssertionError('Cache never became usable: ' + base)


def eventually(check, bound, what):
    """Seconds until `check()` holds; fails beyond `bound`."""
    started = time.monotonic()
    while True:
        if check():
            return time.monotonic() - started
        if time.monotonic() - started > bound:
            raise AssertionError(f'{what} not visible within {bound}s')
        time.sleep(.05)


def name(product):
    value = product['product']['name']
    return value if isinstance(value, str) else json.dumps(value, sort_keys=True)


first, second = start('first'), start('second')
disabled = None
try:
    owners = {}
    for shop in (shop_a, shop_b):
        owners[shop] = call(first[2], '/api/auth/register', {'workspaceId': shop, 'workspaceName': 'Cache fixture ' + shop,
            'email': shop + '@example.test', 'name': 'Synthetic owner', 'password': 'Synthetic-2026-cache!Aa1'}, tenant=None)
    merchant = {shop: {'Authorization': 'Bearer ' + owners[shop]['token']} for shop in owners}
    for server in (first, second):
        listening(server[2])
    detail = '/store-api/product/mug'

    # 1. HTTP semantics: miss then hit, weak ETag, edge policy, surrogate keys, 304 on a matching validator.
    status, h1, body1 = http(first[2], detail, headers={'x-commerce-locale': 'en-GB'})
    status2, h2, body2 = http(first[2], detail, headers={'x-commerce-locale': 'en-GB'})
    assert status == status2 == 200 and h1['x-veyndo-cache'] == 'miss' and h2['x-veyndo-cache'] == 'hit', (h1, h2)
    assert body1 == body2 and h1['ETag'] == h2['ETag'] and h1['ETag'].startswith('W/"')
    assert h2['Cache-Control'] == 'public, max-age=0, s-maxage=2, stale-while-revalidate=3'
    for name_ in ('x-tenant', 'x-commerce-locale', 'x-commerce-currency', 'sw-context-token', 'authorization'):
        assert name_ in h2['Vary'].lower(), name_
    assert f't:{shop_a}:all' in h2['Surrogate-Key'] and f't:{shop_a}:product:mug' in h2['Surrogate-Key']
    assert h2['Cache-Tag'] == h2['Surrogate-Key'].replace(' ', ',')
    status, h304, raw = http(first[2], detail, headers={'x-commerce-locale': 'en-GB', 'If-None-Match': h2['ETag']})
    assert status == 304 and raw == b'' and h304['ETag'] == h2['ETag'] and 'public' in h304['Cache-Control']
    status, _, raw = http(first[2], detail, headers={'x-commerce-locale': 'en-GB', 'If-None-Match': 'W/"other"'})
    assert status == 200 and raw == body1
    # The ETag of the other replica's independently rendered copy is the same validator.
    status, h_other, _ = http(second[2], detail, headers={'x-commerce-locale': 'en-GB', 'If-None-Match': h2['ETag']})
    assert status == 304, status
    status, hz, rawz = http(first[2], detail, headers={'x-commerce-locale': 'en-GB', 'Accept-Encoding': 'gzip'})
    assert hz.get('Content-Encoding') in (None, 'gzip') and (gzip.decompress(rawz) if hz.get('Content-Encoding') else rawz) == body1
    nav = http(first[2], '/store-api/navigation')
    nav = http(first[2], '/store-api/navigation')
    assert nav[0] == 200 and nav[1]['x-veyndo-cache'] == 'hit' and 's-maxage=30' in nav[1]['Cache-Control']
    status, hl1, _ = http(first[2], '/store-api/product', {'limit': 3})
    status, hl2, _ = http(first[2], '/store-api/product', {'limit': 3})
    status, hl3, _ = http(first[2], '/store-api/product', {'limit': 4})
    assert hl1['x-veyndo-cache'] == 'miss' and hl2['x-veyndo-cache'] == 'hit' and hl3['x-veyndo-cache'] == 'miss'
    print('PASS public reads hit after the first render with weak ETags, 304 revalidation, edge Cache-Control, Vary and surrogate keys')

    # 2. Isolation: shop, channel, language and currency are separate representations; private reads bypass.
    edited = call(first[2], '/api/merchant/products/mug', headers=merchant[shop_a])
    edited['translations']['en']['name'] = 'Cache A mug ' + run
    call(first[2], '/api/merchant/products/mug', edited, merchant[shop_a], 'PUT')
    a_name = name(call(first[2], detail, headers={'x-commerce-locale': 'en-GB'}))
    assert 'Cache A mug' in a_name, a_name
    for server in (first, second):
        for _ in range(3):
            b = call(server[2], detail, headers={'x-commerce-locale': 'en-GB'}, tenant=shop_b)
            assert 'Cache A mug' not in name(b), name(b)
    basis = call(first[2], '/api/merchant/commerce', headers=merchant[shop_a])
    if 'USD' not in basis['data']['currencies']['enabled']:
        basis['data']['currencies']['enabled'].append('USD')
        basis['data']['currencies']['definitions'].append({'code': 'USD', 'scale': 2, 'rate': '1.25', 'strategy': 'automatic'})
        call(first[2], '/api/merchant/commerce', basis, merchant[shop_a], 'PUT')
    prices = {}
    for currency in ('EUR', 'USD', 'EUR', 'USD'):
        _, h, raw = http(second[2], '/store-api/product', {'limit': 2}, {'x-commerce-currency': currency})
        page = json.loads(raw)
        assert page['currencyContext']['code'] == currency and all(e['currency'] == currency for e in page['elements'])
        prices.setdefault(currency, []).append((h['x-veyndo-cache'], [e['price'] for e in page['elements']]))
    assert prices['EUR'][0][1] == prices['EUR'][1][1] and prices['EUR'][1][0] == 'hit'
    assert prices['USD'][0][1] != prices['EUR'][0][1] and prices['USD'][1][0] == 'hit'
    languages = {}
    for locale in ('en-GB', 'de-DE', 'en-GB', 'de-DE'):
        _, h, raw = http(second[2], detail, headers={'x-commerce-locale': locale})
        languages.setdefault(locale, []).append((h['x-veyndo-cache'], json.loads(raw)['locale'] if 'locale' in json.loads(raw) else locale))
    assert languages['de-DE'][0][0] == 'miss' and languages['de-DE'][1][0] == 'hit'
    channel = {'name': {'en': 'Secondary', 'de': 'Zweiter', 'es': 'Segundo', 'fr': 'Second'},
               'kind': 'storefront', 'active': True, 'locales': ['en-GB', 'de-DE', 'es-ES', 'fr-FR'], 'productIds': []}
    call(first[2], '/api/automation/channels/secondary', {'revision': 0, 'data': channel}, merchant[shop_a], 'PUT')
    _, hc, _ = http(second[2], detail, headers={'x-commerce-locale': 'en-GB', 'sw-sales-channel-id': 'secondary'})
    assert hc['x-veyndo-cache'] == 'miss'
    cart = call(second[2], '/store-api/checkout/cart', {'session': uuid.uuid4().hex})
    for private in ({'sw-context-token': cart['token']}, merchant[shop_a], {'Cookie': '__Host-veyndo-session=' + 'a' * 32},
                    {'x-customer-token': 'x' * 32}):
        status, hp, _ = http(second[2], detail, headers=private)
        assert hp['x-veyndo-cache'] == 'bypass' and 'public' not in hp.get('Cache-Control', ''), (private.keys(), status, dict(hp))
        assert 'Surrogate-Key' not in hp and 'ETag' not in hp
    # A shop header that does not exist never reaches a cached representation.
    status, hx, _ = http(second[2], detail, tenant='cache-missing-' + run)
    assert status >= 400 and hx.get('x-veyndo-cache') != 'hit'
    print('PASS no cross-shop, cross-channel, cross-language or cross-currency hits; carts, customers, merchants and shop cookies bypass')

    # 3. Invalidation: committed events reach both replicas; sales and stock do not drop content.
    for server in (first, second):
        call(server[2], detail, headers={'x-commerce-locale': 'en-GB'})
        http(server[2], '/store-api/navigation')
        assert http(server[2], '/store-api/navigation')[1]['x-veyndo-cache'] == 'hit'
    edited = call(first[2], '/api/merchant/products/mug', headers=merchant[shop_a])
    edited['translations']['en']['name'] = 'Renamed mug ' + run
    edited['commerce']['price'] = edited['commerce']['price'] + 3
    call(first[2], '/api/merchant/products/mug', edited, merchant[shop_a], 'PUT')
    # The writing replica sees its own write at once; the other one through the committed notice.
    assert 'Renamed mug' in name(call(first[2], detail, headers={'x-commerce-locale': 'en-GB'}))
    seen = eventually(lambda: 'Renamed mug' in name(call(second[2], detail, headers={'x-commerce-locale': 'en-GB'})), FRESH, 'product edit')
    print(f'PASS product edits are visible on the writing replica immediately and on the other replica after {seen*1000:.0f} ms')
    for server in (first, second):
        assert http(server[2], '/store-api/navigation')[1]['x-veyndo-cache'] == 'hit', 'a product edit dropped navigation'
    # A sale: stock changes, descriptions stay cached until the freshness bound.
    call(second[2], detail, headers={'x-commerce-locale': 'en-GB'})
    stock = call(second[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock']
    shopper = {'sw-context-token': cart['token']}
    call(second[2], '/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'mug', 'quantity': 1}]}, shopper)
    call(second[2], '/store-api/checkout/order', {}, {**shopper, 'Idempotency-Key': uuid.uuid4().hex})
    _, hs, raw = http(second[2], detail, headers={'x-commerce-locale': 'en-GB'})
    if hs['x-veyndo-cache'] == 'hit':
        assert json.loads(raw)['product']['stock'] == stock
    assert http(second[2], '/store-api/navigation')[1]['x-veyndo-cache'] == 'hit', 'a sale dropped navigation'
    # A request with `Cache-Control: no-cache` (hard reload) reads and refreshes from the source.
    status, hn, raw = http(second[2], detail, headers={'x-commerce-locale': 'en-GB', 'Cache-Control': 'no-cache'})
    assert hn['x-veyndo-cache'] == 'miss' and json.loads(raw)['product']['stock'] == stock - 1
    eventually(lambda: call(second[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock'] == stock - 1,
               FRESH + .5, 'stock after a sale')
    print('PASS a sale leaves navigation and content cached; public stock is bounded-stale (<= 5 s), checkout used the source')
    # Merchant writes without their own event (a category) reach every replica.
    http(second[2], '/store-api/navigation')
    category = {'active': True, 'visible': True, 'type': 'page',
                'translations': {l: {'name': 'Cache category ' + run, 'description': '', 'slug': 'cache-' + run + '-' + l}
                                 for l in ['en', 'de', 'fr', 'es']}}
    call(first[2], '/api/merchant/categories', {'revision': None, 'parentId': 'catalog-root', 'position': 0, 'data': category},
         merchant[shop_a], 'POST')
    assert ('Cache category ' + run).encode() in http(first[2], '/store-api/navigation')[2]
    seen = eventually(lambda: ('Cache category ' + run).encode() in http(second[2], '/store-api/navigation')[2], FRESH,
                      'category without an event')
    print(f'PASS merchant writes without their own event (categories) reach the other replica after {seen*1000:.0f} ms')
    # GraphQL: anonymous catalogue queries share the cache; merchant GraphQL reads keep it, its writes renew it everywhere.
    tree = {'query': '{ navigation { elements { name } } }'}
    for server in (first, second):
        http(server[2], '/graphql', tree)
        assert http(server[2], '/graphql', tree)[1]['x-veyndo-cache'] == 'hit'
    assert http(second[2], '/graphql', {'query': '{ cart { id } }'})[1]['x-veyndo-cache'] == 'bypass'
    call(first[2], '/api/graphql', {'query': '{ categories(input: {search: "Cache"}) { elements { id } } }'}, merchant[shop_a])
    assert http(second[2], '/graphql', tree)[1]['x-veyndo-cache'] == 'hit', 'a merchant GraphQL read dropped public reads'
    created = call(first[2], '/api/graphql', {'query': 'mutation($c: JSON!) { categoryCreate(category: $c) }', 'variables': {'c': {
        'parentId': 'catalog-root', 'position': 1, 'data': {**category, 'translations': {
            l: {'name': 'GraphQL category ' + run, 'description': '', 'slug': 'graphql-' + run + '-' + l} for l in ['en', 'de', 'fr', 'es']}}}}},
        merchant[shop_a])
    assert not created.get('errors'), created
    seen = eventually(lambda: ('GraphQL category ' + run).encode() in http(second[2], '/graphql', tree)[2], FRESH,
                      'category created through GraphQL')
    print(f'PASS GraphQL public queries are cached; a GraphQL merchant write reaches the other replica after {seen*1000:.0f} ms')
    # Configuration: direct SQL without an event is exact through the per-read version probe.
    for server in (first, second):
        call(server[2], detail)
        assert http(server[2], detail)[1]['x-veyndo-cache'] == 'hit'
    sql(f"UPDATE commerce_settings SET data=jsonb_set(data,'{{taxes,0,rates,DE}}','21') WHERE tenant='{shop_a}';")
    for server in (first, second):
        assert call(server[2], detail)['product']['tax_rate'] == 21
    print('PASS configuration changes (including direct SQL) are a new key on every replica at once')
    # Direct catalogue SQL emits nothing: the freshness bound still applies.
    before = call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock']
    sql(f"UPDATE products SET stock=stock+7 WHERE tenant='{shop_a}' AND id='mug';")
    waited = eventually(lambda: call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock'] == before + 7,
                        FRESH + .5, 'direct SQL catalogue change')
    print(f'PASS changes without any event are visible within the {FRESH:.0f} s freshness bound ({waited:.2f} s)')

    # 4. Failure: lost notices make the cache step aside; a disabled cache serves identical origin bodies.
    call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})
    assert http(first[2], detail, headers={'x-commerce-locale': 'en-GB'})[1]['x-veyndo-cache'] == 'hit'
    killed = sql("SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity WHERE datname=current_database() AND query ILIKE 'LISTEN%';")
    assert int(killed) >= 1, killed
    before = call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock']
    sql(f"UPDATE products SET stock=stock+5 WHERE tenant='{shop_a}' AND id='mug';")
    waited = eventually(lambda: call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock'] == before + 5,
                        2.5, 'change after listener loss')
    listening(first[2])
    assert call(first[2], detail, headers={'x-commerce-locale': 'en-GB'})['product']['stock'] == before + 5
    print(f'PASS a lost listener drops and bypasses the cache ({waited:.2f} s) and resumes caching after reconnect')
    disabled = start('disabled', {'PUBLIC_RESPONSE_CACHE': 'false'})
    for path, body in ((detail, None), ('/store-api/product', {'limit': 3}), ('/store-api/navigation', None)):
        expected = http(second[2], path, body)[2]
        for _ in range(2):
            status, hd, raw = http(disabled[2], path, body)
            assert status == 200 and hd['x-veyndo-cache'] == 'bypass' and json.loads(raw) == json.loads(expected), path
    print('PASS a disabled cache serves the origin with identical bodies')
finally:
    for server in (first, second, disabled):
        if server:
            close(server)
