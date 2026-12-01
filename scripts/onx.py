#!/usr/bin/env python3
"""Real isolated PostgreSQL/HTTP onX suite: partner keys, onX 1.0.0 schema conformance, capture → ship → return, replay, events and tenant isolation."""
import concurrent.futures, json, os, pathlib, re, time, urllib.error, urllib.request, uuid
from testing.app_approval import consent

ROOT = pathlib.Path(__file__).resolve().parents[1]
SPEC = ROOT / 'fixtures/onx/1.0.0/schemas'
base = os.getenv('BASE_URL', 'http://127.0.0.1:8787')
suffix = uuid.uuid4().hex[:10]
password = 'Synthetic-onx-2026!'


def call(path, body=None, h=None, expected=200, method=None):
    req = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                 headers={'Content-Type': 'application/json', **(h or {})},
                                 method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            status, raw = r.status, r.read()
    except urllib.error.HTTPError as e:
        status, raw = e.code, e.read()
    ok = status in expected if isinstance(expected, tuple) else status == expected
    assert ok, (path, status, expected, raw.decode(errors='replace'))
    return json.loads(raw) if raw[:1] in (b'{', b'[') else raw


def register(label):
    return call('/api/auth/register', {'name': label, 'email': label + suffix + '@example.test', 'password': password,
                                       'workspaceId': label + '-' + suffix, 'workspaceName': label})


def headers(s):
    return {'Authorization': 'Bearer ' + s['token'], 'x-tenant': s['workspace']}


def validate(schema, value, path='$'):
    """The structural subset of JSON Schema draft-07 the onX schemas use, including their patterns."""
    kind = schema.get('type')
    kinds = kind if isinstance(kind, list) else [kind] if kind else []
    checks = {'object': lambda v: isinstance(v, dict), 'array': lambda v: isinstance(v, list),
              'string': lambda v: isinstance(v, str), 'boolean': lambda v: isinstance(v, bool),
              'integer': lambda v: isinstance(v, int) and not isinstance(v, bool),
              'number': lambda v: isinstance(v, (int, float)) and not isinstance(v, bool), 'null': lambda v: v is None}
    assert not kinds or any(checks[k](value) for k in kinds), (path, kind, value)
    if 'enum' in schema:
        assert value in schema['enum'], (path, value)
    if isinstance(value, str) and 'pattern' in schema:
        assert re.search(schema['pattern'], value), (path, schema['pattern'], value)
    if isinstance(value, (int, float)) and 'minimum' in schema:
        assert value >= schema['minimum'], (path, value)
    if isinstance(value, list) and isinstance(schema.get('items'), dict):
        for i, item in enumerate(value):
            validate(schema['items'], item, f'{path}[{i}]')
    if isinstance(value, dict):
        for key in schema.get('required', []):
            assert key in value, (path, 'missing', key)
        props = schema.get('properties', {})
        for key, item in value.items():
            if key in props:
                validate(props[key], item, f'{path}.{key}')
            else:
                assert schema.get('additionalProperties', True) is not False, (path, 'unknown', key)


def spec(name):
    return json.loads((SPEC / name).read_text())


owner = register('onx')
foreign = register('onxforeign')
h, fh = headers(owner), headers(foreign)
shop = owner['workspace']
chdata = {'name': {'en-GB': 'onX market', 'de-DE': 'onX-Markt'}, 'kind': 'marketplace', 'active': True,
          'visibility': 'public', 'locales': ['en-GB', 'de-DE'], 'productIds': []}
call('/api/automation/channels/onx_market', {'revision': 0, 'data': chdata}, h, method='PUT')
call('/api/automation/channels/onx_market', {'revision': 0, 'data': chdata}, fh, method='PUT')
returns_manifest = json.loads((ROOT / 'extensions/apps/returns-workspace/manifest.json').read_text())
call('/api/apps', consent({'manifest': returns_manifest}), h)
events = ['order.created', 'order.accepted', 'order.completed', 'order.cancelled', 'order.updated',
          'fulfillment.shipped', 'fulfillment.delivered']

