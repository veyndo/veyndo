#!/usr/bin/env python3
"""A shop takes over an improved version of its business and keeps its own changes; the release that brought it goes back in one step.

Two installations with own keys and databases, as in `business_package.py`: the publisher packs three versions and is switched off. The other shop
changed a page and the amount of a promotion meanwhile, lends a tool and sells. The second version is taken over in a sandbox: what only the publisher
changed arrives, the page stays, and the one place both changed waits for a person. The release goes back and forth while orders, a payment, stock and
the rental stay. The third version brings a new version of the model the shop sells in a version of its own, which is one choice. At the end the shop
moves to a third installation and takes the release back there. HTTP and PostgreSQL; synthetic data only.
"""
import json
import os
import subprocess
import sys
import tempfile
import urllib.parse
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import release_manifest
import release_take_back
from business_package import OWN, apart, at_rest, cli, mcp, reason, untouched
from release_take_back import look, open_places, pointer, take, units
from shop_move import digest_of, told
from testing import business_files as files
from testing import offline, published_sale
from testing.carried_tables import carried, moved
from testing.installation import Installation, until
from testing.move_provider import DESK, Provider
from testing.moving_business import DEPOSIT, Business, second_factor
from testing.packaged_business import MODEL, OFFER, PAGE, Gateway
from testing.runtime import ROOT
from testing.upgraded_business import APP, POOL, PROMOTION, RULE, SELLS, TAGGING, Heir, Origin, changed, parts, rewrite, sell, without

MARK = uuid.uuid4().hex[:8]
OWN_TEXT = {'de-DE': 'Bau, was du willst', 'en-GB': 'Build what you like'}
DAY = ('place', 'helmet', 'member')
GONE = 'This offer is no longer sold; take it out of the cart'


def passed(text):
    print('PASS', text, flush=True)


def url(host):
    """The database of an installation for the administrator who sees every row."""
    return urllib.parse.urlunsplit(urllib.parse.urlsplit(os.environ['DATABASE_URL'])._replace(path='/' + host.database))


def rows(heir, host=None):
    """Every unit of the live shop, read from its rows; what the app of the shop noted down is left out."""
    return {key: value for key, value in units(heir.shop, url(host or heir.host)).items() if not key.startswith('appdata:workshop_notes:')}


def differs(before, after):
    return release_take_back.changed(before, after)


def states(review):
    found = {}
    for unit in review['units']:
        found.setdefault(unit['state'], set()).add(unit['key'])
    return found


def choice(**sides):
    return {key: {'revision': 0, 'decisions': places} for key, places in sides['of'].items()}


def script(host, shop, release):
    """The independent script reads what a release that took another one back changed."""
    run = subprocess.run([sys.executable, str(ROOT / 'scripts/release_manifest.py'), '--shop', shop, '--take-back', release, '--database-url', url(host)],
                         cwd=ROOT, capture_output=True, text=True)
    assert run.stdout, run.stderr
    report = json.loads(run.stdout.splitlines()[-1])
    assert (run.returncode == 0) == (report['differences'] == []), run.stdout
    # One unit the release has nothing to do with is another one in its manifest: the script names it.
    altered = Altered(shop, url(host))
    altered.release = release
    found = release_manifest.taken_back(altered, release)['differences']
    assert [one['unit'] for one in found] == [PAGE], found
    return report


class Altered(release_manifest.Database):
    """The database with another page in the manifest of one release."""

    def rows(self, columns, source, **values):
        found = super().rows(columns, source, **values)
        if columns != 'id, document':
            return found
        document = json.loads(dict(found)[self.release])
        own = {unit['key']: unit for unit in document['units']}
        own[PAGE]['digest'] = own[RULE]['digest']
        return [[name, json.dumps(document) if name == self.release else text] for name, text in found]


def takes_over(target, provider, name, packages, products):
    """The first version goes live and is changed; the shop lends a tool on an agreement of its own."""
    heir = Heir(target, f'{name}-{MARK}', products, main='en-GB')
    late = heir.environment('Made before the business came')
    heir.adopt(packages['1.0.0'], OWN_TEXT, 7)
    business = Business.__new__(Business)
    business.host, business.provider, business.name, business.shop = target, provider, heir.shop.id, heir.shop
    business.orders, business.attempts, business.buyers = {}, {}, {}
    business.connect()
    business.lend()
    assert heir.saves() == 7 and business.rental()['depositCapturedMinor'] == 0
    heir.late, heir.business = late, business
    return heir


