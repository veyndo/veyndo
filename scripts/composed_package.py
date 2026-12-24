#!/usr/bin/env python3
"""A business whose parts have relations leaves one installation as signed files and is sold at another one, for the same prices and with the same duties.

The hire of `composed_business.py` with all eight relations, and one whose price two partners share, are packed at an installation that is then switched off.
No file names a partner of the publisher, and none holds a digest that would tell one to whoever tries names. The other installation, with keys and a database
of its own, sees how many shares there are, for what and how large, and names a partner of its own for each before anything arrives. Synthetic data only.
"""
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor

import agreed_terms as base
from agreed_terms import check, request
from business_package import apart, at_rest, reason, untouched
from composed_business import MODEL, Live, business, same, signed_in, story
from composed_relations import PARTNER, SHARED, bill, left, order_of, pool, proven, reference, slot
from testing import business_files as files
from testing import offline
from testing.installation import Installation
from testing.published_sale import ACCESS, COMMERCE, LOAN, SERVICE, part, publish

PACKAGES, NAME = '/api/business-packages', 'machine-hire'
CARD = {'title': {'en-GB': 'The hire of a machine', 'de-DE': 'Die Miete einer Maschine'}, 'license': 'CC-BY-4.0'}
# Two partners of the publisher, who do different things for one price, and those of the shop that takes it over.
CREW, CARRIER = 'crew-of-the-publisher', 'carrier-of-the-publisher'
SHARES = [{'partyId': CREW, 'role': 'service', 'shareBps': 1000}, {'partyId': CARRIER, 'role': 'transport', 'shareBps': 500}]
PRESS, NOWHERE, HALL = 'press-hire', 'press-hall', 'my-hall'
OWN = {(MODEL, 'service'): 'my-workshop', (PRESS, 'service'): 'my-crew', (PRESS, 'transport'): 'my-carrier'}


class Host:
    """An installation the helpers of the relations speak to; a restart leaves it nothing but its database."""

    def __init__(self, installation):
        self.installation = installation
        base.BASE, os.environ['TEST_DATABASE'] = installation.base, installation.database

    def restart(self):
        self.installation.stop()
        self.installation.start()


def built(shop):
    """What the publisher sells: the hire with every relation, and a press with a share for two partners in a hall nobody set up as a pool."""
    hire = reference(shop, MODEL, relations=SHARED, own=business(shop, 'day'))
    parts = [part(LOAN, shop.product(150.0, 'Press'), NOWHERE), part(ACCESS, shop.product(10.0, 'Press manual')), part(SERVICE, shop.product(40.0, 'Press service'))]
    press = publish(request, shop.auth, PRESS, parts, relations=[bill(LOAN, ACCESS, SHARES), bill(LOAN, SERVICE)])
    settings = request('/api/merchant/commerce', headers=shop.auth)
    settings['data']['activeBusinessModels'] = [{'id': model, 'version': '1.0.0'} for model in (MODEL, PRESS)]
    request('/api/merchant/commerce', settings, shop.auth, method='PUT')
    return hire, press


FIRST = {'version': '1.0.0', 'card': CARD, 'together': ['terms', 'freeText']}


def packed(shop, publisher, **stated):
    """The signed files once nothing waits for a decision of the owner."""
    asked = {'publisher': publisher.name, 'name': NAME, **stated}
    preview = request(f'{PACKAGES}/preview', asked, shop.auth)
    waiting = [(unit['key'], one['pointer'], one['reason']) for unit in preview['units'] for one in unit['findings'] if 'choice' not in one]
    assert waiting == [], waiting
    answer = request(f'{PACKAGES}/export', {'business': asked, 'digest': preview['digest'], 'approve': True}, shop.auth)
    return preview, answer['files'] if answer['signed'] else publisher.sign(answer['files'])


def told_apart(package, sold):
    """No file says who the publisher pays, and no digest in it is one that was made over such a name."""
    for name, text in package.items():
        for word in (PARTNER, CREW, CARRIER, *(one['digest'] for one in sold)):
            assert word not in text and word not in name, (name, word)
    stated = [one for key in (f'model:{MODEL}@1.0.0', f'model:{PRESS}@1.0.0') for one in files.unit(package, key)['definitions'] if one['id'] in (MODEL, PRESS)]
    kinds = {relation['kind'] for one in stated for relation in one['values']['relations']}
    assert len(kinds) == 8, kinds
    check('The business leaves with all eight relations; no file names a partner of the publisher or holds a digest made over one')