# Studio: connecting validates capabilities, channel and language before any key exists.
for bad in [{'name': 'x', 'capabilities': []}, {'name': 'x', 'capabilities': ['admin']},
            {'name': 'x', 'capabilities': ['capture']},
            {'name': 'x', 'capabilities': ['capture'], 'salesChannelId': 'default', 'locale': 'de-DE'},
            {'name': 'x', 'capabilities': ['capture'], 'salesChannelId': 'onx_market', 'locale': 'fr-FR'},
            {'name': 'x', 'capabilities': ['read'], 'events': ['order.deleted']}]:
    call('/api/onx/partners', {**bad, 'expiresInDays': 1}, h, 400)
keys_before = len(call('/api/workspace/integrations', h=h)['elements'])
created = call('/api/onx/partners', {'name': 'Synthetic OMS', 'capabilities': ['read', 'fulfill', 'capture'],
                                     'events': events, 'salesChannelId': 'onx_market', 'locale': 'de-DE',
                                     'expiresInDays': 1}, h)
partner = created['partner']
assert created['endpoint'] == '/onx/mcp' and created['key'].startswith('rac_') and created['workspace'] == shop
assert len(call('/api/workspace/integrations', h=h)['elements']) == keys_before + 1
key_entry = next(k for k in call('/api/workspace/integrations', h=h)['elements'] if k['id'] == partner['keyId'])
assert sorted(key_entry['permissions']) == ['catalog.read', 'customers.pii', 'orders.read', 'orders.write', 'payments.manage'], key_entry
reader = call('/api/onx/partners', {'name': 'Synthetic ERP', 'capabilities': ['read'], 'events': ['order.created'],
                                    'expiresInDays': 1}, h)
ph = {'Authorization': 'Bearer ' + created['key'], 'x-tenant': shop}
rh = {'Authorization': 'Bearer ' + reader['key'], 'x-tenant': shop}
assert all(p['id'] != partner['id'] for p in call('/api/onx/partners', h=fh)['partners'])
call('/api/onx/partners/' + partner['id'], {'revision': partner['revision'], 'active': False}, fh, 404, 'PUT')
print('PASS Studio connects partners with exactly their capability rights; invalid settings create no key')