def upgrades(target, heir, packages):
    """Four improvements arrive, the page stays, one place waits; without a choice nothing is written."""
    second, sandbox = packages['2.0.0'], heir.environment('Second version')
    review = heir.look(second, sandbox)
    found = states(review)
    helmet = f'product:{heir.shop.products[1]}'
    assert (found['taken'], found['kept'], found['waits']) == ({helmet, TAGGING, POOL, APP}, {PAGE}, {PROMOTION}), found
    assert open_places(review) == {(PROMOTION, '/amount'): (7, 6)} and set(found) == {'taken', 'kept', 'waits', 'same'}, (open_places(review), found)
    assert {name: review['upgrade'][name] for name in ('from', 'to')} == {'from': '1.0.0', 'to': '2.0.0'}, review['upgrade']
    assert review['upgrade']['counts'] == {'taken': 4, 'kept': 1, 'waits': 1, 'same': len(found['same'])}, review['upgrade']
    # The shop stated its values once, and everything that acts or charges was approved with the first version.
    assert review['asks'] == [] and review['against'] == [] and {one['name']: (one['settled'], one['suggested']) for one in review['inputs']} == {
        'mail': (True, OWN['mail']), 'webhook': (True, OWN['webhook'])}, (review['asks'], review['against'], review['inputs'])
    before = at_rest(target)
    refused = heir.take(second, review, sandbox, 409, inputs={})['errors'][0]
    assert refused['kind'] == 'merge_conflict' and [(one['key'], [place['pointer'] for place in one['conflicts']]) for one in refused['documents']] == [(PROMOTION, ['/amount'])], refused
    untouched(target, before, 'a place nobody decided')
    mine = {'decisions': choice(of={PROMOTION: {'/amount': 'mine'}})}
    assert reason(heir.take(second, review, sandbox, 409, inputs={}, **mine)) == 'looked'
    assert reason(heir.take(second, review, sandbox, 409, inputs={'mail': 'somebody@example.test'})) == 'input'
    untouched(target, before, 'a choice the review did not show, or another value for an input')
    passed('What only the publisher changed arrives, what only the shop changed stays, and the one place both changed waits with both values')

    seen = heir.look(second, sandbox, **mine)
    # Somebody saves the promotion between the review and the import.
    rewrite(heir.shop, 'promotions', 'first_day', lambda promotion: promotion.update(amount=8), heir.at(sandbox))
    assert reason(heir.take(second, seen, sandbox, 409, inputs={}, **mine)) == 'looked'
    rewrite(heir.shop, 'promotions', 'first_day', lambda promotion: promotion.update(amount=7), heir.at(sandbox))
    live = rows(heir)
    done = heir.upgrade(second, sandbox, **mine)
    assert set(done['written']) == {helmet, TAGGING, POOL, APP} and done['off'] == [], done
    assert rows(heir) == live and heir.upgrade(second, sandbox, **mine)['replayed'] is True
    changes = {change['key']: change for change in heir.host.call(f'/api/environments/{sandbox}/diff', headers=heir.shop.owner)['changes']}
    origin = 'business:werkstatt/bench-day'
    assert set(changes) == {*done['written'], origin} and set(changes[origin]['needs']) == set(done['written']), (changes.keys(), changes[origin].get('needs'))
    chosen = [{'key': key, 'digest': change['digest']} for key, change in changes.items() if key != TAGGING]
    refused = heir.host.call(f'/api/environments/{sandbox}/release', {'approve': True, 'selections': chosen}, heir.shop.owner, 409)
    assert pointer(refused) == f'/release/business/{TAGGING}' and rows(heir) == live, refused
    release = heir.release(sandbox)['id']
    now = rows(heir)
    assert differs(live, now) == set(changes) and heir.page(heir.shop.owner)['content']['blocks'][0]['text']['de-DE'] == OWN_TEXT['de-DE']
    assert heir.saves() == 7 and now[PAGE] == live[PAGE]
    passed('With the choice of a person the version arrives as a whole and is released only as a whole; the own text and the own amount are live')
    return release, live, now