class Taker:
    """The shop at the other installation."""

    def __init__(self, label):
        self.shop = base.Shop(label)
        self.sandbox = request('/api/environments', {'name': 'Machine hire'}, self.shop.auth)['id']

    def review(self, package, expected=200, **stated):
        return request(f'/api/environments/{self.sandbox}/package/review', {'files': package, **stated}, self.shop.auth, expected)

    def take(self, package, review, inputs, expected=200):
        body = {'files': package, 'digest': review['digest'], 'upgrade': review['upgrade']['digest'], 'approve': True,
                'approved': [ask['id'] for ask in review['asks']], 'inputs': inputs}
        return request(f'/api/environments/{self.sandbox}/package', body, self.shop.auth, expected)

    def release(self):
        path = f'/api/environments/{self.sandbox}'
        changes = request(f'{path}/diff', headers=self.shop.auth)['changes']
        chosen = [{'key': one['key'], 'digest': one['digest']} for one in changes]
        return request(f'{path}/release', {'approve': True, 'selections': chosen}, self.shop.auth)


def answers(review):
    """What this shop states: a partner of its own for each share, and a pool for the one the publisher had none for."""
    named = {share['input']: OWN[(share['model'].split('@')[0], share['role'])] for share in review['shares']}
    return {**named, **{one['name']: HALL for one in review['inputs'] if one['kind'] == 'resource'}}


def partners_are_named(target, taker, package):
    """The review says how many shares there are, for what and how large, proposes nobody, and nothing arrives before each has a partner."""
    review = taker.review(package)
    told = sorted((share['model'].split('@')[0], share['role'], share['shareBps']) for share in review['shares'])
    assert told == [(MODEL, 'service', 1500), (PRESS, 'service', 1000), (PRESS, 'transport', 500)], review['shares']
    partners = {one['name']: one for one in review['inputs'] if one['kind'] == 'partner'}
    assert len(partners) == 3 and set(partners) == {share['input'] for share in review['shares']}, (review['inputs'], review['shares'])
    assert all(one['suggested'] is None and not one['settled'] for one in partners.values()), partners
    pools = [one for one in review['inputs'] if one['kind'] == 'resource']
    assert len(pools) == 1 and all(place['unit'] == f'model:{PRESS}@1.0.0' or place['unit'].startswith('offer:') for place in pools[0]['used']), pools
    assert 'pool:excavator' in {one['key'] for one in review['units']}, review['units']
    said = json.dumps(review)
    assert not any(word in said for word in (PARTNER, CREW, CARRIER)), 'The review names a partner of the publisher'
    good = answers(review)
    before = at_rest(target)
    service = next(share['input'] for share in review['shares'] if share['model'].startswith(PRESS) and share['role'] == 'service')
    for case, wrong in (('nobody', None), ('the shop itself', 'merchant'), ('an input', f'input:partner:{service}'), ('somebody with a space', 'two words'),
                        ('a mail address', 'crew@example.test'), ('the other partner of the same bill', OWN[(PRESS, 'transport')])):
        stated = {name: value for name, value in {**good, service: wrong}.items() if value is not None}
        [refused] = taker.take(package, review, stated, 409)['errors']
        # Of two shares with one partner either may be named.
        said = {share['input'] for share in review['shares'] if share['model'].startswith(PRESS)} if case.startswith('the other partner') else {service}
        assert refused['pointer'] in {f'/package/{"partner" if wrong else "input"}/{name}' for name in said} and str(wrong) not in refused['detail'], (case, refused)
        untouched(target, before, case)
    hall = pools[0]['name']
    assert reason(taker.take(package, review, {name: value for name, value in good.items() if name != hall}, 409)) == 'input'
    untouched(target, before, 'no pool')
    check('The shop sees three shares with role and size and no name; without a partner of its own for each, and a pool for the one the publisher had none for, nothing arrives')
    return review, good


