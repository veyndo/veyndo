#!/usr/bin/env python3
"""What shoppers and the designer of a shop see: the storefront, its offers and the shop designer are measured in Chromium at desktop, tablet and phone width.

An installation of its own (`testing/installation.py`) gets two fictional shops over the HTTP API: a fashion shop with colour variants,
a second currency, a deep category tree and an offer of a rental, a booked room and metered power, and a shop whose main language is
Spanish and which sells in Italian but not in German. The browser (`testing/storefront_appearance.mjs`) designs pages from the templates
in a private sandbox, releases them and measures the real screens: rows of the header, heights of sections, colours of buttons, the
language of a first visit, a click while the cart is recalculated. All checks run even when one fails; screenshots stay in
`artifacts/storefront-appearance/`.

    python3 scripts/storefront_appearance.py                 every check
    python3 scripts/storefront_appearance.py --only header   the checks whose name contains one of these words
    python3 scripts/storefront_appearance.py --keep FILE     leaves the installation running until Ctrl+C
    python3 scripts/storefront_appearance.py --with FILE     measures such a running installation
"""
import argparse
import json
import os
import pathlib
import secrets
import signal
import subprocess
import tempfile
import urllib.parse

from shop_move_screens import public
from testing import published_sale as sale
from testing.app_approval import consent
from testing.runtime import ROOT, artifact_path, browser_driver, require_fresh_binary

COMMERCE = '/api/merchant/commerce'
# English name of a shelf, its parent and whether visitors see it in the navigation.
SHELVES = [('Outerwear', None), ('Coats', 'Outerwear'), ('Knitwear', None), ('Accessories', None), ('Scarves and shawls', 'Accessories'),
           ('Shoes', None), ('Furniture', None), ('Gifts for friends', None), ('Archive sale', None)]
COLOURS = {'oak': 'Oak', 'ocean': 'Ocean', 'camel': 'Camel', 'nebula': 'Nebula'}