def goes_on_selling(target, heir):
    """An order with a flow run and a payment, a cart left open and a note only the new version of the app can keep."""
    order = heir.buy(*DAY)
    until('the flows', lambda: target.sql(f"SELECT count(*) FROM flow_jobs WHERE tenant='{heir.shop.id}' AND flow='tag_workshop' AND state='completed'") != '0')
    tags = heir.shop.req(f'/api/merchant/orders/{order}', headers=heir.shop.owner)['automation']['tags']
    assert tags == ['workshop', 'bench'], tags
    label = 'paid'
    heir.business.pay(label)
    heir.business.capture(label)
    until('the payment', lambda: heir.business.payment(label)['capturedMinor'] == 5000)
    heir.note('attic', place='Under the roof')
    return heir.cart(*DAY)


def takes_back(target, heir, way, release, live, after):
    """The release goes back in one step. Orders, the payment, stock, bookings and the rental are what they were."""
    waiting = goes_on_selling(target, heir)
    # What the shop made after the release, such as the product that was paid, is no part of it.
    made = differs(after, rows(heir))
    at_rest(target)
    review = look(heir.shop, release)
    app = release_take_back.unit(review, APP)
    assert (app['state'], app['facts']['losses']) == ('waits', [{'entity': 'notes', 'field': 'place', 'records': 1}]), app
    helmet = f'product:{heir.shop.products[1]}'
    concerned = {helmet, TAGGING, POOL, 'business:werkstatt/bench-day'}
    chosen = {'apps': {'workshop_notes': way}}
    review = look(heir.shop, release, **chosen)
    assert release_take_back.states(review)['back'] == concerned | ({APP} if way == 'back' else set()) and 'blocked' not in review, review
    held = carried(target.sql, heir.shop.id)
    taken = take(heir.shop, release, **chosen)['id']
    left = moved(held, carried(target.sql, heir.shop.id))
    assert left == [], left
    kept = {APP} if way == 'stay' else set()
    assert made.isdisjoint(after) and differs(live, rows(heir)) == kept | made, differs(live, rows(heir)) ^ kept ^ made
    listed = heir.shop.req('/api/business-packages', headers=heir.shop.owner)['businesses']
    assert [one['version'] for one in listed] == ['1.0.0'], listed
    report = script(target, heir.shop.id, taken)
    assert report['differences'] == [] and report['takesBack'] == release, report
    assert report['units'] == {**dict.fromkeys(concerned, 'restored'), APP: 'restored' if way == 'back' else 'stays'}, report['units']
    order = heir.shop.place(waiting, f'waited-{heir.shop.id}')
    assert float(heir.shop.req(f'/api/merchant/orders/{order}', headers=heir.shop.owner)['price']['totalPrice']) == float(waiting[1]['price']['totalPrice'])
    rental_ends(target, heir)
    again = take(heir.shop, taken)
    assert again['id'] == f'{release}~2' and differs(after, rows(heir)) == made, differs(after, rows(heir)) ^ made
    assert pointer(take(heir.shop, release, 409, seen='0' * 64)) == f'/release/taken/{taken}'
    # An agent reads the same releases as the person in Studio, with the names of the people who made them.
    releases = heir.shop.req('/api/environments', headers=heir.shop.owner)['releases']
    assert mcp(target, heir.shop, 'merchant.release.list', {})['releases'] == releases and {one['id'] for one in releases} >= {release, taken, again['id']}
    passed(f'The release goes back and forth ({way}): every unit has the content from before, each record of value is untouched, the rental ends and the open cart is ordered')


def rental_ends(target, heir):
    """The tool comes back and its deposit is released."""
    shop, business = heir.shop, heir.business
    returned = shop.post('/rentals/transition', {'id': 'drill-1', 'action': 'return_clean', 'revision': business.rental()['revision']})
    shop.post('/rentals/transition', {'id': 'drill-1', 'action': 'close', 'revision': returned['rental']['revision']})
    accounts = {name: minor for name, minor in shop.balances(business.orders['rental']).items() if 'drill-1' in name}
    assert set(accounts.values()) == {0} and business.rental()['depositCapturedMinor'] == 0, (DEPOSIT, accounts)


