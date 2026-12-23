#!/usr/bin/env python3
"""A release onto a shop somebody changed meanwhile: what both shops changed at different places stands together, the same place waits for a person, and nobody's text disappears, also not with the second release. HTTP and PostgreSQL; synthetic data only."""
import json
import time
import uuid
from concurrent.futures import ThreadPoolExecutor

import business_release
from business_release import SUFFIX, Pass, Sandbox, req, sql, told
from testing.app_approval import consent
from testing.business_records import COMMERCE, Shop
from testing.held_lock import Held
from testing.installation import until

PAGE = 'appdata:site_builder:pages:workshop'


def check(text):
    print('PASS', text, flush=True)


class Merging(Sandbox):
    """A sandbox whose releases state what the person saw in the live shop and which side they chose."""

    def onto(self, *keys, decisions=None, expected=200, headers=None, live=None):
        """Releases these units as the comparison shows both shops; `decisions` are the chosen sides by unit and place."""
        changes = self.comparison()
        chosen = [{'key': key, 'digest': changes[key]['digest'], 'live': (live or {}).get(key, changes[key]['live']),
                   **({'decisions': {'revision': 0, 'decisions': decisions[key]}} if key in (decisions or {}) else {})} for key in keys or changes]
        return self.req(f'/api/environments/{self.id}/release', {'approve': True, 'selections': chosen}, headers or self.shop.owner, expected)


def waiting(refused):
    """The places a refused release names, by unit and place, with both values."""
    [error] = refused['errors']
    assert error['kind'] == 'merge_conflict', refused
    return {(document['key'], place['pointer']): (place['human'], place['ai']) for document in error['documents'] for place in document['conflicts'] if not place['accepted']}


class Page:
    """A page of two texts that a person edits in either shop."""

    def __init__(self, shop):
        self.shop = shop
        req('/api/apps', consent({'builtIn': 'site_builder'}), shop.owner)
        self.write(shop.owner, 'Build something', 'Bring gloves')

    def read(self, headers):
        rows = req('/api/apps/site_builder/entities/pages', headers=headers)['elements']
        return next((row for row in rows if row['id'] == 'workshop'), None)

    def texts(self, headers=None):
        return [block['text']['en-GB'] for block in self.read(headers or self.shop.owner)['content']['blocks']]

    def write(self, headers, first=None, second=None):
        known = self.read(headers)
        if known:
            now = [block['text']['en-GB'] for block in known['content']['blocks']]
            first, second = first or now[0], second or now[1]
        blocks = [{'id': name, 'kind': 'text', 'text': {'en-GB': text}} for name, text in (('intro', first), ('more', second))]
        req('/api/apps/site_builder/actions/save_page', {'id': 'workshop', 'revision': known['revision'] if known else 0, 'fields': {
            'channel': 'default', 'slug': 'workshop', 'title': {'en-GB': 'Workshop'}, 'kind': 'page', 'status': 'published', 'starts_at': None,
            'content': {'blocks': blocks}, 'theme': {}, 'seo': None, 'author': None, 'category': None}}, headers)


def verify_page(shop):
    """Two people write in two sections of one page, then in the same one."""
    page = Page(shop)
    stage = Merging(shop, 'Texts')
    page.write(stage.owner, second='Bring gloves and an apron')
    page.write(shop.owner, first='Build a chair')
    change = stage.comparison()[PAGE]
    assert change['conflict'] and change['merge']['conflicts'] == [] and not change['merge']['open'], change
    assert [block['text']['en-GB'] for block in change['merge']['document']['content']['blocks']] == ['Build a chair', 'Bring gloves and an apron']
    # A client that does not say what it saw in the live shop is refused as before.
    refused = stage.release(PAGE, expected=409)['errors'][0]
    assert refused['detail'].startswith('Live content changed') and refused['pointer'].startswith('/release/live/'), refused
    assert stage.onto(PAGE, live={PAGE: '0' * 64}, expected=409)['errors'][0]['pointer'] == refused['pointer']
    assert page.texts() == ['Build a chair', 'Bring gloves']
    stage.onto(PAGE)
    assert page.texts() == ['Build a chair', 'Bring gloves and an apron'] and PAGE not in stage.comparison()
    check('Two sections of one page changed in two shops stand together after the release, and only for a person who saw both')

    # The sandbox still has the first text. Its next release changes the other section and leaves the live one alone.
    assert page.texts(stage.owner)[0] == 'Build something'
    page.write(stage.owner, second='Bring gloves, an apron and time')
    assert not stage.comparison()[PAGE]['conflict']
    stage.release(PAGE)
    assert page.texts() == ['Build a chair', 'Bring gloves, an apron and time']
    check('The second release of a sandbox keeps what a colleague wrote in the live shop before the first one')

    page.write(stage.owner, first='Build a bench')
    page.write(shop.owner, first='Build a table')
    place = (PAGE, '/content/blocks/intro/text/en-GB')
    before = business_release.state(shop)
    assert waiting(stage.onto(PAGE, expected=409)) == {place: ('Build a table', 'Build a bench')}
    # A side chosen for a place that does not wait decides nothing.
    assert place in waiting(stage.onto(PAGE, decisions={PAGE: {'/title/en-GB': 'ai'}}, expected=409))
    assert business_release.state(shop) == before
    stage.onto(PAGE, decisions={PAGE: {place[1]: 'mine'}})
    assert page.texts()[0] == 'Build a table' and PAGE not in stage.comparison()
    page.write(stage.owner, second='Bring only time')
    stage.release(PAGE)
    assert page.texts() == ['Build a table', 'Bring only time']
    page.write(stage.owner, first='Build a shelf')
    assert waiting(stage.onto(PAGE, expected=409)) == {place: ('Build a table', 'Build a shelf')}
    stage.onto(PAGE, decisions={PAGE: {place[1]: 'ai'}})
    assert page.texts()[0] == 'Build a shelf'
    check('The same section changed in both shops waits with both texts; the chosen side goes live, and a later release does not undo the choice')