def nobody_is_signed(target, taker, package, publisher):
    """A publisher who signs a partner of their own into the files, or another digest of a model, gets nothing in."""
    model = f'model:{PRESS}@1.0.0'

    def share(document):
        root = next(one for one in document['definitions'] if one['id'] == PRESS)
        return next(relation['shares'] for relation in root['values']['relations'] if relation.get('shares'))[0]

    before = at_rest(target)
    for case, why, edit in (('a partner in the files', 'shopValue', lambda document: share(document).update(partyId=CREW)),
                            ('a larger share under the old digest', 'model', lambda document: share(document).update(shareBps=9000))):
        wrong = publisher.sign(files.changed(package, model, edit))
        refused = taker.review(wrong, 400 if why == 'shopValue' else 409)
        assert reason(refused) == why and CREW not in json.dumps(refused), (case, refused)
        untouched(target, before, case)
    check('Files that name a partner of the publisher, or state another share than their digest, are refused even with a valid signature')


def goes_on(target, taker, package, publisher):
    """The business leaves this shop as it came, and a later version keeps the partners this shop named."""
    _, again = packed(taker.shop, publisher)
    assert again == package, {name for name in {*again, *package} if again.get(name) != package.get(name)}
    product = next(one['key'] for one in files.value(package[files.HEAD])['units'] if one['key'].startswith('product:'))
    plain = files.changed(package, product, lambda unit: unit.update(description='Checked before every hire'), version='1.1.0')
    later = Taker.__new__(Taker)
    later.shop, later.sandbox = taker.shop, request('/api/environments', {'name': 'The next version'}, taker.shop.auth)['id']
    review = later.review(publisher.sign(plain))
    settled = {one['name']: one['suggested'] for one in review['inputs'] if one['settled']}
    assert set(OWN.values()) <= set(settled.values()) and len(settled) == len(review['inputs']), review['inputs']
    assert review['against'] == [] and review['upgrade']['counts'].get('new', 0) == 0, review['upgrade']
    later.take(publisher.sign(plain), review, {})
    check('An unchanged business leaves this shop in exactly the files that came, and the next version keeps the partners the shop named')


def sold_again(shop, sold, stock=50):
    """Stock never travels, so the shop counts its own before it sells."""
    for one in sold['parts']:
        for product in one.get('products', {}).values():
            now = request(f'/v1/merchant/products/{product}/stock', headers=shop.auth)
            request(f'/v1/merchant/products/{product}/stock', {'stock': stock}, {**shop.auth, 'If-Match': f'"{now["revision"]}"'}, method='PUT')


def pressed(shop, sold, window, partners):
    """What each party has of the price of the press, 200.00."""
    pool(shop, HALL, 1)
    for one in sold['offerPlan']['lines']:
        one.update({'resourceKey': HALL} if one.get('resourceKey') == NOWHERE else {})
    order = order_of(shop, sold, f'press-{shop.tenant}', window)
    shares = left(shop, order)
    assert shares == {**dict(zip(partners, (2000, 1000), strict=True)), 'merchant': 17000}, shares


def main():
    offline.enter()
    publisher = files.Publisher('werkstatt', '2026')
    known = json.dumps({publisher.name: {publisher.key_id: publisher.public}})
    source, target = Installation('lending', 'a5' * 32), Installation('hiring', 'b6' * 32, APP_PUBLISHERS=known)
    apart(source, target)
    try:
        with ThreadPoolExecutor(max_workers=2) as pair:
            list(pair.map(Installation.install, (source, target)))
        here = Host(source)
        shop = signed_in(base.Shop('composed'))
        hire, press = built(shop)
        lived = story(shop, hire, Live(shop, here))
        _, package = packed(shop, publisher, **FIRST)
        told_apart(package, (hire, press))
        source.stop()

        there = Host(target)
        taker = Taker('taker')
        nobody_is_signed(target, taker, package, publisher)
        review, inputs = partners_are_named(target, taker, package)
        taker.take(package, review, inputs)
        taker.release()
        goes_on(target, taker, package, publisher)
        shop = signed_in(taker.shop)
        for sold in (hire, press):
            sold_again(shop, sold)
        money, bills, duties, facts = story(shop, hire, Live(shop, there), OWN[(MODEL, 'service')])
        same((({PARTNER: money.pop(OWN[(MODEL, 'service')]), **money}), bills, duties, facts), lived)
        pressed(shop, press, slot(12), (OWN[(PRESS, 'service')], OWN[(PRESS, 'transport')]))
        proven(shop)
        check('The other installation sells the hire at the prices of the files, and the story of the publisher ends there with the same bills, duties and amounts, for a partner of its own')
    finally:
        for host in (source, target):
            host.remove()
    print('PASS composed package')


if __name__ == '__main__':
    sys.exit(main())