def sells_another_version(target, heir, packages, named):
    """The shop sells a version of its own. The next one of the publisher is one choice of model, price rules and offer."""
    shop, third = heir.shop, packages['3.0.0']
    published_sale.publish(shop.call, shop.owner, MODEL, parts(shop, 'place', 'member'), '1.1.0')
    sell(shop, shop.owner, *(['1.1.0'] if named else []))
    assert heir.sold()['version'] == '1.1.0'
    before = rows(heir)
    sandbox = heir.environment('Third version')
    review = heir.look(third, sandbox)
    assert states(review)['waits'] == {SELLS} and list(open_places(review)) == [(SELLS, '')], open_places(review)
    [(own, new)] = open_places(review).values()
    assert (own['version'], new['version']) == ('1.1.0', '2.0.0') and review['asks'] == [], (own, new, review['asks'])
    keeps = heir.environment('The own version stays')
    done = heir.upgrade(third, keeps, decisions=choice(of={SELLS: {'': 'mine'}}))
    assert done['written'] == [], done
    done = heir.upgrade(third, sandbox, decisions=choice(of={SELLS: {'': 'ai'}}))
    assert set(done['written']) == {f'model:{MODEL}@2.0.0', f'offer:offer:{MODEL}@2.0.0', 'settings'}, done
    release = heir.release(sandbox)['id']
    assert heir.sold()['version'] == '2.0.0'
    order, cart = heir.buy('place', 'helmet'), heir.cart('place', 'helmet')
    review = look(shop, release)
    assert review['sells'] == [{'model': MODEL, 'from': '2.0.0', 'to': '1.1.0'}] and 'blocked' not in review, review
    taken = take(shop, release)['id']
    assert heir.sold()['version'] == '1.1.0' and differs(before, rows(heir)) == {f'model:{MODEL}@2.0.0', f'offer:offer:{MODEL}@2.0.0'} | (set() if named else {'settings'})
    refused = shop.place(cart, f'late-{shop.id}', 409)
    assert refused['errors'][0]['detail'] == GONE, refused
    agreed = shop.req(f'/api/merchant/orders/{order}/projection', headers=shop.owner)['agreement']['modelLockId']
    assert agreed == f'{MODEL}@2.0.0' and heir.buy('place', 'member'), agreed
    report = script(target, shop.id, taken)
    assert report['differences'] == [] and report['units'][f'offer:offer:{MODEL}@2.0.0'] == 'off', report
    passed(f'A version of its own against that of the publisher is one choice; after taking it back the shop sells its own again{"" if named else ", also when its settings name none"}')
    return taken


def is_refused(target, heir, packages, publisher):
    """What cannot follow the version of a shop is named in the review and changes no row."""
    second, sandbox = packages['2.0.0'], heir.environment('Not this one')
    head = files.value(packages['1.0.0'][files.HEAD])
    published = published_sale.publish(heir.shop.call, heir.at(sandbox), MODEL, parts(heir.shop, 'place'), '2.0.0')
    assert published['id'].endswith('@2.0.0')
    plainly = {name: text for name, text in second.items() if name != files.SIGNATURE}
    fresh = Heir(target, f'fresh-{MARK}', heir.shop.products)
    page = {'channel': 'default', 'slug': 'workshop-day', 'title': {'de-DE': 'Eigene Seite'}, 'kind': 'page', 'status': 'published', 'starts_at': None,
            'content': {'blocks': []}, 'theme': {}, 'seo': None, 'author': None, 'category': None}
    fresh.shop.req('/api/apps/site_builder/actions/save_page', {'id': 'own-page', 'revision': 0, 'fields': page}, fresh.at(fresh.sandbox))
    same = publisher.sign({**plainly, files.HEAD: files.file({**files.value(second[files.HEAD]), 'card': head['card'] | {'license': 'CC0-1.0'}})})
    for shop, place, sent, why, name in (
            (heir, sandbox, packages['1.0.0'], 'older', 'werkstatt/bench-day'), (heir, sandbox, same, 'version', 'werkstatt/bench-day'),
            (heir, heir.late, second, 'behind', 'werkstatt/bench-day'), (fresh, fresh.sandbox, packages['1.0.0'], 'slug', 'workshop-day')):
        review = shop.look(sent, place)
        assert (why, name) in {(one['reason'], one['name']) for one in review['against']}, (why, review['against'])
        before = at_rest(target)
        found = shop.take(sent, review, place, 409)
        assert reason(found) == why, found
        untouched(target, before, why)
    third, both = packages['3.0.0'], {'decisions': choice(of={SELLS: {'': 'ai'}})}
    review = heir.look(third, sandbox)
    [sells] = [unit for unit in review['units'] if unit['key'] == SELLS]
    assert (sells['state'], sells['reason']) == ('waits', 'sameNumber') and review['against'] == [], sells
    before = at_rest(target)
    assert reason(heir.upgrade(third, sandbox, 409, **both)) == 'sameNumber'
    untouched(target, before, 'two models of one version')
    assert heir.upgrade(third, sandbox, decisions=choice(of={SELLS: {'': 'mine'}}))['written'] == []
    passed('An earlier version, another one of the same number, a sandbox that knows less than the shop, an address in use and two models of one version are named, and nothing arrives')


