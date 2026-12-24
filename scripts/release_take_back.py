#!/usr/bin/env python3
"""A release goes back in one step: the shop holds what it held before, a later change of a person stays, what the release added is switched off, and nothing of an order, an agreement, stock or a payment moves. HTTP and PostgreSQL; synthetic data only."""
import json
import secrets
import signal
import threading
import time
import urllib.error
import uuid
from concurrent.futures import ThreadPoolExecutor

import business_release
import release_manifest
from business_release import BASE, MODEL, Fleet, Pass, req, sql, told
from release_merge import PAGE, Merging, Page, edit, settings
from testing import published_sale
from testing.app_approval import consent
from testing.business_records import COMMERCE, Shop
from testing.carried_tables import carried, moved
from testing.every_unit import Everything
from testing.held_lock import Held
from testing.installation import Installation, until
from testing.model_plans import digest
from testing.packaged_business import notes, step, flow, words

SUFFIX = uuid.uuid4().hex[:8]


def check(text):
    print('PASS', text, flush=True)


def comparable(key, value):
    """What of a unit has to come back: not who wrote a flow, when a product was made or how often an offer changed."""
    value = json.loads(json.dumps(value))
    if key.startswith('flow:'):
        value.pop('actor', None)
    if key.startswith('offer:'):
        value = {name: value[name] for name in ('modelLockId', 'parameters', 'active')}
    return digest(value)


def units(shop, url=None):
    """Every unit of the live shop by key, read from its rows and not from the server."""
    return {key: comparable(key, value) for key, value in release_manifest.live_units(release_manifest.Database(shop.id, url)).items()}


def changed(before, after):
    return {key for key in {*before, *after} if before.get(key) != after.get(key)}


def look(shop, release, expected=200, headers=None, **asked):
    return shop.req(f'/api/releases/{release}/take-back/review', asked, headers or shop.owner, expected)


def take(shop, release, expected=200, headers=None, seen=None, **asked):
    """Takes a release back as the review shows it, or as an earlier review `seen` showed it."""
    seen = seen or look(shop, release, **asked)['digest']
    return shop.req(f'/api/releases/{release}/take-back', {'approve': True, 'digest': seen, **asked}, headers or shop.owner, expected)


def pointer(refused):
    """The reason of a refusal and what it concerns."""
    [error] = refused['errors']
    return error['pointer'].replace('~1', '/').replace('~0', '~')


def states(review):
    found = {}
    for unit in review['units']:
        found.setdefault(unit['state'], set()).add(unit['key'])
    return found


def unit(review, key):
    return next(unit for unit in review['units'] if unit['key'] == key)


def open_places(review):
    return {(one['key'], place['pointer']): (place['human'], place['ai']) for one in review['units'] if one.get('merge') and one['state'] == 'waits' for place in one['merge']['conflicts']}


def history(shop):
    return {one['id']: one for one in shop.req('/api/environments', headers=shop.owner)['releases']}


def rows(shop):
    """How much the shop has of what a request could leave behind."""
    return sql(f"""SELECT (SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}')||' '||(SELECT count(*) FROM shop_releases WHERE live_tenant='{shop.id}')
        ||' '||(SELECT count(*) FROM outbox WHERE tenant='{shop.id}')||' '||(SELECT count(*) FROM release_unit_values WHERE tenant='{shop.id}')""")


class Kinds(Everything):
    """A unit of every kind, and the one offer of a model that is no composition."""
    publish_pass, offer, change = Pass.publish_pass, Pass.offer, Pass.change


def verify_names(shop, stage):
    """The history calls units what the shop calls them today, and only those the reader may see."""
    tables = {'product': ('products', 'name'), 'category': ('categories', "coalesce(data#>'{translations,en-GB,name}',data#>'{translations,en,name}')"),
              'rule': ('commerce_rules', 'name'), 'flow': ('commerce_flows', "data->'name'"), 'promotion': ('commerce_promotions', "data->'name'"),
              'channel': ('sales_channels', "data->'name'")}
    today = {}
    for kind, (table, name) in tables.items():
        [[key, called]] = json.loads(sql(f"SELECT json_agg(one) FROM (SELECT json_build_array('{kind}:'||id,{name}) one FROM {table} WHERE tenant='{shop.id}' ORDER BY id DESC LIMIT 1) found"))
        # A name can be one text, or one per language; the owner reads the main language of the shop.
        called = called['en-GB'] if isinstance(called, dict) else called
        assert called and called not in key, (key, called)
        today[key] = called
    keys = list(today)

    def recorded(selections):
        one = uuid.uuid4().hex
        sql(f"INSERT INTO shop_releases(id,live_tenant,environment,selections,actor) VALUES('{one}','{shop.id}','{stage.id}','{json.dumps(selections)}','suite')")
        return one
    first, rest = recorded(['rule:gone', *keys[:4], keys[4]]), recorded(keys[4:])
    listed = history(shop)
    # Five are named, the list counts the others; a unit the shop no longer has keeps its number on the screen.
    assert listed[first]['names'] == {key: today[key] for key in keys[:4]}, (listed[first], today)
    assert listed[rest]['names'] == {key: today[key] for key in keys[4:]}, listed[rest]
    reader = shop.key('environments.read', 'settings.read')
    told = {one['id']: one for one in req('/api/environments', headers=reader)['releases']}[first]
    assert told['selections'] == listed[first]['selections'] and not {keys[0], keys[1]} & told['names'].keys(), told
    sql(f"DELETE FROM shop_releases WHERE id IN ('{first}','{rest}')")
    check('The history names products, categories, rules, flows, promotions and channels as the shop calls them today, and none the reader may not see')


