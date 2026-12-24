"""A business its publisher improves twice, and the shop that took it over, changed it and sells it.

`Origin` packs the three versions in its own shop, as a merchant does. `Heir` is the shop at the other installation. Synthetic data only.
"""
import copy
import json
import time
import uuid

import business_package
from business_package import CARD, PACKAGES, Receiver

from . import business_files as files
from . import published_sale
from .app_approval import consent
from .business_records import COMMERCE
from .packaged_business import MODEL, PAGE, ROOM, Workshop, noted, notes, words

NAME = 'bench-day'
APP, PROMOTION, TAGGING, RULE = 'app:workshop_notes', 'promotion:first_day', 'flow:tag_workshop', 'rule:big_order'
POOL, SELLS = f'pool:{ROOM}', f'sells:{MODEL}'
FIELDS = ('channel', 'slug', 'title', 'kind', 'status', 'starts_at', 'content', 'theme', 'seo', 'author', 'category')
HELMET = words('Several sizes, washed after each day', 'Mehrere Größen, nach jedem Tag gewaschen', 'Varias tallas, lavado cada día', 'Plusieurs tailles, lavé chaque jour')


def newer_notes():
    """The app with one more field."""
    old = notes()
    fields = [*old['entities'][0]['fields'], {'name': 'place', 'kind': 'string', 'required': False}]
    return {**old, 'version': '1.1.0', 'entities': [{**old['entities'][0], 'fields': fields}]}


def configuration(shop, kind, name, auth):
    """A rule, a flow or a promotion as the editor of a shop reads it."""
    return next(one for one in shop.req('/api/automation', headers=auth)[kind] if one['id'] == name)


def rewrite(shop, kind, name, edit, auth):
    stored = configuration(shop, kind, name, auth)
    data = copy.deepcopy(stored['data'] if 'data' in stored else {part: stored[part] for part in ('name', 'condition', 'active')})
    edit(data)
    shop.req(f'/api/automation/{kind}/{name}', {'revision': stored['revision'], 'data': data}, auth, method='PUT')


def parts(shop, *wanted):
    """The composition of the day from the products of the shop: a place, a helmet and a membership."""
    place, helmet, member = shop.products
    known = {'place': published_sale.part(published_sale.SLOT, place, ROOM), 'helmet': published_sale.part(published_sale.GOODS, helmet),
             'member': published_sale.part('membership-access', member)}
    return [known[name] for name in wanted]


def sell(shop, auth, *versions):
    """The versions of the day the settings of the shop name; without one the shop sells its highest."""
    settings = shop.req(COMMERCE, headers=auth)
    settings['data']['activeBusinessModels'] = [{'id': MODEL, 'version': version} for version in versions]
    shop.req(COMMERCE, settings, auth, method='PUT')


class Origin(Workshop):
    """The shop whose business others take over."""

    def pack(self, publisher, version):
        """The signed files of the business as it is now."""
        business = {'publisher': publisher.name, 'name': NAME, 'version': version, 'card': CARD, 'together': ['terms', 'freeText']}
        preview = self.req(f'{PACKAGES}/preview', business, self.owner)
        assert preview['open'] == 0, preview
        packed = self.req(f'{PACKAGES}/export', {'business': business, 'digest': preview['digest'], 'approve': True}, self.owner)
        return publisher.sign(packed['files'])

    def improve(self):
        """Five changes: a text, a tag, a capacity, an app and the amount of a promotion."""
        helmet = self.req(f'/api/merchant/products/{self.products[1]}', headers=self.owner)
        for locale, text in HELMET.items():
            helmet['translations'][locale.split('-')[0]]['description'] = text
        helmet['commerce'].pop('stock')
        self.req(f'/api/merchant/products/{self.products[1]}', helmet, self.owner, method='PUT')
        rewrite(self, 'flows', 'tag_workshop', lambda flow: flow['pipeline']['nodes'][0]['config'].update(tags=['workshop', 'bench']), self.owner)
        self.post('/capacity/pools', {'resourceKey': ROOM, 'totalCapacity': 6, 'unit': 'place'})
        self.req('/api/apps', consent({'manifest': newer_notes(), 'contract': noted(newer_notes())}), self.owner)
        rewrite(self, 'promotions', 'first_day', lambda promotion: promotion.update(amount=6), self.owner)

    def reshape(self):
        """The day without the membership, under the next version of its model."""
        published_sale.publish(self.call, self.owner, MODEL, parts(self, 'place', 'helmet'), '2.0.0')
        sell(self, self.owner, '2.0.0')