def edit(shop, sku, headers, price=None, name=None):
    product = req(f'/api/merchant/products/{sku}', headers=headers)
    if price:
        product['commerce']['price'] = price
    if name:
        product['translations']['en']['name'] = name
    product['commerce'].pop('stock')
    req(f'/api/merchant/products/{sku}', product, headers, method='PUT')


def verify_price(shop):
    """A price goes live without a question only while nobody touched the product in the live shop."""
    sku = shop.product('Helmet')
    key, stage = f'product:{sku}', Merging(shop, 'Prices')
    stock = f"SELECT stock FROM products WHERE tenant='{shop.id}' AND id='{sku}'"

    def live():
        now = req(f'/api/merchant/products/{sku}', headers=shop.owner)
        return now['commerce']['price'], now['translations']['en']['name']
    edit(shop, sku, stage.owner, price=30)
    assert 'merge' not in stage.comparison()[key]
    stage.release(key)
    assert live() == (30, 'Helmet')
    edit(shop, sku, stage.owner, price=35)
    edit(shop, sku, shop.owner, name='Helmet for children')
    shop.order([{'referencedId': sku, 'quantity': 1}], f'helmet-{SUFFIX}')
    assert waiting(stage.onto(key, expected=409)) == {(key, '/price_decimal'): (30, 35)}
    assert stage.comparison()[key]['merge']['conflicts'][0]['terms']
    stage.onto(key, decisions={key: {'/price_decimal': 'ai'}})
    assert live() == (35, 'Helmet for children') and sql(stock) == '49'
    check('A new price waits for a person when the product was changed in the live shop meanwhile; the name written there and the stock stay')


def settings(headers, change):
    known = req(COMMERCE, headers=headers)
    change(known['data'])
    req(COMMERCE, known, headers, method='PUT')


def verify_settings(shop):
    """Settings merge entry by entry: a payment method of an app exists only in the live shop."""
    method = {'id': f'wallet-{SUFFIX}', 'name': 'Wallet', 'translations': {}, 'countries': [], 'restrictedCountries': False, 'active': False, 'businessOnly': False,
              'mode': 'app', 'provider': 'payout_fixture', 'providerMethod': 'wallet'}
    sql(f"UPDATE commerce_settings SET data=jsonb_set(data,'{{payments}}',data->'payments'||$j${json.dumps(method)}$j$::jsonb) WHERE tenant='{shop.id}'")
    stage = Merging(shop, 'Methods')
    ids = lambda headers, kind: [entry['id'] for entry in req(COMMERCE, headers=headers)['data'][kind]]
    assert method['id'] in ids(shop.owner, 'payments') and method['id'] not in ids(stage.owner, 'payments')
    first = ids(shop.owner, 'shipping')[0]
    settings(stage.owner, lambda data: data['shipping'][0].update(name='By bicycle'))
    done = stage.release('settings')
    assert method['id'] in ids(shop.owner, 'payments') and req(COMMERCE, headers=shop.owner)['data']['shipping'][0]['name'] == 'By bicycle'
    assert business_release.verify(shop, '--manifest', done['id'])['differences'] == []
    settings(stage.owner, lambda data: data['shipping'][0].update(price=7.5))
    settings(shop.owner, lambda data: data['shipping'][0].update(maxDays=9))
    place = ('settings', f'/shipping/{first}/price')
    found = waiting(stage.onto('settings', expected=409))
    assert set(found) == {place} and found[place][1] == 7.5, found
    stage.onto('settings', decisions={'settings': {place[1]: 'ai'}})
    now = req(COMMERCE, headers=shop.owner)['data']['shipping'][0]
    assert (now['price'], now['maxDays'], now['name']) == (7.5, 9, 'By bicycle'), now
    sql(f"UPDATE commerce_settings SET data=jsonb_set(data,'{{payments}}',(SELECT jsonb_agg(p) FROM jsonb_array_elements(data->'payments') p WHERE p->>'mode'<>'app')) WHERE tenant='{shop.id}'")
    check('A release of the settings keeps the payment method of an app, which no sandbox has, and merges two changes of one shipping method')