def verify_every_kind():
    """One unit of every kind changes and one of each is new. All of it goes back, forth and back again."""
    shop = Kinds(req, BASE, sql, f'every-{SUFFIX}')
    shop.publish_pass('1.0.0', 1)
    before = units(shop)
    stage = Merging(shop, 'Everything')
    shop.edit(stage.id)
    shop.add(stage.id)
    shop.change(stage.owner, accessTerms={'seat': {'days': 41}})
    release = stage.release()['id']
    after, written = units(shop), rows(shop)
    new = after.keys() - before.keys()
    edited = changed(before, after) - new
    assert {key.split(':')[0] for key in edited} == {
        'appdata', 'asset', 'b2b-company', 'b2b-unit', 'category', 'channel', 'company', 'company-channel', 'document', 'experience', 'flow', 'input', 'offer',
        'order-workflow', 'pool', 'product', 'promotion', 'rule', 'settings', 'settings-channel'}, edited
    review = look(shop, release)
    found = states(review)
    assert (units(shop), rows(shop)) == (after, written) and 'blocked' not in review and review['open'] == 0, review.get('blocked')
    assert set(found) == {'back', 'off', 'stays'} and found['back'] == edited, found
    assert {key.split(':')[0] for key in found['stays']} == {'appdata', 'asset', 'experiment', 'input', 'pool', 'price-rule', 'sitemedia'} and found['off'] | found['stays'] == new, found
    assert review['inputs'] == ['input:mail_boss'] and 'boss@' not in json.dumps(review), review['inputs']
    check('The review names every unit a release changed with what becomes of it and writes nothing')

    taken = take(shop, release)
    back = units(shop)
    assert taken['id'] == f'{release}~1' and set(taken['written']) == found['back'] | found['off'] and set(taken['kept']) == found['stays'], taken
    # An added way of shipping stays in the settings, switched off, because an order may name it.
    assert changed(before, back) == new | {'settings'}, changed(before, back) ^ (new | {'settings'})
    methods = {method['id']: method['active'] for method in req(COMMERCE, headers=shop.owner)['data']['shipping']}
    assert methods.pop('by-hand') is False and all(methods.values()), methods
    assert changed(after, back) == found['back'] | found['off']
    assert shop.offer()['version'] == 3 and unit(review, 'price-rule:tenth_free@2.0.0')['reason'] == 'published'
    [boss] = [row for row in req('/api/automation', headers=shop.owner)['inputs'] if row['id'] == 'mail_boss']
    assert boss['data']['value'] == 'new-boss@bench.example.test'
    assert sql(f"SELECT count(*) FROM knowledge_chunks WHERE tenant='{shop.id}' AND document_id='{shop.source}'") == '1'
    business_release.verify(shop)
    check('One unit of every kind has the content from before the release again, read from the rows of the shop; what the release added is switched off and still there')

    listed = history(shop)
    assert listed[release]['takenBack']['id'] == taken['id'] and listed[taken['id']]['takesBack'] == release and listed[taken['id']]['recorded'], listed
    assert look(shop, release)['state'] == 'taken' and look(shop, release)['takenBack'] == listed[release]['takenBack']
    assert listed[release]['takenBack']['by'] == 'Record Owner', listed[release]
    verify_names(shop, stage)
    refused = take(shop, release, 409, seen='0' * 64)
    assert pointer(refused) == f"/release/taken/{taken['id']}", refused
    contents = req(f"/api/releases/{taken['id']}", headers=shop.owner)
    assert contents['takesBack'] == release and {one['key'] for one in contents['units'] if one['change']} == set(taken['written'])
    # The sandbox still has everything that went back, so its comparison lists it again.
    assert set(stage.comparison()) == set(taken['written']), set(stage.comparison()) ^ set(taken['written'])
    assert not any(change['conflict'] or change.get('merge') for change in stage.comparison().values())
    check('The history says which release was taken back, by whom and by which one; the sandbox lists its changes again')

    again = take(shop, taken['id'])
    assert again['id'] == f'{release}~2' and changed(after, units(shop)) == set(), changed(after, units(shop))
    assert shop.offer()['version'] == 4 and stage.comparison() == {}, (shop.offer()['version'], stage.comparison())
    third = take(shop, again['id'])
    assert third['id'] == f'{release}~3' and units(shop) == back
    assert pointer(take(shop, taken['id'], 409, seen='0' * 64)) == f'/release/taken/{release}~2'
    stage.release()
    assert units(shop) == after
    check('Taking back is a release of its own: it goes back too, only the last one of a chain does, and the sandbox can release its changes again')


def verify_later_changes(shop):
    """What a person changed after the release stays; the same place and every price wait."""
    page = Page(shop)
    sku, gone, other = (shop.product(name) for name in ('Helmet', 'Rope', 'Gloves'))
    edit(shop, sku, shop.owner, price=30)
    stage = Merging(shop, 'Spring')
    page.write(stage.owner, 'Build a boat', 'Bring an apron')
    for name, price in ((sku, 35), (gone, 12), (other, 9)):
        edit(shop, name, stage.owner, price=price, name=f'New {price}')
    release = stage.release()['id']
    page.write(shop.owner, second='Bring an apron and time')
    edit(shop, sku, shop.owner, name='Helmet for children')
    shop.order([{'referencedId': sku, 'quantity': 1}], f'later-{SUFFIX}')
    cart = shop.fill([{'referencedId': other, 'quantity': 1}])
    sql(' '.join(f"DELETE FROM {table} WHERE tenant='{shop.id}' AND {column}='{gone}';" for table, column in (
        ('product_channel_visibility', 'product_id'), ('product_translations', 'product_id'), ('products', 'id'))))
    review = look(shop, release)
    helmet, rope, text = f'product:{sku}', f'product:{gone}', '/content/blocks/more/text/en-GB'
    assert states(review)['waits'] == {PAGE, helmet, rope} and review['open'] == 3, states(review)
    places = open_places(review)
    [english] = sql(f"SELECT t.language_id FROM product_translations t JOIN languages l ON l.id=t.language_id WHERE t.tenant='{shop.id}' AND t.product_id='{sku}' AND l.locale LIKE 'en%'").split()
    name = f'/translations/{english}/name'
    assert set(places) == {(PAGE, text), (helmet, '/price_decimal'), (helmet, name), (rope, '')}, places.keys()
    assert places[PAGE, text] == ('Bring an apron and time', 'Bring gloves') and places[helmet, '/price_decimal'] == (35, 30), places
    assert next(place for place in unit(review, helmet)['merge']['conflicts'] if place['pointer'] == '/price_decimal')['terms']
    assert unit(review, f'product:{other}')['facts'] == {'carts': 1}, unit(review, f'product:{other}')
    before = units(shop)
    refused = take(shop, release, 409)['errors'][0]
    assert refused['kind'] == 'merge_conflict' and {one['key'] for one in refused['documents']} == {PAGE, helmet, rope} and units(shop) == before, refused
    choice = lambda **sides: {'revision': 0, 'decisions': sides['at']}
    decisions = {PAGE: choice(at={text: 'mine'}), helmet: choice(at={'/price_decimal': 'ai', name: 'mine'}), rope: choice(at={'': 'ai'})}
    review = look(shop, release, decisions=decisions)
    assert review['open'] == 0 and states(review)['merged'] == {PAGE, helmet} and 'blocked' not in review, (states(review), review.get('blocked'))
    # A price somebody saves between the review and the action is not what the person approved.
    edit(shop, sku, shop.owner, price=36)
    refused = take(shop, release, 409, seen=review['digest'], decisions=decisions)['errors'][0]
    assert refused['pointer'] == f'/release/looked/{release}' and 'look again' in refused['detail'], refused
    edit(shop, sku, shop.owner, price=35)
    take(shop, release, decisions=decisions)
    now = req(f'/api/merchant/products/{sku}', headers=shop.owner)
    assert page.texts() == ['Build something', 'Bring an apron and time'], page.texts()
    assert (now['commerce']['price'], now['translations']['en']['name'], now['commerce']['stock']) == (30, 'Helmet for children', 49), now
    back = req(f'/api/merchant/products/{gone}', headers=shop.owner)
    assert (back['commerce']['price'], back['commerce']['stock'], back['translations']['en']['name']) == (25, 0, 'Rope'), back
    refused = shop.place(cart, f'cart-{SUFFIX}', 409)
    assert 'review' in told(refused).lower(), refused
    check('Later changes stay, the same place, every price and a deleted product wait for a choice, and an approval holds only for what the person saw')

    # The sandbox does not lose sight of what the colleague wrote: only what went back is a change again.
    page.write(stage.owner, 'Build a ship')
    assert set(stage.comparison()) >= {PAGE, helmet, f'product:{other}'}
    changes = stage.comparison()
    assert not changes[PAGE].get('merge') or not changes[PAGE]['merge']['open'], changes[PAGE]
    stage.onto(PAGE, f'product:{other}')
    assert page.texts()[0] == 'Build a ship', page.texts()
    check('After a release went back its sandbox releases the corrected change without a question about it')


