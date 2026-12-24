#!/usr/bin/env python3
"""Studio at desk and phone width in the browser: what belongs to one row shares a line, what stands below something else keeps a distance, and nothing is cut off.

One installation of its own (`testing/installation.py`) holds a shop with variants, two orders, an import with a refused row, a branching
flow, a campaign, supplier links, two channels, a register, the Email app, an app draft with a long name, a rented machine, a partner
who owes money back, a customer with addresses and two people. `testing/studio_layout.mjs` opens the screens in Chromium and
measures them. Pictures stay in `artifacts/studio-layout/`.
"""
import base64
import contextlib
import json
import os
import secrets
import subprocess
import sys
import tempfile
import time
import uuid

from testing.app_approval import consent
from testing.business_records import Shop, connect_payout_provider, divide
from testing.https_front import HttpsFront
from testing.installation import Installation, until
from testing.runtime import ROOT, artifact_path, browser_driver, free_port, stop

MARK = uuid.uuid4().hex[:8]


def words(english, german):
    return {'en-GB': english, 'de-DE': german}


def product(shop, number, name, category, **catalog):
    """A sellable product as the editor saves it; `catalog` makes it one of the variants of another. Its id."""
    sku = str(uuid.uuid4())
    extra = {'optionValues': {'color': {'camel': {'en': 'Camel'}, 'night': {'en': 'Night blue'}}}}
    shop.req('/api/merchant/products', {
        'id': sku, 'revision': 0, 'extra': extra, 'translations': {'en': {'name': name, 'description': f'{name} for the measured shop.'}},
        'catalog': {'active': True, 'parentId': None, 'productNumber': number, 'options': {}, 'categoryIds': category, **catalog},
        'commerce': {'price': 249.0, 'taxRate': 19, 'stock': 50, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                     'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}, headers=shop.owner)
    return sku


def catalogue(shop):
    """A shelf below a category, a coat in two colours and a scarf. The ids of the shelf and of what can be bought."""
    shelf = 'catalog-root'
    for title in ('Clothing', 'Coats'):
        shelf = shop.req('/api/merchant/categories', {'revision': None, 'parentId': shelf, 'position': 0, 'data': {
            'active': True, 'visible': True, 'type': 'page', 'translations': {'en': {'name': title}}}}, headers=shop.owner)['id']
    coat = product(shop, 'LAY-1', 'Wool coat', [shelf])
    camel, _ = (product(shop, f'LAY-1-{value}', f'Wool coat {value}', [shelf], parentId=coat, options={'color': value}) for value in ('camel', 'night'))
    return {'shelf': shelf, 'coat': coat, 'camel': camel, 'scarf': product(shop, 'LAY-2', 'Wool scarf', [shelf]),
            'lift': product(shop, 'LAY-3', 'Scissor lift', [shelf])}


def refused_import(shop, shelf):
    """An import of three rows that waits for its publication; the number of one row is taken."""
    def row(number):
        return {'id': str(uuid.uuid4()), 'extra': {}, 'translations': {'en': {'name': number, 'description': number}},
                'catalog': {'active': True, 'productNumber': number, 'categoryIds': [shelf]},
                'commerce': {'price': 10.0, 'taxRate': 19, 'stock': 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                             'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}
    path = '/api/merchant/catalog-imports'
    job = f"{path}/{shop.req(path, {'source': 'delivery.ndjson'}, headers=shop.owner)['id']}"
    shop.req(f'{job}/rows', {'offset': 0, 'rows': [row('LAY-10'), row('LAY-2'), row('LAY-12')]}, headers=shop.owner)
    shop.req(f'{job}/validate', {}, headers=shop.owner)
    for _ in range(200):
        if shop.req(job, headers=shop.owner)['state'] == 'prepared':
            return
        time.sleep(0.2)
    raise AssertionError('The import was not prepared')


def automation(shop):
    def save(kind, name, data):
        shop.req(f'/api/automation/{kind}/{name}', {'revision': 0, 'data': {'active': True, **data}}, headers=shop.owner, method='PUT')

    def note(name, then=None):
        return {'kind': 'action', 'id': name, 'action': 'note', 'config': {'instruction': words(f'Step {name}', f'Schritt {name}')}, 'next': then}
    everything = {'locales': ['en-GB', 'de-DE'], 'productIds': []}
    save('channels', 'benelux', {**everything, 'kind': 'storefront', 'navigationCategoryId': None, 'name': words('Benelux', 'Benelux')})
    save('channels', 'counter', {**everything, 'kind': 'pos', 'name': words('Counter', 'Kasse'), 'pos': {
        'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': words('Thank you', 'Danke')}})
    save('rules', 'large', {'name': words('Large cart', 'Großer Warenkorb'), 'condition': {'type': 'cartCartAmount', 'operator': '>=', 'amount': 150}})
    save('promotions', 'winter', {'name': words('Winter weeks', 'Winterwochen'), 'code': 'WINTER15', 'kind': 'percentage', 'amount': 15,
                                  'rule': {'type': 'alwaysValid'}, 'exclusive': False, 'priority': 0, 'maxUses': 500,
                                  'start': '2027-01-04T08:00:00.000Z', 'end': '2027-01-31T22:59:00.000Z'})
    # One answer passes two steps by, the other walks through them; both meet again.
    save('flows', 'care', {'name': words('Care after the order', 'Betreuung nach der Bestellung'), 'event': 'order.placed', 'locale': 'en-GB',
                           'condition': {'type': 'alwaysValid'}, 'action': 'pipeline', 'instruction': words('Care', 'Betreuung'), 'pipeline': {
                               'entry': 'large', 'nodes': [
                                   {'kind': 'condition', 'id': 'large', 'condition': {'type': 'ruleReference', 'ruleId': 'large'}, 'on_true': 'call', 'on_false': 'ask'},
                                   note('call', 'card'), note('card', 'ask'), note('ask')]}})


def supplier_link(shop, scarf):
    settings = shop.req('/api/merchant/commerce', headers=shop.owner)
    settings['data']['supply'] = {'maxOrderMinor': 50000, 'links': [
        {'productId': scarf, 'supplierShop': 'north', 'supplierProductId': scarf, 'reorderPoint': 40, 'reorderQuantity': 6}]}
    shop.req('/api/merchant/commerce', settings, headers=shop.owner, method='PUT')


@contextlib.contextmanager
def app_service(host):
    """The service behind the bundled apps, with keys of its own; the server learns its address when it starts again."""
    port, token = free_port(), secrets.token_hex(32)
    address = f'http://127.0.0.1:{port}'
    with artifact_path('layout-connectors.log').open('w') as log:
        service = subprocess.Popen([ROOT / 'target/debug/connectors'], cwd=ROOT, stdout=log, stderr=log, env={
            **host.env, 'CONNECTOR_DATABASE_URL': host.url('connector'), 'DB_RLS_REQUIRED': 'true', 'CONNECTOR_PORT': str(port),
            'CONNECTOR_GATEWAY_TOKEN': token, 'CONNECTOR_SECRET_KEY': base64.urlsafe_b64encode(secrets.token_bytes(32)).decode()})
        try:
            host.env.update(CONNECTOR_SERVICE_URL=address, APP_SERVICE_PRIVATE_ORIGINS=address, CONNECTOR_GATEWAY_TOKEN=token)
            host.stop()
            host.start()
            yield
        finally:
            stop(service)


def mails(host, shop):
    """The Email app, installed and never enabled: its page shows every field and sends nothing."""
    shop.req('/api/apps', consent({'builtIn': 'email'}), headers=shop.owner)
    until('the Email app answers', lambda: host.send('/api/apps/email/actions/status', {}, shop.owner)[0] == 200)


def app_draft(shop):
    """A draft in App Studio whose name is longer than the toolbar can show beside its buttons. Its id."""
    stage = shop.req('/api/environments', {'name': 'App workshop'}, headers=shop.owner)['id']
    app = json.loads((ROOT / 'extensions/apps/product-advisor/manifest.json').read_text())
    app['name'] = {'en': 'Personal recommendations for regular customers', 'de': 'Persönliche Empfehlungen für unsere Stammkundinnen und Stammkunden'}
    return shop.req('/api/developer/import', {'environment': stage, 'prompt': 'Recommendations', 'summary': app['name'], 'manifest': app},
                    headers=shop.owner)['id']


def rented(shop, lift):
    """An order that still owes the handover, the return and the deposit of a rented machine."""
    now, day = int(time.time()), 86400
    shop.post('/capacity/pools', {'resourceKey': 'Scherenbühne 4', 'totalCapacity': 2, 'unit': 'device'})
    return shop.rent(shop.publish(f'machine-hire-{MARK}', lift, 'Scherenbühne 4'), (now + day, now + 3 * day))


def indebted(host, shop):
    """An order whose partner was paid before a refund, paid a part back and owes the rest; the share of a second order still waits. The first one."""
    connect_payout_provider(lambda tenant, text: host.sql(text, shop=tenant), shop.id)
    partner, orders = 'Wäscherei-und-Mietservice-Nordrhein', [shop.shared() for _ in range(2)]
    for order in orders:
        divide(shop, order, [(partner, 8000), ('hall', 2000)], own=('hall',))

    def step(path, **more):
        split = shop.records('splits', order=orders[0])['elements'][0]
        shop.post(f'/splits/{path}', {'orderId': orders[0], 'revision': split['revision'], **more})
    step('release', partyId=partner)
    step('refund', refundMinor=5000)
    step('recover', partyId=partner, id='first-part', amountMinor=1250, reference='Kontoauszug 2026-12, Zeile 4711')
    return orders[0]


def delivered(shop, goods):
    """An order the buyer paid and has, so that its goods can come back."""
    order = shop.order([{'referencedId': goods['camel'], 'quantity': 1}, {'referencedId': goods['scarf'], 'quantity': 12}], 'delivered-order')
    for kind, state in (('payment', 'paid'), ('delivery', 'shipped'), ('delivery', 'delivered')):
        revision = shop.req(f'/api/merchant/orders/{order}', headers=shop.owner)['revision']
        shop.req(f'/api/merchant/orders/{order}/transition', {'revision': revision, 'kind': kind, 'state': state}, headers=shop.owner)
    return order


def buyer(shop):
    """A customer whose address book holds a main address and a second one. The customer's email."""
    email = f'buyer-{MARK}@example.test'
    home = {'firstName': 'Ada', 'lastName': 'Winter', 'name': 'Ada Winter', 'street': 'Musterweg 3', 'postalCode': '00123', 'city': 'Musterhausen', 'country': 'DE'}
    made = shop.req('/store-api/account/register', {'name': home['name'], 'firstName': 'Ada', 'lastName': 'Winter', 'email': email,
                                                    'password': secrets.token_urlsafe(18), 'billingAddress': home, 'shippingAddress': home}, headers=shop.public)
    shop.req('/store-api/account/addresses', {'address': {**home, 'street': 'Marktplatz 12'}, 'defaultBilling': False, 'defaultShipping': False},
             headers={**shop.public, 'x-customer-token': made['customerToken']})
    return email


def colleague(shop, password):
    invited = shop.req('/api/workspace/invitations', {'email': f'colleague-{MARK}@example.test', 'role': 'viewer'}, headers=shop.owner)
    shop.req('/api/auth/accept', {'name': 'Second Person', 'password': password, 'invitationToken': invited['token']})


def measure(host, front, folder):
    password, email = 'Synthetic-layout-' + uuid.uuid4().hex, f'layout-{MARK}@example.test'
    shop = Shop(host.call, f'layout-{MARK}', host.call('/api/auth/register', {
        'workspaceId': f'layout-{MARK}', 'workspaceName': 'Measured shop', 'name': 'First Person', 'email': email, 'password': password}))
    goods = catalogue(shop)
    order = shop.order([{'referencedId': goods['camel'], 'quantity': 1}, {'referencedId': goods['scarf'], 'quantity': 12}], 'measured-order')
    refused_import(shop, goods['shelf'])
    automation(shop)
    supplier_link(shop, goods['scarf'])
    mails(host, shop)
    colleague(shop, password)
    made = {'delivered': delivered(shop, goods), 'app': app_draft(shop), 'rental': rented(shop, goods['lift']), 'indebted': indebted(host, shop), 'buyer': buyer(shop)}
    node, module = browser_driver()
    fixture = f'{folder}/fixture.json'
    with open(os.open(fixture, os.O_CREAT | os.O_WRONLY, 0o600), 'w') as handle:
        json.dump({'base': front.origin, 'shop': shop.id, 'email': email, 'password': password, 'order': order, **goods, **made}, handle)
    subprocess.run([node, str(ROOT / 'scripts/testing/studio_layout.mjs'), *sys.argv[1:]], cwd=ROOT, check=True, timeout=600,
                   env={**os.environ, 'BROWSER_MODULE': module, 'LAYOUT_FIXTURE': fixture,
                        'LAYOUT_ARTIFACTS': str(artifact_path('studio-layout/.keep').parent)})


def main():
    with tempfile.TemporaryDirectory() as folder:
        front = HttpsFront(folder)
        host = Installation('layout', '55' * 32, COMMERCE_PUBLIC_ORIGIN=front.origin)
        address = host.env['BIND_ADDR'].split(':')
        front.address = (address[0], int(address[1]))
        try:
            host.install()
            with app_service(host):
                measure(host, front, folder)
        finally:
            host.remove()
            front.close()
    print('PASS the measured Studio screens keep their rows, distances and columns at desk and phone width')


if __name__ == '__main__':
    sys.exit(main())
