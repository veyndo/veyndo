#!/usr/bin/env python3
"""Reorder between two shops of one installation: the supplier answers as its own open storefront, in its own database scope, and the buying shop reads nothing the link does not grant. No real order, money or provider."""
import copy
import json
import os
import subprocess
import urllib.error
import urllib.request
import uuid

from testing.database import psql, target

BASE = os.environ['BASE_URL']
TAG = uuid.uuid4().hex[:9]


def call(path, body=None, headers=None, method=None, expected=200):
    request = urllib.request.Request(BASE + path, None if body is None else json.dumps(body).encode(),
                                     {'Content-Type': 'application/json', **(headers or {})}, method=method)
    try:
        response = urllib.request.urlopen(request, timeout=45)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        value = json.loads(response.read() or b'null')
        assert response.status == expected, (path, response.status, expected, value)
        return value


def register(name):
    made = call('/api/auth/register', {'workspaceId': f'{name}-{TAG}', 'workspaceName': name, 'name': 'Trade owner',
                                       'email': f'{name}-{TAG}@example.test', 'password': 'Synthetic-trade-2026!'})
    return made['workspace'], {'x-tenant': made['workspace'], 'Authorization': 'Bearer ' + made['token']}


def product(owner, number, price, stock):
    draft = {'id': str(uuid.uuid4()), 'revision': 0, 'extra': {},
             'catalog': {'active': True, 'parentId': None, 'productNumber': number, 'options': {}, 'categoryIds': []},
             'commerce': {'price': price, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                          'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
             'translations': {'en': {'name': number, 'description': 'Synthetic trade article'}}}
    call('/api/merchant/products', draft, owner)
    return draft['id']


buyer, buyer_owner = register('trade-buyer')
supplier, supplier_owner = register('trade-supplier')
wanted = product(buyer_owner, 'SHELF-LAMP', 60, 3)
source = product(supplier_owner, 'FACTORY-LAMP', 40, 500)
hidden = product(supplier_owner, 'FACTORY-SECRET', 77, 500)


def supply(ceiling, *links):
    saved = call('/api/merchant/commerce', headers=buyer_owner)
    data = copy.deepcopy(saved['data'])
    data['supply'] = {'maxOrderMinor': ceiling, 'links': list(links)}
    call('/api/merchant/commerce', {'revision': saved['revision'], 'data': data}, buyer_owner, 'PUT')


def propose():
    return call('/api/merchant/supply/proposal', {}, buyer_owner)['lines']


def refused():
    line = propose()[0]
    assert line['error'] == 'supplier_refused' and 'offer' not in line, line
    return line['detail']


link = {'productId': wanted, 'supplierShop': supplier, 'supplierProductId': source, 'reorderPoint': 10, 'reorderQuantity': 25}
supply(200000, link)
line = propose()[0]
assert line.get('error') is None and line['stock'] == 3 and line['quantity'] == 25 and line['withinCeiling'] is True, line
offer = line['offer']
terms = offer['payload']
assert terms['tenant'] == supplier and [(row['id'], row['quantity']) for row in terms['lineItems']] == [(source, 25)], terms
assert int(terms['totalMinor']) >= 25 * 4000 and offer['supplierStockEnough'] is True, terms
assert hidden not in json.dumps(line) and 'FACTORY-SECRET' not in json.dumps(line), line

ask = {'productId': wanted, 'payloadBase64': offer['payloadBase64'], 'signature': offer['signature'], 'cartToken': offer['cartToken'], 'approve': True}
done = call('/api/merchant/supply/approve', ask, buyer_owner)
assert done['approved'] and done['ordered'] is False and done['supplierShop'] == supplier, done
assert done['checkoutPath'].startswith(f'/checkout?shop={supplier}'), done
for owner in (buyer_owner, supplier_owner):
    assert call('/api/merchant/orders', headers=owner)['elements'] == [], 'Approval hands over and orders nothing'
print('PASS A reorder proposal carries the signed offer of the other shop, and its approval hands over to that shop\'s checkout')

# The link opens the supplier's storefront and nothing behind it.
supply(200000, {**link, 'supplierProductId': str(uuid.uuid4())})
refused()
supply(200000, {**link, 'supplierShop': buyer})
assert 'own supplier' in refused()
supply(200000, {**link, 'supplierShop': 'no-such-shop-' + TAG})
refused()
for path in ('/api/merchant/orders', '/api/merchant/commerce'):
    call(path, headers={**buyer_owner, 'x-tenant': supplier}, expected=403)
# A private copy of the supplier is no storefront.
stage = call('/api/environments', {'name': 'Private range'}, supplier_owner)['id']
supply(200000, {**link, 'supplierShop': stage})
assert 'login' in refused()
# A supplier that closes its storefront is closed for other shops as well, for the offer and for its approval.
supply(200000, link)
offer = propose()[0]['offer']
ask = {**ask, 'payloadBase64': offer['payloadBase64'], 'signature': offer['signature'], 'cartToken': offer['cartToken']}
subprocess.run(psql(*target(), '-v', 'ON_ERROR_STOP=1', '-v', 'shop=' + supplier), text=True, check=True, stdout=subprocess.DEVNULL,
               input="UPDATE tenants SET status='paused' WHERE id=:'shop';")
refused()
call('/api/merchant/supply/approve', ask, buyer_owner, expected=503)
print('PASS An unknown article or shop, the own shop, a private copy and a closed storefront are refused, and no right crosses to the supplier')