class Heir(Receiver):
    """A shop that takes the business over, changes it and goes on selling it."""

    def __init__(self, host, name, products, languages=None, main='de-DE'):
        super().__init__(host, name, main, languages)
        self.shop.products, self.day = products, int(time.time()) // 86400 * 86400 + 30 * 86400

    def at(self, sandbox):
        return {**self.shop.owner, 'x-tenant': sandbox}

    def look(self, package, sandbox, expected=200, headers=None, **asked):
        return self.host.call(f'/api/environments/{sandbox}/package/review', {'files': package, **asked}, headers or self.shop.owner, expected)

    def upgrade(self, package, sandbox, expected=200, **asked):
        """Imports as the review after the same choices shows it."""
        return self.take(package, self.look(package, sandbox, **asked), sandbox, expected, **{'inputs': {}, **asked})

    def adopt(self, package, text, amount):
        """Sells the first version, and says and gives something else than its publisher."""
        self.take(package, self.review(package))
        self.release(self.sandbox)
        self.switch_on()
        self.write_page(text, self.at(self.sandbox))
        rewrite(self.shop, 'promotions', 'first_day', lambda promotion: promotion.update(amount=amount), self.at(self.sandbox))
        self.release(self.sandbox)
        self.stock()

    def switch_on(self):
        for name in ('ring_bell', 'tag_workshop'):
            rewrite(self.shop, 'flows', name, lambda flow: flow.update(active=True), self.shop.owner)

    def page(self, auth):
        rows = self.shop.req('/api/apps/site_builder/entities/pages', headers=auth)['elements']
        return next(row for row in rows if row['id'] == 'workshop-day')

    def write_page(self, text, auth):
        page = self.page(auth)
        page['content']['blocks'][0]['text'].update(text)
        self.shop.req('/api/apps/site_builder/actions/save_page', {
            'id': 'workshop-day', 'revision': page['revision'], 'fields': {name: page.get(name) for name in FIELDS}}, auth)

    def note(self, name, **fields):
        path = '/api/apps/workshop_notes/entities/notes'
        self.shop.req(path, {'id': name, 'revision': 0, 'fields': {'title': name, 'done': False, **fields}}, self.shop.owner)

    def stock(self, amount=50):
        for product in self.shop.products:
            path = f'/v1/merchant/products/{product}/stock'
            held = self.shop.req(path, headers=self.shop.owner)
            self.shop.req(path, {'stock': amount}, {**self.shop.owner, 'If-Match': f'"{held["revision"]}"'}, method='PUT')

    def sold(self):
        """What the storefront sells as the day: its version and the plan a cart is made of."""
        return next(model for model in self.shop.req('/store-api/commerce/models', headers=self.shop.public)['models'] if model['id'] == MODEL)

    def cart(self, *wanted):
        """A guest with the day in the cart; `wanted` are the parts of the version that is sold."""
        model, self.day = self.sold(), self.day + 86400
        number = self.host.sql(f"SELECT max(offer_version) FROM kernel_offers WHERE tenant='{self.shop.id}' AND id='offer:{MODEL}@{model['version']}'")
        sold = {'id': f"offer:{MODEL}@{model['version']}", 'modelId': MODEL, 'offerPlan': model['offerPlan'], 'parts': parts(self.shop, *wanted)}
        window = (self.day + 9 * 3600, self.day + 17 * 3600)
        return self.shop.fill(lambda buyer: published_sale.cart_lines(self.shop.call, buyer, self.shop.id, sold, window, int(number)))

    def buy(self, *wanted):
        return self.shop.place(self.cart(*wanted), uuid.uuid4().hex)

    def saves(self):
        """What the code of the promotion takes off a big order."""
        buyer, cart = self.shop.fill([{'referencedId': self.shop.products[1], 'quantity': 4}])
        return float(self.shop.req('/store-api/checkout/coupons', {'revision': cart['revision'], 'codes': ['FIRSTDAY']}, buyer, method='PUT')['discountTotal'])


def changed(package, unit, edit, version, **head):
    """The files of another version with one unit edited, not yet signed."""
    return files.changed(package, unit, edit, **{'version': version, **head})


def without(package, unit, version):
    """The files of another version that has one unit less, not yet signed."""
    head = files.value(package[files.HEAD])
    [left] = [one for one in head['units'] if one['key'] == unit]
    head['units'].remove(left)
    kept = {name: text for name, text in package.items() if name not in (files.SIGNATURE, left['file'])}
    return {**kept, files.HEAD: files.file({**head, 'version': version})}


__all__ = ['APP', 'PAGE', 'POOL', 'PROMOTION', 'RULE', 'SELLS', 'TAGGING', 'Heir', 'Origin', 'changed', 'without']