def rpc(method, params=None, hh=ph, expected=200):
    return call('/onx/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params or {}}, hh, expected)


def tool(name, args, hh=ph):
    result = rpc('tools/call', {'name': name, 'arguments': args}, hh)
    assert 'result' in result, result
    body = result['result']['structuredContent']
    assert json.loads(result['result']['content'][0]['text']) == body
    return body


init = rpc('initialize', {'protocolVersion': '2025-11-25', 'capabilities': {}, 'clientInfo': {'name': 'onx-suite', 'version': '1'}})
assert init['result']['serverInfo']['name'] == 'veyndo-onx' and 'tools' in init['result']['capabilities']
assert rpc('ping')['result'] == {}
tools = {t['name']: t for t in rpc('tools/list')['result']['tools']}
standard = ['create-sales-order', 'update-order', 'cancel-order', 'fulfill-order', 'create-return', 'get-orders',
            'get-customers', 'get-products', 'get-product-variants', 'get-inventory', 'get-fulfillments', 'get-returns']
for name in standard:
    published = spec('tool-inputs/' + name + '.json')
    published.pop('$schema', None)
    assert tools[name]['inputSchema'] == published, name
assert {'x-veyndo-get-events', 'x-veyndo-ack-events'} <= set(tools)
assert rpc('tools/call', {'name': 'get-orders', 'arguments': {'unknownFilter': 1}})['error']['code'] == -32602
assert rpc('tools/call', {'name': 'no-such-tool', 'arguments': {}})['error']['code'] == -32602
assert rpc('resources/subscribe')['error']['code'] == -32601
missing = tool('update-order', {'id': 'x', 'updates': {}})
assert missing['success'] is False and missing['error']['code'] == 5001 and missing['error']['retryable'] is False
print('PASS MCP handshake; tools/list publishes the vendored onX 1.0.0 input schemas; unknown fields and tools are refused')

def stock_now():
    return {p: call('/store-api/product/' + p, h={'x-tenant': shop})['product']['stock'] for p in ('lamp', 'mug')}


def stock_becomes(expected):
    """Public product reads follow committed stock once their cache is invalidated."""
    for _ in range(100):
        current = stock_now()
        if current == expected:
            return
        time.sleep(.1)
    raise AssertionError(('stock', current, expected))


stock = stock_now()
order = {
    'externalId': 'SO-' + suffix, 'name': 'SO157', 'currency': 'EUR', 'paymentStatus': 'paid', 'orderSource': 'synthetic-channel',
    'giftNote': 'Happy birthday',
    'customer': {'id': 'c1', 'email': 'buyer-' + suffix + '@example.test', 'tenantId': 'not-trusted',
                 'createdAt': '2026-12-01T10:00:00Z', 'updatedAt': '2026-12-01T10:00:00Z'},
    'shippingAddress': {'firstName': 'Max', 'lastName': 'Muster', 'address1': 'Weg 1', 'city': 'Berlin',
                        'zipCodeOrPostalCode': '10115', 'country': 'DE', 'locationIdentifier': 'store-7'},
    'lineItems': [
        {'sku': 'lamp', 'quantity': 2, 'unitPrice': 19.99, 'unitDiscount': 2, 'totalPrice': 35.98,
         'customFields': [{'name': 'veyndo:taxRate', 'value': '19'}, {'name': 'veyndo:taxAmount', 'value': '5.74'}]},
        {'sku': 'mug', 'quantity': 1, 'totalPrice': 10.7,
         'customFields': [{'name': 'veyndo:taxRate', 'value': '7'}, {'name': 'veyndo:taxAmount', 'value': '0.70'}]}],
    'subTotalPrice': 46.68, 'shippingPrice': 4.9, 'orderTax': 7.22, 'totalPrice': 51.58,
    'customFields': [{'name': 'veyndo:shippingTaxRate', 'value': '19'}, {'name': 'veyndo:shippingTaxAmount', 'value': '0.78'}]}
validate(spec('tool-inputs/create-sales-order.json'), {'order': order})
capture = tool('create-sales-order', {'order': order})
assert capture['success'] and capture['replayed'] is False, capture
onx = capture['order']
validate(spec('order.json'), onx)
assert onx['externalId'] == order['externalId'] and onx['totalPrice'] == 51.58 and onx['orderTax'] == 7.22
assert onx['status'] == 'placed' and onx['paymentStatus'] == 'captured' and onx['tenantId'] == shop
assert {l['sku']: l['quantity'] for l in onx['lineItems']} == {'lamp': 2, 'mug': 1}
for field in ('order.giftNote', 'order.name', 'order.shippingAddress.locationIdentifier', 'order.customer'):
    assert field in capture['unsupportedFields'], (field, capture['unsupportedFields'])
native = call('/api/merchant/orders/' + onx['id'], h=h)
assert native['money']['minor'] == 5158 and native['payment']['externallyPaid'] is True
assert native['external']['partnerId'] == partner['id'] and native['external']['unsupported']['order.giftNote'] == 'Happy birthday'
stock_becomes({'lamp': stock['lamp'] - 2, 'mug': stock['mug'] - 1})
with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
    replays = list(pool.map(lambda _: tool('create-sales-order', {'order': order}), range(4)))
assert all(r['order']['id'] == onx['id'] and r['replayed'] for r in replays)
stock_becomes({'lamp': stock['lamp'] - 2, 'mug': stock['mug'] - 1})
changed = tool('create-sales-order', {'order': {**order, 'totalPrice': 51.59, 'shippingPrice': 4.91}})
assert changed['success'] is False and changed['error']['code'] in (2001, 4001), changed
for broken, field in [({'orderTax': 7.21}, 'order.orderTax'), ({'paymentStatus': 'pending'}, 'order.paymentStatus'),
                      ({'lineItems': [{**order['lineItems'][0], 'sku': 'missing-' + suffix}]}, 'order.lineItems[0].sku'),
                      ({'lineItems': [{**order['lineItems'][0], 'unitPrice': 19.995}]}, 'order.lineItems[0].unitPrice'),
                      ({'orderDiscount': 1}, 'order.orderDiscount')]:
    refused = tool('create-sales-order', {'order': {**order, 'externalId': 'bad-' + uuid.uuid4().hex[:8], **broken}})
    assert refused['success'] is False and refused['error']['code'] == 2001 and field in refused['error']['message'], (broken, refused)
too_many = tool('create-sales-order', {'order': {**order, 'externalId': 'stock-' + suffix, 'lineItems': [
    {**order['lineItems'][1], 'quantity': 9999}], 'subTotalPrice': 10.7, 'totalPrice': 15.6, 'orderTax': 1.48}})
assert too_many['success'] is False and too_many['error']['details']['originalError'] == 'CONFLICT', too_many
stock_becomes({'lamp': stock['lamp'] - 2, 'mug': stock['mug'] - 1})
print('PASS create-sales-order books the exact paid snapshot once (stock, money, kept fields); replays and refusals change nothing')

page = tool('get-orders', {'externalIds': [order['externalId']]})
assert [o['id'] for o in page['orders']] == [onx['id']]
validate(spec('order.json'), page['orders'][0])
assert tool('get-orders', {'ids': [onx['id']], 'includeLineItems': False})['orders'][0]['lineItems'] == []
assert tool('get-orders', {'statuses': ['cancelled'], 'externalIds': [order['externalId']]})['orders'] == []
assert tool('get-orders', {'createdAtMin': '2999-01-01T00:00:00Z'})['orders'] == []
assert tool('get-orders', {'pageSize': 1, 'skip': 0})['orders'][0]['id'] == onx['id']
assert tool('get-orders', {'createdAtMin': '2026-12-01'})['error']['code'] == 2001
assert tool('get-orders', {'pageSize': 101})['error']['code'] == 2001
inventory = tool('get-inventory', {'skus': ['lamp', 'mug', 'missing-' + suffix]})['inventory']
for item in inventory:
    validate(spec('inventory.json'), item)
assert {i['sku']: i['available'] for i in inventory} == {'lamp': stock['lamp'] - 2, 'mug': stock['mug'] - 1}
assert tool('get-inventory', {'skus': ['lamp'], 'locationIds': ['warehouse-2']})['inventory'] == []
print('PASS get-orders and get-inventory conform to the onX entity schemas and filter, page and refuse exactly')

partial = tool('fulfill-order', {'orderId': onx['id'], 'lineItems': [{'sku': 'lamp', 'quantity': 1}], 'trackingNumbers': ['P-' + suffix]})
assert partial['success'] is False and partial['error']['code'] in (2001, 4001), partial
two = tool('fulfill-order', {'orderId': onx['id'], 'lineItems': [{'sku': 'lamp', 'quantity': 2}, {'sku': 'mug', 'quantity': 1}], 'trackingNumbers': ['A', 'B']})
assert two['error']['code'] == 2001
ship_args = {'orderId': onx['id'], 'lineItems': [{'sku': 'lamp', 'quantity': 2}, {'sku': 'mug', 'quantity': 1}],
             'trackingNumbers': ['TRACK-' + suffix], 'shippingCarrier': 'Synthetic Parcel'}
validate(spec('tool-inputs/fulfill-order.json'), ship_args)
shipped = tool('fulfill-order', ship_args)
assert shipped['success'], shipped
validate(spec('fulfillment.json'), shipped['fulfillment'])
assert shipped['fulfillment']['trackingNumbers'] == ['TRACK-' + suffix] and shipped['fulfillment']['status'] == 'shipped'
assert 'shippingCarrier' in shipped['unsupportedFields']
assert tool('fulfill-order', ship_args) == shipped
native = call('/api/merchant/orders/' + onx['id'], h=h)
assert native['deliveries'][0]['state'] == 'shipped' and native['deliveries'][0]['trackingCode'] == 'TRACK-' + suffix
again = tool('fulfill-order', {**ship_args, 'trackingNumbers': ['OTHER-' + suffix]})
assert again['success'] is False and again['error']['details']['originalError'] == 'CONFLICT'
fulfillments = tool('get-fulfillments', {'orderIds': [onx['id']]})['fulfillments']
assert [f['id'] for f in fulfillments] == [shipped['fulfillment']['id']]
assert tool('get-fulfillments', {'ids': [shipped['fulfillment']['id']]})['fulfillments'][0]['orderId'] == onx['id']
print('PASS fulfill-order ships through the native delivery transition once, with tracking; repeats replay, conflicts are refused')

return_args = {'return': {'externalId': 'RMA-' + suffix, 'returnNumber': 'RET-' + suffix, 'orderId': onx['id'], 'outcome': 'refund',
                          'returnLineItems': [{'orderLineItemId': 'lamp', 'sku': 'lamp', 'quantityReturned': 1, 'returnReason': 'defective'}]}}
validate(spec('tool-inputs/create-return.json'), return_args)
too_much = tool('create-return', {'return': {**return_args['return'], 'externalId': 'RMA-x' + suffix,
                                             'returnLineItems': [{'orderLineItemId': 'lamp', 'sku': 'lamp', 'quantityReturned': 3, 'returnReason': 'defective'}]}})
assert too_much['success'] is False and too_much['error']['code'] == 2001
created_return = tool('create-return', return_args)
assert created_return['success'], created_return
validate(spec('return.json'), created_return['return'])
assert tool('create-return', return_args) == created_return
conflict = tool('create-return', {'return': {**return_args['return'], 'outcome': 'exchange'}})
assert conflict['success'] is False and conflict['error']['details']['originalError'] == 'CONFLICT'
cases = call('/api/apps/returns_workspace/actions/list_entries', {'filter': {'order_id': onx['id']}}, h)['elements']
assert len(cases) == 1 and cases[0]['status'] == 'new' and cases[0]['id'] == created_return['return']['id']
listed = tool('get-returns', {'orderIds': [onx['id']]})['returns']
assert len(listed) == 1 and listed[0]['returnLineItems'][0]['quantityReturned'] == 1 and listed[0]['outcome'] == 'refund'
validate(spec('return.json'), listed[0])
call('/api/apps/returns_workspace/actions/save_entries', {'id': cases[0]['id'], 'revision': cases[0]['revision'],
     'fields': {'order_id': onx['id'], 'title': cases[0]['title'], 'status': 'review'}}, h)
assert tool('get-returns', {'statuses': ['review']})['returns'][0]['id'] == cases[0]['id']
print('PASS create-return opens one Returns workspace case for shipped quantities; get-returns follows its native status')

cancel = tool('cancel-order', {'orderId': onx['id'], 'reason': 'customer request'})
assert cancel['success'] is False and cancel['error']['details']['originalError'] == 'CONFLICT', cancel
assert call('/api/merchant/orders/' + onx['id'], h=h)['state'] == 'placed'
assert tool('cancel-order', {'orderId': onx['id'], 'lineItems': [{'sku': 'lamp', 'quantity': 1}]})['error']['code'] == 2001
second = tool('create-sales-order', {'order': {**order, 'externalId': 'SO2-' + suffix}})
assert second['success'] and second['order']['id'] != onx['id']
print('PASS cancel-order keeps the native money rule: an order paid at the channel is not cancelled without a refund')


def events_until(kinds, hh=ph):
    seen = []
    for _ in range(150):
        seen += tool('x-veyndo-get-events', {'limit': 100}, hh)['events']
        if kinds <= {e['type'] for e in seen}:
            return seen
        time.sleep(.1)
    raise AssertionError(('Events did not arrive', kinds, seen))


got = events_until({'order.created', 'fulfillment.shipped'})
assert all(e['orderId'] in (onx['id'], second['order']['id']) for e in got)
created_event = next(e for e in got if e['type'] == 'order.created' and e['orderId'] == onx['id'])
# Unacknowledged events are handed out again: a lost response loses nothing.
again = tool('x-veyndo-get-events', {'limit': 100})['events']
assert created_event['eventId'] in [e['eventId'] for e in again]
ack = tool('x-veyndo-ack-events', {'eventIds': sorted({e['eventId'] for e in got + again})})
assert ack['acknowledged'] >= 2
assert tool('x-veyndo-ack-events', {'eventIds': [created_event['eventId']]})['acknowledged'] == 0
assert created_event['eventId'] not in [e['eventId'] for e in tool('x-veyndo-get-events', {})['events']]
log = call('/api/onx/partners/' + partner['id'] + '/events', h=h)['events']
logged = next(e for e in log if e['eventId'] == created_event['eventId'])
assert logged['state'] == 'acknowledged' and logged['attempts'] >= 2
call('/api/onx/partners/' + partner['id'] + '/events/' + created_event['eventId'] + '/redeliver', {}, h)
redelivered = tool('x-veyndo-get-events', {'limit': 100})['events']
assert created_event['eventId'] in [e['eventId'] for e in redelivered]
reader_events = events_until({'order.created'}, rh)
assert {e['type'] for e in reader_events} == {'order.created'}
call('/api/onx/partners/' + partner['id'] + '/events/' + created_event['eventId'] + '/redeliver', {}, fh, 404)
print('PASS subscribed outbox events queue once per partner; hand-out until acknowledgement, idempotent ack and Studio redelivery')

assert tool('create-sales-order', {'order': {**order, 'externalId': 'R-' + suffix}}, rh)['error']['details']['originalError'] == 'FORBIDDEN'
assert tool('fulfill-order', ship_args, rh)['error']['details']['originalError'] == 'FORBIDDEN'
assert 'not enabled' in {t['name']: t for t in rpc('tools/list', hh=rh)['result']['tools']}['create-sales-order']['description']
assert tool('get-orders', {'ids': [onx['id']]}, rh)['orders'][0]['id'] == onx['id']
rpc('tools/list', hh=h, expected=403)
rpc('tools/list', hh=fh, expected=403)
rpc('tools/list', hh={'x-tenant': shop}, expected=401)
rpc('tools/list', hh={**ph, 'x-tenant': foreign['workspace']}, expected=403)
foreign_partner = call('/api/onx/partners', {'name': 'Foreign OMS', 'capabilities': ['read', 'fulfill'], 'events': events, 'expiresInDays': 1}, fh)
fph = {'Authorization': 'Bearer ' + foreign_partner['key'], 'x-tenant': foreign['workspace']}
assert tool('get-orders', {'ids': [onx['id']]}, fph)['orders'] == []
assert tool('fulfill-order', {**ship_args, 'trackingNumbers': ['F']}, fph)['error']['details']['originalError'] == 'NOT_FOUND'
assert tool('cancel-order', {'orderId': second['order']['id']}, fph)['error']['details']['originalError'] == 'NOT_FOUND'
assert tool('x-veyndo-get-events', {}, fph)['events'] == []
assert call('/api/merchant/orders/' + second['order']['id'], h=h)['state'] == 'placed'
print('PASS capabilities, personal sessions, foreign keys and foreign partners are refused; foreign orders stay invisible and unchanged')

current = next(p for p in call('/api/onx/partners', h=h)['partners'] if p['id'] == partner['id'])
call('/api/onx/partners/' + partner['id'], {'revision': current['revision'], 'active': False}, h, method='PUT')
rpc('tools/list', expected=403)
call('/api/onx/partners/' + partner['id'], {'revision': current['revision'], 'active': True}, h, 409, 'PUT')
call('/api/onx/partners/' + partner['id'], {'revision': current['revision'] + 1, 'active': True}, h, method='PUT')
assert rpc('tools/list')['result']['tools']
call('/api/onx/partners/' + partner['id'], h=h, method='DELETE')
rpc('tools/list', expected=401)
assert all(k['id'] != partner['keyId'] for k in call('/api/workspace/integrations', h=h)['elements'])
assert call('/api/onx/partners/' + partner['id'] + '/events', h=h)['events']
print('PASS pause, stale-revision refusal, resume and revocation take effect on the next onX call; the event log remains')