def verify_whole(shop):
    """A pool is one place: its number is decided, never put together."""
    shop.post('/capacity/pools', {'resourceKey': 'bench', 'totalCapacity': 4, 'unit': 'place'})
    stage, key = Merging(shop, 'Places'), 'pool:bench'
    shop.post('/capacity/pools', {'resourceKey': 'bench', 'totalCapacity': 6, 'unit': 'place'}, stage.owner)
    shop.post('/capacity/pools', {'resourceKey': 'bench', 'totalCapacity': 5, 'unit': 'place'})
    found = waiting(stage.onto(key, expected=409))
    assert [(there['totalCapacity'], new['totalCapacity']) for there, new in found.values()] == [(5, 6)] and set(found) == {(key, '')}, found
    stage.onto(key, decisions={key: {'': 'ai'}})
    assert sql(f"SELECT total_capacity FROM capacity_pools WHERE tenant='{shop.id}' AND resource_key='bench'") == '6'
    check('A unit that only makes sense as a whole is decided as a whole')


def verify_offers():
    """Two shops gave one offer another price. The chosen one becomes the next version; a published version never changes."""
    shop, offer = Pass(f'merge-pass-{SUFFIX}'), 'offer:offer:pass'
    shop.publish_pass('1.0.0', 1)
    stage = Merging(shop, 'Two terms')
    shop.change(stage.owner, accessTerms={'seat': {'days': 41}})
    shop.change(accessTerms={'seat': {'days': 42}})
    assert shop.sold() == ('1.0.0', 2, 42) and shop.sold(stage.public) == ('1.0.0', 2, 41)
    waiting_cart = shop.cart(2)
    refused = stage.release(offer, expected=409)['errors'][0]
    assert refused['pointer'].startswith('/release/live/'), refused
    assert set(waiting(stage.onto(offer, expected=409))) == {(offer, '')}
    stage.onto(offer, decisions={offer: {'': 'ai'}})
    assert shop.sold() == ('1.0.0', 3, 41) and stage.comparison() == {}
    assert told(shop.place(waiting_cart, f'merged-{SUFFIX}', 409)) == business_release.REPLACED
    shop.place(shop.cart(3), f'next-{SUFFIX}')
    business_release.verify(shop)
    # The shop counts further than the sandbox from here on, and the sandbox can release the offer again.
    shop.change(stage.owner, accessTerms={'seat': {'days': 43}})
    stage.release(offer)
    assert shop.sold() == ('1.0.0', 4, 43) and shop.sold(stage.public) == ('1.0.0', 3, 43)
    shop.change(stage.owner, 'withdraw')
    stage.release(offer)
    assert shop.sold() is None and shop.offer()['state'] == 'withdrawn' and stage.comparison() == {}
    check('The chosen terms of an offer go on sale under the next number of the live shop, from this and every later release of the sandbox')


def verify_numbers(shop):
    """A product number belongs to one product, and the comparison says so before the release does."""
    stage = Merging(shop, 'Numbers')
    mine = shop.product('Lamp', number=f'LAMP-{SUFFIX}')
    staged = Shop.product(type('In', (), {'req': staticmethod(req), 'owner': stage.owner})(), 'Other lamp', number=f'LAMP-{SUFFIX}')
    change = stage.comparison()[f'product:{staged}']
    assert change['taken'] == {'number': f'LAMP-{SUFFIX}', 'by': f'product:{mine}'}, change
    before = business_release.state(shop)
    refused = stage.release(f'product:{staged}', expected=409)['errors'][0]
    assert refused['pointer'] == f'/release/number/product:{staged}' and mine in refused['detail'] and f'LAMP-{SUFFIX}' in refused['detail'], refused
    assert business_release.state(shop) == before
    # Two products that swap their numbers are no clash.
    pair = [shop.product(label, number=f'{label}-{SUFFIX}') for label in ('LEFT', 'RIGHT')]
    stage = Merging(shop, 'Swapped')

    def number(sku, value, headers):
        product = req(f'/api/merchant/products/{sku}', headers=headers)
        product['catalog']['productNumber'] = value
        product['commerce'].pop('stock')
        req(f'/api/merchant/products/{sku}', product, headers, method='PUT')
    for sku, value in ((pair[0], f'FREE-{SUFFIX}'), (pair[1], f'LEFT-{SUFFIX}'), (pair[0], f'RIGHT-{SUFFIX}')):
        number(sku, value, stage.owner)
    keys = [f'product:{sku}' for sku in pair]
    assert not any('taken' in stage.comparison()[key] for key in keys)
    assert stage.release(keys[0], expected=409)['errors'][0]['pointer'] == f'/release/number/{keys[0]}'
    stage.release(*keys)
    assert [req(f'/api/merchant/products/{sku}', headers=shop.owner)['catalog']['productNumber'] for sku in pair] == [f'RIGHT-{SUFFIX}', f'LEFT-{SUFFIX}']
    check('A product whose number the live shop gave away meanwhile is named in the comparison and refused by the release; two products may swap their numbers')