def verify_sale():
    """The earlier version of a model is sold again, whether the settings name it or not. Agreements keep the version they were made on."""
    for named in (True, False):
        shop = Fleet(f'sale-{named}-{SUFFIX}'.lower())
        shop.publish_fleet('1.0.0', 2)
        if named:
            shop.activate_version('1.0.0')
        first = shop.sell('1.0.0', f'first-{named}')
        waiting = shop.cart('1.0.0')
        stage = Merging(shop, 'New price')
        shop.publish_fleet('2.0.0', 5, stage.owner)
        if named:
            shop.activate_version('2.0.0', stage.owner)
        release = stage.release()['id']
        second, cart = shop.sell('2.0.0', f'second-{named}'), shop.cart('2.0.0')
        assert shop.sold() == ('2.0.0', 5)
        before, agreed = units(shop), carried(sql, shop.id)
        review = look(shop, release)
        assert review['sells'] == [{'model': MODEL, 'from': '2.0.0', 'to': '1.0.0'}] and 'blocked' not in review, review
        assert unit(review, f'model:{MODEL}@2.0.0')['reason'] == 'published'
        offer = unit(review, f'offer:offer:{MODEL}@2.0.0')
        assert offer['facts']['carts'] == 1 and unit(review, 'settings')['state'] == ('back' if named else 'sells'), review
        concerned = [fact for one in review['units'] for fact in (one.get('facts') or {}).get('agreements', [])]
        assert {'model': MODEL, 'version': '2.0.0', 'open': 1} in concerned, concerned
        left = look(shop, release, keep=['settings'])
        assert unit(left, 'settings')['state'] == 'left' and unit(left, 'settings')['before'] == unit(left, 'settings')['after'], left
        assert left['sells'] == [{'model': MODEL, 'from': '2.0.0', 'to': None}], left['sells']
        taken = take(shop, release)
        assert shop.sold() == ('1.0.0', 2) and moved(agreed, carried(sql, shop.id)) == [], moved(agreed, carried(sql, shop.id))
        refused = shop.place(cart, f'late-{named}-{SUFFIX}', 409)
        assert told(refused) == 'This offer is no longer sold; take it out of the cart', refused
        shop.place(waiting, f'waited-{named}-{SUFFIX}')
        shop.sell('1.0.0', f'third-{named}')
        assert (shop.bill(first, '2027-01'), shop.bill(second, '2027-01')) == (3500, 4400)
        named_now = req(COMMERCE, headers=shop.owner)['data'].get('activeBusinessModels')
        assert named_now == [{'id': MODEL, 'version': '1.0.0'}], named_now
        again = take(shop, taken['id'])
        assert shop.sold() == ('2.0.0', 5) and changed(before, units(shop)) == set() and again['id'].endswith('~2')
    check('The earlier version of a model is on sale again; its orders, the orders of the newer version and every record of value stay, and a cart with the newer offer is refused')


def verify_chosen_since():
    """A version somebody chose after the release stays the one on sale."""
    shop = Fleet(f'chosen-{SUFFIX}')
    shop.publish_fleet('1.0.0', 2)
    stage = Merging(shop, 'Two versions')
    shop.publish_fleet('2.0.0', 5, stage.owner)
    release = stage.release()['id']
    shop.publish_fleet('3.0.0', 7)
    assert shop.sold() == ('3.0.0', 7)
    review = look(shop, release)
    assert review['sells'] == [] and 'settings' not in {one['key'] for one in review['units']}, review
    take(shop, release)
    assert shop.sold() == ('3.0.0', 7)
    check('Taking a release back does not replace a version that went on sale after it')