def by_unit(target, packages, products, publisher):
    """A price waits although only the publisher changed it. What left the package or the shop stays as it is; a unit can be left out."""
    heir = Heir(target, f'single-{MARK}', products)
    first, sandbox = packages['1.0.0'], heir.sandbox
    heir.take(first, heir.review(first))
    place = f'product:{products[0]}'
    dearer = changed(first, place, lambda product: product.update(price_decimal=65), '1.1.0')
    dearer = changed(dearer, RULE, lambda rule: rule['name'].update({'de-DE': 'Großer Einkauf'}), '1.1.0')
    dearer = publisher.sign(without(dearer, PROMOTION, '1.1.0'))
    target.sql(f"DELETE FROM commerce_flows WHERE tenant='{sandbox}' AND id='tag_workshop'")
    review = heir.look(dearer, sandbox)
    found = states(review)
    assert (found['waits'], found['taken'], found['dropped'], found['gone']) == ({place}, {RULE}, {PROMOTION}, {TAGGING}), found
    assert set(open_places(review)) == {(place, '/price_decimal')} and not any(ask['kind'] == 'price' for ask in review['asks']), (open_places(review), review['asks'])
    # Somebody who may not read the price is told that it waits, and nobody decides without seeing it.
    blind = {'x-tenant': heir.shop.id, **heir.shop.key('environments.manage', 'environments.read', 'automation.read', 'settings.read')}
    hidden = next(unit for unit in heir.look(dearer, sandbox, headers=blind)['units'] if unit['key'] == place)
    assert hidden['hidden'] and hidden['state'] == 'waits' and not {'merge', 'before', 'after'} & set(hidden), hidden
    kept = heir.look(dearer, sandbox, keep=[place, RULE])
    assert states(kept)['kept'] == {place, RULE} and 'waits' not in states(kept), states(kept)
    assert heir.look(dearer, sandbox, 400, keep=['product:else'])['errors'][0]['detail'].startswith('product:else')
    target.sql(f"DELETE FROM business_origins WHERE tenant='{sandbox}'")
    alone = states(heir.look(dearer, sandbox))
    assert alone['waits'] == {place, RULE}, alone
    passed('A price waits also when only the publisher changed it; without the signed version from before every difference waits')
    heir = Heir(target, f'chosen-{MARK}', products)
    heir.take(first, heir.review(first))
    decisions, sandbox = choice(of={place: {'/price_decimal': 'ai'}}), heir.sandbox
    here = f'/api/merchant/products/{products[0]}'
    product = heir.shop.req(here, headers=heir.at(sandbox))
    product['commerce'].pop('stock')
    product['translations']['en']['description'] = 'A place of our own'
    heir.shop.req(here, product, heir.at(sandbox), method='PUT')
    assert states(heir.look(dearer, sandbox, decisions=decisions))['merged'] == {place}
    agent = {'id': sandbox, 'files': dearer}
    assert mcp(target, heir.shop, 'merchant.package.review', {**agent, 'decisions': decisions}) == heir.look(dearer, sandbox, decisions=decisions)
    before = at_rest(target)
    with tempfile.TemporaryDirectory() as folder:
        for name, text in dearer.items():
            (Path(folder) / name).parent.mkdir(exist_ok=True)
            (Path(folder) / name).write_text(text)
        there = (folder, '--sandbox', sandbox)
        shown = cli(target, heir.shop, 'package', 'check', *there, code=7)
        assert {one['key'] for one in shown['units'] if one['state'] == 'waits'} == {place}, shown['units']
        told = cli(target, heir.shop, 'package', 'import', *there, '--yes', code=7)
        assert f'{place}#/price_decimal' in told and '--other  werkstatt: 65' in told, told
        untouched(target, before, 'a place the client was not told about')
        done = cli(target, heir.shop, 'package', 'import', *there, '--other', f'{place}#/price_decimal', '--yes')
    assert set(done['written']) == {place, RULE} and target.sql(f"SELECT price_decimal FROM products WHERE tenant='{sandbox}' AND id='{products[0]}'") == '65', done
    assert heir.shop.req(here, headers=heir.at(sandbox))['translations']['en']['description'] == 'A place of our own'
    passed('With the choice for the new price the version arrives through the command-line client beside the own text of the same product; what left the package stays')