class Shop:
    """A shop of the installation and its owner; the password is generated and never printed."""

    def __init__(self, host, shop, name):
        self.host, self.id = host, shop
        self.login = {'email': f'owner@{shop}.example.test', 'password': secrets.token_urlsafe(18)}
        made = host.call('/api/auth/register', {**self.login, 'name': 'Synthetic Owner', 'workspaceId': shop, 'workspaceName': name})
        self.owner, self.public = {'x-tenant': shop, 'Authorization': 'Bearer ' + made['token']}, {'x-tenant': shop}
        self.call('/api/settings/master-data', {'revision': 0, 'data': {
            'name': name, 'street': 'Musterweg', 'houseNumber': '16', 'postalCode': '00123', 'city': 'Musterhausen', 'country': 'DE',
            'email': 'office@example.test'}}, method='PUT')

    def call(self, path, body=None, headers=None, expected=200, method=None):
        return self.host.call(path, body, headers or self.owner, expected, method)

    def settings(self, change):
        saved = self.call(COMMERCE)
        change(saved['data'])
        self.call(COMMERCE, saved, method='PUT')

    def product(self, key, price, name, parent=None, options=None, shelves=(), extra=None, language='en'):
        self.call('/api/merchant/products', {
            'id': key, 'revision': 0, 'extra': extra or {}, 'translations': {language: {'name': name, 'description': f'{name}, made in Musterhausen.'}},
            'catalog': {'active': True, 'parentId': parent, 'productNumber': key.upper(), 'options': options or {}, 'categoryIds': list(shelves)},
            'commerce': {'price': price, 'taxRate': 19, 'stock': 40, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                         'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}})


def shelves(shop):
    known = {None: 'catalog-root'}
    for position, (name, parent) in enumerate(SHELVES):
        known[name] = shop.call('/api/merchant/categories', {'revision': None, 'parentId': known[parent], 'position': position + 1, 'data': {
            'active': True, 'visible': True, 'type': 'page', 'translations': {'en': {'name': name, 'description': None, 'slug': name.lower().replace(' ', '-')}}}})['id']
    return known


def atelier(host):
    shop = Shop(host, 'nordatelier-look', 'Nord Atelier GmbH')
    known = shelves(shop)
    first, *others = COLOURS
    shop.product('stool', 129, 'Atelier Stool', options={'color': first}, shelves=[known['Furniture']], extra={'optionValues': {
        'color': {key: {'en': name} for key, name in COLOURS.items()}}})
    for colour in others:
        shop.product(f'stool_{colour}', 129, 'Atelier Stool', 'stool', {'color': colour}, [known['Furniture']])

    def currencies(data):
        dollars = {'code': 'USD', 'scale': 2, 'rate': '1.10000000', 'strategy': 'automatic'}
        data['currencies'].update(enabled=['EUR', 'USD'], definitions=[*data['currencies']['definitions'], dollars])
    shop.settings(currencies)
    offers(shop)
    sandbox = shop.call('/api/environments', {'name': 'New look'})['id']
    shop.call('/api/apps', consent({'builtIn': 'site_builder'}), {**shop.owner, 'x-tenant': sandbox})
    return {'id': shop.id, 'login': shop.login, 'sandbox': sandbox, 'token': shop.owner['Authorization'], 'buyer': buyer(shop)}


def buyer(shop):
    """A customer with a main address and a second one, and a personal agent that asks to act for them: the session and the address of the request."""
    main = {'firstName': 'Ada', 'lastName': 'Winter', 'name': 'Ada Winter', 'street': 'Musterweg 3', 'postalCode': '00123', 'city': 'Musterhausen', 'country': 'DE'}
    made = shop.call('/store-api/account/register', {
        'name': main['name'], 'firstName': 'Ada', 'lastName': 'Winter', 'email': f'ada@{shop.id}.example.test', 'password': secrets.token_urlsafe(18),
        'billingAddress': main, 'shippingAddress': main}, shop.public)
    shop.call('/store-api/account/addresses', {'address': {**main, 'street': 'Marktplatz 12'}, 'defaultBilling': False, 'defaultShipping': False},
              {**shop.public, 'x-customer-token': made['customerToken']})
    agent = {'clientId': 'https://agent.example.test/client.json', 'redirectUris': ['https://agent.example.test/callback']}
    shop.call('/api/personal-agents/trip-planner', {**agent, 'name': 'Trip planner', 'identity': None, 'active': True, 'revision': 0}, method='PUT')
    shop.call('/api/personal-agents/settings', {'enabled': True, 'revision': 0}, method='PUT')
    ask = {'response_type': 'code', 'client_id': agent['clientId'], 'redirect_uri': agent['redirectUris'][0], 'state': 'look',
           'scope': 'catalog cart purchase orders profile', 'code_challenge': 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM', 'code_challenge_method': 'S256'}
    return {'session': made['customerToken'], 'ask': '/oauth/agent/authorize?' + urllib.parse.urlencode(ask)}


def offers(shop):
    """One offer of a machine for a day, a room for the same day and the power it uses."""
    for key, price, name in (('lift_day', 160, 'Scissor lift, one day'), ('course_room_day', 120, 'Course room, one day'),
                             ('power_connection', 9.5, 'Power connection 400 V')):
        shop.product(key, price, name)
    for place in ('Scissor lift', 'Course room'):
        shop.call(COMMERCE + '/capacity/pools', {'resourceKey': place, 'totalCapacity': 3, 'unit': 'pcs'})
    sale.publish(shop.call, shop.owner, 'workshop-day', [
        sale.part(sale.LOAN, 'lift_day', 'Scissor lift'), sale.part(sale.SLOT, 'course_room_day', 'Course room'),
        sale.part(sale.USAGE, 'power_connection', tariff={'unit': 'kWh', 'includedUnits': 20, 'minorPerUnit': 38})])
    active = [{'id': name, 'version': '1.0.0'} for name in ('physical-goods', 'workshop-day')]
    shop.settings(lambda data: data.update(activeBusinessModels=active))


def without(value, *languages):
    """Removes the texts in these languages from settings; a shop keeps none in a language it does not sell in."""
    for one in value.values() if isinstance(value, dict) else value if isinstance(value, list) else ():
        without(one, *languages)
    if isinstance(value, dict):
        for language in languages:
            value.pop(language, None)


def bodega(host):
    """Sells in Spanish, English, French and Italian; Spanish is its main language and German is not offered."""
    shop = Shop(host, 'bodega-look', 'Bodega Norte SL')
    shop.settings(lambda data: (without(data, 'de', 'de-DE'), data.update(mainLocale='es-ES', locales=['es-ES', 'en-GB', 'fr-FR', 'it-IT'])))
    shop.product('mesa', 240, 'Mesa de roble', language='es')
    return {'id': shop.id}


def measure(fixture, only):
    """Runs the browser with the fixture in a private file."""
    node, module = browser_driver()
    with tempfile.TemporaryDirectory() as folder:
        private = pathlib.Path(folder) / 'fixture.json'
        with open(os.open(private, os.O_CREAT | os.O_WRONLY, 0o600), 'w') as handle:
            json.dump(fixture, handle)
        subprocess.run([node, str(ROOT / 'scripts/testing/storefront_appearance.mjs')], cwd=ROOT, check=True, timeout=900, env={
            **os.environ, 'BROWSER_MODULE': module, 'LOOK_FIXTURE': str(private), 'LOOK_ONLY': ','.join(only),
            'LOOK_ARTIFACTS': os.environ.get('LOOK_ARTIFACTS') or str(artifact_path('storefront-appearance/.keep').parent)})


def main():
    options = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    options.add_argument('--only', nargs='+', default=[], help='only the checks whose name contains one of these words')
    options.add_argument('--keep', metavar='FIXTURE', help='leave the installation running and write how to reach it to this private file')
    options.add_argument('--with', dest='running', metavar='FIXTURE', help='use the installation another call keeps running')
    chosen = options.parse_args()
    if chosen.running:
        return measure(json.loads(pathlib.Path(chosen.running).read_text()), chosen.only)
    require_fresh_binary()
    # A stopped run removes its database and its roles as well.
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    with tempfile.TemporaryDirectory() as folder:
        host = public('look', '61' * 32, folder)
        host.env['DEMO_CATALOG'] = 'fashion'
        # The shops are measured on loopback, so none gets an address of its own that a page would move to.
        host.env.pop('SHOP_DOMAIN_SUFFIX', None)
        try:
            host.install()
            # New shops start with the fashion catalogue; the marker keeps the start from filling the built-in demo shops first.
            host.sql("INSERT INTO public.commerce_migrations(version,checksum) VALUES('demo-v1','bounded-built-in-fixtures')")
            host.stop()
            host.start(SEED_DEMO='true')
            fixture = {'base': host.front.origin, 'atelier': atelier(host), 'bodega': bodega(host)}
            if chosen.keep:
                with open(os.open(chosen.keep, os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), 'w') as handle:
                    json.dump(fixture, handle)
                print(f'Running at {host.front.origin}', flush=True)
                signal.pause()
            measure(fixture, chosen.only)
        finally:
            host.remove()
            host.front.close()


if __name__ == '__main__':
    main()