def verify_app(shop):
    """An app goes back with its records. Values its earlier version does not know go only when a person says so."""
    old = notes()
    new = {**old, 'version': '1.1.0', 'entities': [{**old['entities'][0], 'fields': [*old['entities'][0]['fields'], {'name': 'place', 'kind': 'string', 'required': False}]}]}
    req('/api/apps', {'manifest': old}, shop.owner)

    def record(name, headers=None, **fields):
        path = '/api/apps/workshop_notes/entities/notes'
        known = next((row for row in req(path, headers=headers or shop.owner)['elements'] if row['id'] == name), {'revision': 0})
        req(path, {'id': name, 'revision': known['revision'], 'fields': {'title': name, 'done': False, **fields}}, headers or shop.owner)

    def rows():
        return {row['id']: row for row in req('/api/apps/workshop_notes/entities/notes', headers=shop.owner)['elements']}

    def version():
        return next(app for app in req('/api/apps', headers=shop.owner)['packages'] if app['id'] == 'workshop_notes')['version']
    record('first')
    stage = Merging(shop, 'Places')
    req('/api/apps', {'manifest': new}, stage.owner)
    record('first', stage.owner, done=True)
    release = stage.release()['id']
    assert version() == '1.1.0'
    quiet = look(shop, release)
    assert unit(quiet, 'app:workshop_notes')['state'] == 'back' and quiet['open'] == 0 and 'blocked' not in quiet, quiet
    record('second', place='Attic')
    # Nothing was lost when the person looked. Now something would be.
    assert pointer(take(shop, release, 409, seen=quiet['digest'])) == f'/release/looked/{release}'
    review = look(shop, release)
    app = unit(review, 'app:workshop_notes')
    assert (app['state'], app['reason'], app['facts']['losses']) == ('waits', 'values', [{'entity': 'notes', 'field': 'place', 'records': 1}]), app
    assert pointer(take(shop, release, 409)) == '/release/values/app:workshop_notes' and rows()['second']['place'] == 'Attic'
    stays = look(shop, release, apps={'workshop_notes': 'stay'})
    assert unit(stays, 'app:workshop_notes')['state'] == 'left' and unit(stays, 'appdata:workshop_notes:notes:first')['state'] == 'back' and 'blocked' not in stays, stays
    taken = take(shop, release, apps={'workshop_notes': 'stay'})
    assert version() == '1.1.0' and rows()['second']['place'] == 'Attic' and rows()['first']['done'] is False
    take(shop, taken['id'])
    assert rows()['first']['done'] is True
    # A second release, whose app goes back with its values.
    newer = {**new, 'version': '1.2.0', 'entities': [{**new['entities'][0], 'fields': [*new['entities'][0]['fields'], {'name': 'colour', 'kind': 'string', 'required': False}]}]}
    stage = Merging(shop, 'Colours')
    req('/api/apps', {'manifest': newer}, stage.owner)
    release = stage.release()['id']
    before = sorted(rows())
    record('second', place='Attic', colour='blue')
    record('third', colour='red')
    back = {'apps': {'workshop_notes': 'back'}}
    review = look(shop, release, **back)
    assert unit(review, 'app:workshop_notes')['facts']['losses'] == [{'entity': 'notes', 'field': 'colour', 'records': 2}] and 'blocked' not in review, review
    record('fourth', colour='green')
    assert pointer(take(shop, release, 409, seen=review['digest'], **back)) == f'/release/looked/{release}'
    taken = take(shop, release, **back)
    assert version() == '1.1.0' and sorted(rows()) == sorted([*before, 'fourth', 'third']) and 'colour' not in rows()['second'] and rows()['second']['place'] == 'Attic', rows()
    business_release.verify(shop)
    # The version that comes back has one field more than every record has now. A record nobody touched is no place that waits.
    again = look(shop, taken['id'])
    assert again['open'] == 0 and 'blocked' not in again and unit(again, 'app:workshop_notes')['state'] == 'back', again
    take(shop, taken['id'])
    assert version() == '1.2.0' and {row['colour'] for row in rows().values()} == {'blue', 'red', 'green', None} and rows()['second']['place'] == 'Attic', rows()
    business_release.verify(shop)
    check('An app goes back with its records and comes back with them; values that would be lost are counted and go only when a person says so, and only the ones the person saw')


def verify_later_release(shop):
    """A release goes back under a later one. What the later one needs stays, and the refusal names it."""
    sku, stage = shop.product('Tent'), Merging(shop, 'Rent the hall')
    edit(shop, sku, stage.owner, price=60)
    seat = str(uuid.uuid4())
    made = json.loads(json.dumps(req(f'/api/merchant/products/{sku}', headers=stage.owner)))
    fresh = {'id': seat, 'revision': 0, 'catalog': {**made['catalog'], 'productNumber': f'SEAT-{SUFFIX}'}, 'commerce': made['commerce'],
             'extra': {}, 'translations': {'en': {'name': 'Seat', 'description': 'One seat'}}}
    req('/api/merchant/products', fresh, stage.owner)
    shop.post('/capacity/pools', {'resourceKey': 'hall', 'totalCapacity': 3, 'unit': 'place'}, stage.owner)
    first = stage.release()['id']
    # Unrelated: another product. Related: a model on sale that sells the seat.
    other, later = shop.product('Mat'), Merging(shop, 'Something else')
    edit(shop, other, later.owner, price=5)
    later.release()
    sale = Merging(shop, 'Sell the seat')
    published_sale.publish(shop.call, sale.owner, 'hall-seat', [published_sale.part(published_sale.SLOT, seat, 'hall')])
    settings(sale.owner, lambda data: data.update(activeBusinessModels=[{'id': 'hall-seat', 'version': '1.0.0'}]))
    sale.release()
    before = units(shop)
    review = look(shop, first)
    assert states(review)['off'] == {f'product:{seat}'} and review['blocked']['status'] == 409 and 'hall-seat' in review['blocked']['detail'], review.get('blocked')
    refused = take(shop, first, 409)
    assert 'hall-seat' in told(refused) and units(shop) == before, refused
    keep = {'keep': [f'product:{seat}']}
    assert 'blocked' not in look(shop, first, **keep)
    take(shop, first, **keep)
    assert changed(before, units(shop)) == {f'product:{sku}'}, changed(before, units(shop))
    business_release.verify(shop)
    check('A release goes back under later ones; what a later release sells stays, and the refusal names the model')


def verify_added_app(shop):
    """An app that came with the release is switched off with its records and comes back with them."""
    stage = Merging(shop, 'A first page')
    page = Page.__new__(Page)
    page.shop = shop
    req('/api/apps', consent({'builtIn': 'site_builder'}), stage.owner)
    page.write(stage.owner, 'Build something', 'Bring gloves')
    release = stage.release()['id']
    after = units(shop)
    review = look(shop, release)
    assert unit(review, 'app:site_builder')['state'] == 'off' and unit(review, PAGE)['reason'] == 'app' and 'blocked' not in review, (states(review), review.get('blocked'))
    taken = take(shop, release)
    app = next(app for app in req('/api/apps', headers=shop.owner)['packages'] if app['id'] == 'site_builder')
    assert not app['active'] and sql(f"SELECT count(*) FROM app_records WHERE tenant='{shop.id}' AND app='site_builder'") == '1', app
    take(shop, taken['id'])
    assert units(shop) == after and page.texts() == ['Build something', 'Bring gloves']
    check('An app that came with a release is switched off, keeps its records and works again after the way back')