def moves_on(target, third, heir, taken, folder):
    """The shop moves to a third installation, and the release that was taken back returns there."""
    shop, email = heir.shop, f'{heir.shop.id}-there@example.test'
    before = rows(heir)
    password = 'Synthetic-target-password-2026!'
    third.call('/api/auth/register', {'workspaceId': f'person-{MARK}', 'workspaceName': 'Own', 'name': 'Owner', 'email': email, 'password': password})
    shop.owner, codes = second_factor(target, shop.owner)
    key = told(third, third.operator, 'key')['targetKey']
    told(target, shop.owner, 'start', '--to', key, '--keep-days', 14, '--code', codes.pop(), shop=shop.id)
    path = Path(folder) / 'shop.veyndo-move'
    told(target, shop.owner, 'download', path, shop=shop.id)
    arrived = told(third, third.operator, 'receive', path, '--digest', digest_of(path.read_bytes()), '--owner', email)
    code = told(target, shop.owner, 'confirm', arrived['arrivalCode'], shop=shop.id)['openingCode']
    told(third, third.operator, 'open', shop.id, code)
    session = third.call('/api/auth/login', {'email': email, 'password': password})
    heir.host, shop.req, shop.owner = third, third.call, {'x-tenant': shop.id, 'Authorization': 'Bearer ' + session['token']}
    assert differs(before, rows(heir)) == set() and heir.sold()['version'] == '1.1.0', differs(before, rows(heir))
    again = take(shop, taken)
    assert heir.sold()['version'] == '2.0.0' and again['takesBack'] == taken, again
    assert script(third, shop.id, again['id'])['differences'] == []
    passed('After the shop moved to a third installation a release still goes back there')


def main():
    offline.enter()
    gateways, provider, publisher = [Gateway(), Gateway()], Provider(), files.Publisher('werkstatt', '2026')
    settings = provider.settings('target')
    services = json.dumps({**json.loads(gateways[1].services()), DESK['id']: json.loads(settings['APP_SERVICES'])[DESK['id']]})
    settings = {**settings, 'APP_SERVICES': services, 'APP_PUBLISHERS': json.dumps({publisher.name: {publisher.key_id: publisher.public}})}
    source = Installation('publishing', '55' * 32, APP_SERVICES=gateways[0].services())
    target, third = Installation('upgrading', '66' * 32, **settings), Installation('following', '77' * 32, **settings)
    apart(source, target, third)
    try:
        with ThreadPoolExecutor(max_workers=3) as pool, tempfile.TemporaryDirectory() as folder:
            list(pool.map(Installation.install, (source, target, third)))
            origin = Origin(source.call, f'origin-{MARK}')
            packages = {'1.0.0': origin.pack(publisher, '1.0.0')}
            origin.improve()
            packages['2.0.0'] = origin.pack(publisher, '2.0.0')
            origin.reshape()
            packages['3.0.0'] = origin.pack(publisher, '3.0.0')
            assert OFFER in {unit['key'] for unit in files.value(packages['1.0.0'][files.HEAD])['units']}
            source.stop()
            by_unit(target, packages, origin.products, publisher)
            taken = {}
            for way, named in (('back', False), ('stay', True)):
                heir = takes_over(target, provider, way, packages, origin.products)
                takes_back(target, heir, way, *upgrades(target, heir, packages))
                if named:
                    is_refused(target, heir, packages, publisher)
                taken[way] = sells_another_version(target, heir, packages, named)
            moves_on(target, third, heir, taken['stay'], folder)
    finally:
        for host in (source, target, third):
            host.remove()
        for gateway in gateways:
            gateway.close()
        provider.close()
    print('PASS business upgrade')


if __name__ == '__main__':
    main()