def verify_order_without_stock():
    """An order of access takes no stock. It is priced before or after a release that changes the price, never on a mixture."""
    shop = Pass(f'clock-{SUFFIX}')
    shop.publish_pass('1.0.0', 1)
    first = shop.cart(1)
    # Whoever holds the settings decides the order: the order reads its products, the price changes, then it goes on.
    change = f"""BEGIN; SELECT 1 FROM commerce_settings WHERE tenant='{shop.id}' FOR UPDATE; SELECT pg_sleep(4);
        UPDATE products SET price_decimal=26,revision=revision+1 WHERE tenant='{shop.id}' AND id='{shop.item}'; COMMIT;"""
    with ThreadPoolExecutor(2) as pool:
        held = pool.submit(sql, change)
        time.sleep(1.5)
        refused = shop.place(first, f'between-{SUFFIX}', 409)
        held.result()
    assert told(refused) == 'Product changed during checkout; review again', refused
    assert sql(f"SELECT count(*) FROM orders WHERE tenant='{shop.id}'") == '0'
    second = shop.cart(1)
    with ThreadPoolExecutor(2) as pool:
        held = pool.submit(sql, f"BEGIN; SELECT 1 FROM commerce_settings WHERE tenant='{shop.id}' FOR UPDATE; SELECT pg_sleep(3); COMMIT;")
        time.sleep(1)
        shop.place(second, f'after-{SUFFIX}')
        held.result()
    check('An order without stocked goods is refused when its product changed between pricing and the settings lock, and goes through when nothing did')


def verify_colleague(shop):
    """A colleague saves a product while a release waits for its locks: the two follow each other."""
    mine, other = shop.product('Clamp'), shop.product('Anvil')
    stage = Merging(shop, 'While somebody saves')
    edit(shop, mine, stage.owner, price=33)
    waits = "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'"
    held = Held(f"SELECT pg_advisory_xact_lock(hashtextextended('{shop.id}',727))")
    with ThreadPoolExecutor(2) as pool:
        try:
            released = pool.submit(stage.release, f'product:{mine}')
            until('the release waits', held.waits)
            saved = pool.submit(edit, shop, other, shop.owner, price=44)
            until('the product waits too', lambda: int(sql(waits)) >= 2)
        finally:
            held.release()
        released.result(), saved.result()
    assert [req(f'/api/merchant/products/{sku}', headers=shop.owner)['commerce']['price'] for sku in (mine, other)] == [33, 44]
    check('A product that is saved while a release waits for its locks is saved after it')


def verify_rights(shop):
    """Who may not read a unit in the live shop learns nothing about it from a merge."""
    page = Page.__new__(Page)
    page.shop = shop
    stage = Merging(shop, 'Rights')
    page.write(stage.owner, first='Build a boat')
    page.write(shop.owner, first='Build a house')
    manager = shop.key('environments.read', 'environments.manage')
    assert PAGE not in stage.comparison(manager)
    stage.onto(PAGE, headers=manager, expected=403)
    # The right to write the records of an app without the right to read its people.
    writer = shop.key('environments.read', 'environments.manage', 'apps.manage')
    refused = json.dumps(stage.onto(PAGE, headers=writer, expected=409))
    assert 'house' not in refused and 'boat' not in refused, refused
    check('A place that waits is shown only to people who may read the unit in both shops')


def main():
    shop = Shop(req, f'merge-{SUFFIX}')
    verify_page(shop)
    verify_price(shop)
    verify_settings(shop)
    verify_whole(shop)
    verify_offers()
    verify_numbers(shop)
    verify_order_without_stock()
    verify_colleague(shop)
    verify_rights(shop)
    req('/api/releases', {}, shop.owner)
    business_release.verify(shop)
    check('The script confirms the shop after all of them')


if __name__ == '__main__':
    main()