def verify_app_in_use(shop):
    """An app goes off together with the flow that uses it. It stays on while another app needs it, and only somebody with the rights of an app switches it on again."""
    app = notes()
    app['permissions'].append('orders.read')
    listing = {'name': 'entries', 'description': 'Read the notes', 'handler': 'list', 'entity': 'notes', 'public': False,
               'inputSchema': {'type': 'object', 'properties': {}, 'additionalProperties': False}, 'outputSchema': {'type': 'object'}}
    app['actions'].append(listing)
    saves = {'app': app['id'], 'action': 'save', 'arguments': {'id': 'ordered', 'fields': {'title': 'Ordered', 'done': False}}}
    noting = {**flow(words(*['Note it'] * 4), {'type': 'alwaysValid'}, step('tag', 'action.add.order.tag', {'tags': ['noted']})), 'action': 'app_action', 'appAction': saves}
    del noting['pipeline']
    stage = Merging(shop, 'Notes about orders')
    req('/api/apps', {'manifest': app}, stage.owner)
    req('/api/automation/flows/note_it', {'revision': 0, 'data': noting}, stage.owner, method='PUT')
    release = stage.release()['id']

    def on(name):
        return next(one for one in req('/api/apps', headers=shop.owner)['packages'] if one['id'] == name)['active']

    def runs():
        return next(one for one in req('/api/automation', headers=shop.owner)['flows'] if one['id'] == 'note_it')['data']['active']
    both = {f"app:{app['id']}", 'flow:note_it'}
    review = look(shop, release)
    assert states(review)['off'] == both and 'blocked' not in review, review
    taken = take(shop, release)['id']
    assert (on(app['id']), runs()) == (False, False)
    helper = shop.key('environments.read', 'environments.manage', 'apps.read', 'apps.manage', 'automation.manage')
    review = look(shop, taken, headers=helper)
    assert review['blocked']['status'] == 403 and take(shop, taken, 403, helper, seen=review['digest']) and not on(app['id']), review['blocked']
    again = take(shop, taken)['id']
    assert (on(app['id']), runs()) == (True, True)
    # Another app reads the notes through a port since.
    port = {'name': 'workshop.notes', 'version': '1.0.0', 'action': 'entries', 'inputSchema': listing['inputSchema'], 'outputSchema': listing['outputSchema']}
    req('/api/apps', {'manifest': app, 'contract': {'app': app['id'], 'version': app['version'], 'provides': [port]}}, shop.owner)
    reader = {**notes(), 'id': 'notes_reader'}
    req('/api/apps', {'manifest': reader, 'contract': {'app': reader['id'], 'version': reader['version'], 'consumes': [{'name': port['name'], 'version': '^1.0'}]}}, shop.owner)
    before = units(shop)
    review = look(shop, again)
    against = review['blocked']
    assert (against['unit'], against['status'], against['pointer']) == (f"app:{app['id']}", 409, '/contract/provides') and 'notes_reader' in against['detail'], against
    refused = take(shop, again, 409)
    assert 'notes_reader' in told(refused) and units(shop) == before and on(app['id']), refused
    take(shop, again, keep=[f"app:{app['id']}"])
    assert (on(app['id']), on('notes_reader'), runs()) == (True, True, False)
    check('An app and the flow that uses it go off together; an app another one needs stays on, and only who has the rights of an app switches it on again')


def verify_model_in_the_way():
    """A refusal that speaks of a model says which part of the release can stay so that the rest goes back."""
    def leaves(shop, release, against, unit, **asked):
        """The review names the unit; with it left as it is the rest goes back."""
        before = units(shop)
        found = look(shop, release, **asked)
        blocked = found['blocked']
        assert (blocked['pointer'], blocked['unit'], blocked['status']) == (against, unit, 409), blocked
        assert unit in states(found)['back'] and pointer(take(shop, release, 409, **asked)) == against and units(shop) == before
        asked['keep'] = [*asked.get('keep', []), unit]
        found = look(shop, release, **asked)
        assert 'blocked' not in found and unit in states(found)['left'], found
        take(shop, release, **asked)
        assert changed(before, units(shop)) == {goods}, changed(before, units(shop)) ^ {goods}

    # A model that went on sale since needs the version of the app the release brought.
    shop = Shop(req, f'app-of-model-{SUFFIX}')
    app = {**notes(), 'id': 'gift_notes'}
    req('/api/apps', {'manifest': {**app, 'version': '1.0.0'}}, shop.owner)
    sku, stage = shop.product('Ribbon'), Merging(shop, 'Notes for gifts')
    goods = f'product:{sku}'
    req('/api/apps', {'manifest': {**app, 'version': '2.0.0'}}, stage.owner)
    edit(shop, sku, stage.owner, price=9)
    release = stage.release()['id']
    body = {'rootId': 'gifts', 'versionReq': '=1.0.0', 'definitions': [], 'bindApps': [{'app': 'gift_notes'}],
            'composeProfiles': [{'id': 'digital-access', 'version': '1.0.0', 'products': {}}]}
    preview = req(f'{COMMERCE}/models/compile', {**body, 'previewOnly': True}, shop.owner)
    req(f'{COMMERCE}/models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, shop.owner)
    settings(shop.owner, lambda data: data.update(activeBusinessModels=[{'id': 'gifts', 'version': '1.0.0'}]))
    leaves(shop, release, '/release/app/gifts@1.0.0', 'app:gift_notes')

    # Somebody keeps the settings, which sell the newer version, and the offer from before sells the earlier one.
    shop = Pass(f'offer-of-model-{SUFFIX}')
    shop.publish_pass('1.0.0', 7)
    shop.put_on_sale('1.0.0')
    sku, stage = shop.product('Lanyard'), Merging(shop, 'Longer pass')
    goods = f'product:{sku}'
    shop.publish_pass('2.0.0', 30, stage.owner)
    shop.put_on_sale('2.0.0', stage.owner)
    edit(shop, sku, stage.owner, price=4)
    release = stage.release()['id']
    leaves(shop, release, '/release/sale/pass@2.0.0', 'offer:offer:pass', keep=['settings'])
    assert shop.sold() == ('2.0.0', 2, 30), shop.sold()
    check('A refusal about a model or a port says which app or offer can stay; with that one left as it is the rest goes back')


def verify_refused(shop):
    """A unit that cannot go back is named with the reason, and everything else goes back without it."""
    machine = release_manifest.default_workflow()
    machine['states'].insert(1, {'id': 'waiting', 'label': dict.fromkeys(('en', 'de', 'fr', 'es'), 'Waiting'), 'terminal': False})
    machine['transitions'].insert(0, {'id': 'wait', 'from': 'placed', 'to': 'waiting', 'label': dict.fromkeys(('en', 'de', 'fr', 'es'), 'Wait')})
    machine['transitions'].insert(1, {'id': 'go_on', 'from': 'waiting', 'to': 'in_progress', 'label': dict.fromkeys(('en', 'de', 'fr', 'es'), 'Go on')})
    sku = shop.product('Ladder')
    stage = Merging(shop, 'A waiting room')
    sql(f"INSERT INTO order_state_machines(tenant,data) VALUES('{stage.id}',$j${json.dumps(machine)}$j$) ON CONFLICT(tenant) DO UPDATE SET data=EXCLUDED.data")
    edit(shop, sku, stage.owner, price=80)
    shop.post('/capacity/pools', {'resourceKey': 'hall', 'totalCapacity': 5, 'unit': 'place'}, stage.owner)
    release = stage.release()['id']
    order = shop.order([{'referencedId': sku, 'quantity': 1}], f'room-{SUFFIX}')
    row = req(f'/api/merchant/orders/{order}', headers=shop.owner)
    req(f'/api/merchant/orders/{order}/transition', {'revision': row['revision'], 'kind': 'order', 'state': 'waiting'}, shop.owner)
    before = units(shop)
    review = look(shop, release)
    assert review['blocked']['unit'] == 'order-workflow' and review['blocked']['status'] == 409 and 'active order state' in review['blocked']['detail'], review.get('blocked')
    refused = take(shop, release, 409)['errors'][0]
    assert refused['pointer'] == '/release/unit/order-workflow' and units(shop) == before, refused
    assert look(shop, release, 400, keep=['product:else'])['errors'][0]['detail'].startswith('product:else')
    keep = {'keep': ['order-workflow']}
    review = look(shop, release, **keep)
    assert unit(review, 'order-workflow')['state'] == 'left' and 'blocked' not in review, review
    done = take(shop, release, **keep)
    assert done['kept'] == ['order-workflow', 'pool:hall'] and changed(before, units(shop)) == {f'product:{sku}'}, done
    assert pointer(take(shop, done['id'], keep=[f'product:{sku}'], seen=look(shop, done['id'], keep=[f'product:{sku}'])['digest'], expected=409)) == f"/release/nothing/{done['id']}"
    check('A state an order is in keeps the workflow; the review names it with its sentence, and without it the release goes back')


def verify_group(shop):
    """A customer group a release brought stays while a customer belongs to it, when the release goes back and when a sandbox removes it."""
    def groups(headers=shop.owner):
        return [group['id'] for group in req(COMMERCE, headers=headers)['data']['customerGroups']]

    def belongs(group):
        sql(f"UPDATE customers SET group_name='{group}' WHERE tenant='{shop.id}' AND id='{customer}'")
    sku, stage = shop.product('Vise'), Merging(shop, 'Club members')
    person = {'firstName': 'Synthetic', 'lastName': 'Member', 'name': 'Synthetic Member'}
    customer = req('/api/merchant/customers', {
        'email': f'club-{SUFFIX}@example.test', 'profile': person, 'customerGroup': 'consumer', 'requestKey': f'club-{SUFFIX}', 'shippingAddress': None,
        'billingAddress': {**person, 'street': 'Fixture Street 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}}, shop.owner)['id']
    known = groups()
    settings(stage.owner, lambda data: data['customerGroups'].append({**data['customerGroups'][0], 'id': 'club'}))
    edit(shop, sku, stage.owner, price=64)
    release = stage.release()['id']
    belongs('club')
    before = units(shop)
    blocked = look(shop, release).get('blocked')
    assert blocked and (blocked['unit'], blocked['detail']) == ('settings', 'Customer group is assigned to customers'), blocked
    assert take(shop, release, 400)['errors'][0]['pointer'] == '/release/unit/settings' and units(shop) == before
    taken = take(shop, release, keep=['settings'])['id']
    assert changed(before, units(shop)) == {f'product:{sku}'} and groups() == [*known, 'club'], groups()
    settings(stage.owner, lambda data: data['customerGroups'].pop())
    refused = stage.release(expected=400)
    assert told(refused) == 'Customer group is assigned to customers' and groups() == [*known, 'club'], refused
    belongs(known[0])
    stage.release()
    assert groups() == known and history(shop)[release]['takenBack']['id'] == taken
    check('A customer group stays while a customer belongs to it: the review names the settings, and neither the way back nor a release of a sandbox removes it')


def verify_facts(shop):
    """Flows that ran, and bookings above the capacity that comes back."""
    shop.post('/capacity/pools', {'resourceKey': 'room', 'totalCapacity': 2, 'unit': 'place'})
    greet = flow(words(*['Greet'] * 4), {'type': 'alwaysValid'}, step('tag', 'action.add.order.tag', {'tags': ['hello']}))
    req('/api/automation/flows/greet_all', {'revision': 0, 'data': greet}, shop.owner, method='PUT')
    sku, stage = shop.product('Chair'), Merging(shop, 'More room')
    shop.post('/capacity/pools', {'resourceKey': 'room', 'totalCapacity': 6, 'unit': 'place'}, stage.owner)
    greet['pipeline']['nodes'][0]['config']['tags'] = ['welcome']
    req('/api/automation/flows/greet_all', {'revision': 1, 'data': greet}, stage.owner, method='PUT')
    release = stage.release()['id']
    start = int(time.time()) // 3600 * 3600 + 86400
    for name, window, quantity in (('one', (0, 2), 3), ('two', (1, 3), 2), ('three', (5, 6), 4)):
        shop.post('/capacity/reserve', {'id': f'{name}-{SUFFIX}', 'resourceKey': 'room', 'startsAt': start + window[0] * 3600, 'endsAt': start + window[1] * 3600, 'quantity': quantity})
    shop.order([{'referencedId': sku, 'quantity': 1}], f'greeted-{SUFFIX}')
    until('the flow', lambda: sql(f"SELECT count(*) FROM flow_jobs WHERE tenant='{shop.id}' AND flow='greet_all' AND state='completed'") == '1')
    # An agent holds two places beside the third booking; only the kernel knows them.
    agent = req(f'{COMMERCE}/eis/action-space', headers=shop.owner)['actor']
    shop.post('/eis/setup', {
        'principals': [{'id': agent, 'partyRef': agent.removeprefix('principal:'), 'displayKind': 'agent', 'active': True}],
        'mandates': [{'id': 'holds', 'principalId': agent, 'role': 'operator', 'allowedActions': ['reserve_allocation'], 'active': True}]})
    slot = {'slotStartSecs': start + 5 * 3600, 'slotEndSecs': start + 6 * 3600}
    held = rpc(shop.owner, 'tools/call', name='commerce.eis.reserve_allocation', arguments={'poolId': 'pool:room', 'quantity': 2, 'ttlSeconds': 900, **slot})
    assert not held['isError'], held
    review = look(shop, release)
    assert unit(review, 'pool:room')['facts'] == {'booked': 6} and unit(review, 'flow:greet_all')['facts'] == {'runs': {'done': 1, 'waiting': 0}}, review['units']
    held = carried(sql, shop.id)
    take(shop, release)
    assert moved(held, carried(sql, shop.id)) == [], [(t, held[t] ^ carried(sql, shop.id)[t]) for t in moved(held, carried(sql, shop.id))]
    assert sql(f"SELECT total_capacity FROM capacity_pools WHERE tenant='{shop.id}' AND resource_key='room'") == '2'
    check('The review counts the runs of a flow and the bookings at the busiest moment, those of an agent included; bookings above the earlier capacity stay')


def rpc(headers, method, **params):
    """The answer of the hosted tools; none where the caller may not use them."""
    return req('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params}, headers).get('result')


def verify_rights(shop):
    """Taking back needs the right to manage environments and the right to write every unit, and shows only what the person may read."""
    sku, stage = shop.product('Bench'), Merging(shop, 'Rights to it')
    edit(shop, sku, stage.owner, price=70)
    settings(stage.owner, lambda data: data['shipping'][0].update(price=8))
    release = stage.release()['id']
    before = units(shop)
    look(shop, release, 403, shop.key('environments.read', 'catalog.write', 'settings.write'))
    reader = shop.key('environments.read', 'environments.manage', 'settings.read', 'settings.write')
    review = look(shop, release, headers=reader)
    product = unit(review, f'product:{sku}')
    assert product['hidden'] and not {'before', 'after', 'merge', 'facts'} & set(product) and unit(review, 'settings')['before'], review
    assert review['blocked']['unit'] == f'product:{sku}' and review['blocked']['status'] == 403, review['blocked']
    assert take(shop, release, 403, reader, seen=review['digest'])['errors'][0]['pointer'] == f'/release/unit/product:{sku}'
    writer = shop.key('environments.read', 'environments.manage', 'settings.read', 'settings.write', 'catalog.read')
    review = look(shop, release, headers=writer)
    assert review['blocked']['unit'] == f'product:{sku}' and take(shop, release, 403, writer, seen=review['digest']), review['blocked']
    assert units(shop) == before
    assert look(shop, release, 404, {**Shop(req, f'other-{SUFFIX}').owner})
    look(shop, uuid.uuid4().hex, 404)
    look(shop, req(f'/api/releases/{release}', headers=shop.owner)['parent']['id'], 400)
    review = look(shop, release, headers=reader, keep=[f'product:{sku}'])
    assert 'blocked' not in review, review
    # An agent reads the same, and no tool takes a release back.
    tools = {tool['name'] for tool in rpc(shop.owner, 'tools/list')['tools']}
    assert {'merchant.release.list', 'merchant.release.review_take_back'} == {name for name in tools if name.startswith('merchant.release.')}, tools
    listed = rpc(shop.owner, 'tools/call', name='merchant.release.list', arguments={})['structuredContent']['releases']
    assert listed == req('/api/environments', headers=shop.owner)['releases'] and listed[0]['id'] == release, listed
    told = rpc(reader, 'tools/call', name='merchant.release.review_take_back', arguments={'id': release, 'keep': [f'product:{sku}']})
    assert told['structuredContent'] == review, told
    watcher = shop.key('environments.read')
    assert not any(tool['name'].startswith('merchant.release.') for tool in rpc(watcher, 'tools/list')['tools'])
    refused = rpc(watcher, 'tools/call', name='merchant.release.review_take_back', arguments={'id': release})
    assert refused is None or refused.get('isError'), refused
    take(shop, release, 200, reader, seen=review['digest'], keep=[f'product:{sku}'])
    assert changed(before, units(shop)) == {'settings'}
    check('A person who may not write or not read a unit cannot take it back and sees no value of it; without that unit the rest goes back')


def verify_once(shop):
    """Two people take the same release back at the same moment, and an old release has no recorded contents."""
    sku, stage = shop.product('Stool'), Merging(shop, 'Twice')
    edit(shop, sku, stage.owner, price=20)
    release = stage.release()['id']
    seen = look(shop, release)['digest']

    def one(_):
        try:
            return take(shop, release, seen=seen)['id']
        except AssertionError as refused:
            return refused.args[0][1]
    with ThreadPoolExecutor(4) as pool:
        answers = sorted(map(str, pool.map(one, range(4))))
    assert answers == sorted(['409', '409', '409', f'{release}~1']), answers
    assert sql(f"SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}' AND id LIKE '{release}~%'") == '1'
    old = uuid.uuid4().hex
    sql(f"INSERT INTO shop_releases(id,live_tenant,environment,selections,actor) VALUES('{old}','{shop.id}','{stage.id}','[]','suite')")
    assert look(shop, old)['state'] == 'notRecorded' and history(shop)[old]['recorded'] is False
    take(shop, old, 404, seen='0' * 64)
    check('Of several people who take a release back at once exactly one does; an old release without recorded contents says so')


def verify_buyers():
    """People order while a release goes back. Each order has the price of one side, with and without stocked goods."""
    shop = Pass(f'buyers-{SUFFIX}')
    shop.publish_pass('1.0.0', 1)
    lamp, stage = shop.product('Lamp'), Merging(shop, 'Dearer')
    for sku, price in ((lamp, 35), (shop.item, 28)):
        edit(shop, sku, stage.owner, price=price)
    release = stage.release()['id']
    with ThreadPoolExecutor(6) as pool:
        carts = list(pool.map(lambda number: (shop.cart(1), 2800) if number % 2 else (shop.fill([{'referencedId': lamp, 'quantity': 1}]), 3500), range(40)))
    assert all(round(float(cart['price']['totalPrice']) * 100) == price for (_, cart), price in carts)
    seen, started, back = look(shop, release)['digest'], threading.Semaphore(0), threading.Event()

    def buy(numbered):
        number, ((buyer, cart), price) = numbered
        if number >= 36:
            back.wait(60)
        try:
            shop.place((buyer, cart), f'buyer-{number}-{SUFFIX}')
            return price
        except AssertionError as refused:
            assert refused.args[0][1] == 409, refused
            return json.loads(refused.args[0][3])['errors'][0]['detail']
        finally:
            started.release()

    def goes_back():
        for _ in range(8):
            started.acquire()
        try:
            return take(shop, release, seen=seen)['id']
        finally:
            back.set()
    with ThreadPoolExecutor(9) as pool:
        taken = pool.submit(goes_back)
        answers = list(pool.map(buy, enumerate(carts)))
        assert taken.result() == f'{release}~1'
    refused = [answer for answer in answers if isinstance(answer, str)]
    assert len(refused) >= 4 and len(answers) - len(refused) >= 8 and set(answers[36:]) <= set(refused), answers
    assert all('review' in told or 'Review' in told or 'changed' in told for told in refused), set(refused)
    paid = sorted(sql(f"SELECT round((data#>>'{{price,totalPrice}}')::numeric*100)::bigint FROM orders WHERE tenant='{shop.id}'").split())
    assert paid == sorted(str(answer) for answer in answers if not isinstance(answer, str)), (paid, answers)
    left = sql(f"SELECT stock FROM products WHERE tenant='{shop.id}' AND id='{lamp}'")
    assert int(left) == 50 - paid.count('3500'), (left, paid)
    prices = [float(shop.fill([{'referencedId': lamp, 'quantity': 1}])[1]['price']['totalPrice']), float(shop.cart(1)[1]['price']['totalPrice'])]
    assert prices[0] == 25, prices
    check(f'{len(paid)} of 40 people ordered at the price they saw while the release went back, {len(refused)} were told to look again, and the stock is exact')


def verify_killed():
    """The server is killed while a release goes back. The shop holds everything from before or everything from after, and so does each reader."""
    host = Installation('taking_back', secrets.token_hex(32))
    try:
        host.install()
        shop = Shop(host.call, f'killed-{SUFFIX}')
        goods = [shop.product(f'Thing {number}') for number in range(6)]

        def change(name, headers, amount, room):
            for sku in goods:
                known = shop.req(f'/api/merchant/products/{sku}', headers=headers)
                known['commerce']['price'], known['translations']['en']['name'] = amount, f'{name} {amount}'
                known['commerce'].pop('stock')
                shop.req(f'/api/merchant/products/{sku}', known, headers, method='PUT')
            greet = flow(words(*[name] * 4), {'type': 'alwaysValid'}, step('tag', 'action.add.order.tag', {'tags': [name]}))
            known = [row['revision'] for row in shop.req('/api/automation', headers=headers)['flows'] if row['id'] == 'greet']
            shop.req('/api/automation/flows/greet', {'revision': known[0] if known else 0, 'data': greet}, headers, method='PUT')
            shop.post('/capacity/pools', {'resourceKey': 'hall', 'totalCapacity': room, 'unit': 'place'}, headers)
        change('Before', shop.owner, 25, 4)
        stage = Merging(shop, 'Everything new')
        change('Released', stage.owner, 40, 6)
        release = stage.release()['id']
        read = f"""SELECT jsonb_build_array(
            (SELECT jsonb_agg(jsonb_build_array(id,price_decimal,name) ORDER BY id) FROM products WHERE tenant='{shop.id}'),
            (SELECT jsonb_agg(jsonb_build_array(product_id,language_id,name) ORDER BY product_id,language_id) FROM product_translations WHERE tenant='{shop.id}'),
            (SELECT data FROM commerce_flows WHERE tenant='{shop.id}' AND id='greet'),
            (SELECT total_capacity FROM capacity_pools WHERE tenant='{shop.id}'),
            (SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}'), (SELECT count(*) FROM shop_releases WHERE live_tenant='{shop.id}'))"""
        after, readings, over = host.sql(read), set(), threading.Event()

        def reader():
            while not over.is_set():
                readings.add(host.sql(read))
        seen = look(shop, release)['digest']
        assert host.sql(read) == after

        def interrupted():
            """Asks for the take-back; the connection ends when the server is killed."""
            try:
                return take(shop, release, seen=seen)
            except (OSError, urllib.error.URLError) as lost:
                return lost

        def killed(until_it):
            with ThreadPoolExecutor(1) as pool:
                asked = pool.submit(interrupted)
                until_it()
                host.server.send_signal(signal.SIGKILL)
                host.server.wait(timeout=10)
                return asked.result()
        watch = threading.Thread(target=reader)
        watch.start()
        try:
            for table, written in (('capacity_pools', 'products'), ('release_manifests', 'products')):
                held = Held(f'LOCK TABLE {table} IN SHARE MODE', host.database)
                try:
                    killed(lambda: until(f'the action waits for {table}', held.waits))
                finally:
                    held.release()
                until('the lost session is gone', lambda: host.sql(f"SELECT count(*) FROM pg_locks l JOIN pg_class c ON c.oid=l.relation WHERE c.relname='{written}' AND l.mode='RowExclusiveLock' AND l.database=(SELECT oid FROM pg_database WHERE datname=current_database())") == '0')
                assert host.sql(read) == after, table
                host.start()
                assert history(shop)[release].get('takenBack') is None and look(shop, release)['digest'] == seen, table
            check('A server that is killed while it writes a release back leaves everything as it was, and the same approval still holds')
            count = int(host.sql(f"SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}'"))
            killed(lambda: until('the commit', lambda: int(host.sql(f"SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}'")) > count))
            back = host.sql(read)
        finally:
            over.set()
            watch.join()
        host.start()
        assert host.sql(read) == back != after and pointer(take(shop, release, 409, seen=seen)) == f'/release/taken/{release}~1'
        now = shop.req(f'/api/merchant/products/{goods[3]}', headers=shop.owner)
        assert (now['commerce']['price'], now['translations']['en']['name']) == (25, 'Before 25'), now
        assert readings == {after, back}, len(readings)
        check('A server that is killed right after the commit has taken the release back once; whoever read the shop meanwhile saw one of the two states')
    finally:
        host.remove()


def main():
    verify_every_kind()
    verify_sale()
    verify_chosen_since()
    verify_model_in_the_way()
    verify_buyers()
    verify_killed()
    for case in (verify_later_changes, verify_later_release, verify_app, verify_added_app, verify_app_in_use, verify_refused, verify_group, verify_facts, verify_rights, verify_once):
        case(Shop(req, f"{case.__name__.removeprefix('verify_').replace('_', '-')}-{SUFFIX}"))


if __name__ == '__main__':
    main()
