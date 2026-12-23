"""A shop that has a unit of every kind a release publishes, and a sandbox that changes each of them and adds more.

`built` prepares the live shop, `edit` its sandbox. Content that has an interface is written through it; for the rest the row of the sandbox
is changed, because only the way to the live shop and back is of interest here. Synthetic data only.
"""
import json
import struct
import urllib.request
import uuid
import zlib

from release_manifest import default_workflow

from .business_records import COMMERCE, Shop
from .packaged_business import ROOM, TENTH, Workshop, flow, step, words
from .runtime import ROOT

def png(shade):
    """A picture of twelve points that a decoder accepts."""
    chunk = lambda kind, data: struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data) & 0xffffffff)
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', 4, 3, 8, 6, 0, 0, 0))
            + chunk(b'IDAT', zlib.compress((b'\0' + bytes((shade, 100, 200, 255)) * 4) * 3)) + chunk(b'IEND', b''))


def upload(base, path, headers, content, name, mime, **fields):
    boundary = uuid.uuid4().hex
    body = b''.join(f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode() for key, value in fields.items())
    body += (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\n').encode() + content + f'\r\n--{boundary}--\r\n'.encode()
    request = urllib.request.Request(base + path, data=body, headers={**headers, 'Content-Type': 'multipart/form-data; boundary=' + boundary})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)


class Everything(Workshop):
    """`base` is the address of the server and `sql` runs as the administrator of its database."""

    def __init__(self, req, base, sql, name):
        self.base, self.sql = base, sql
        super().__init__(req, name)
        self.item = self.product('Lamp')
        self.built(self.owner)

    def row(self, shop, table, change, where='true'):
        """Changes rows of one shop and makes sure that there were some."""
        changed = self.sql(f"WITH changed AS (UPDATE {table} SET {change} WHERE tenant='{shop}' AND {where} RETURNING 1) SELECT count(*) FROM changed")
        assert changed != '0', (table, where)

    def settings(self, headers, change, channel=None):
        path = COMMERCE + (f'/channels/{channel}' if channel else '')
        known = self.req(path, headers=headers)
        change(known['data'])
        self.req(path, known, headers, method='PUT')

    def master(self, headers, data, channel=None, logo=None):
        path = '/api/settings/master-data' + (f'/channels/{channel}' if channel else '')
        known = self.req(path, headers=headers)
        if logo:
            data = {**data, 'logoId': upload(self.base, '/api/settings/company-logo', headers, png(logo), 'logo.png', 'image/png')['id']}
        self.req(path, {**{key: known[key] for key in ('revision', 'baseRevision') if key in known}, 'data': {**known['data'], **data}}, headers, method='PUT')

    def category(self, headers, name, known=None):
        data = {'active': True, 'visible': True, 'type': 'page', 'translations': {
            language: {'name': f'{name} {language}', 'description': name, 'slug': f'{name.lower()}-{language}'} for language in ('en', 'de', 'fr', 'es')}}
        if known:
            [row] = [row for row in self.req('/api/merchant/categories', headers=headers)['elements'] if row['id'] == known]
            return self.req(f'/api/merchant/categories/{known}', {'revision': row['revision'], 'parentId': row['parentId'], 'position': 3, 'data': data}, headers, method='PUT')
        return self.req('/api/merchant/categories', {'revision': None, 'parentId': 'catalog-root', 'position': 0, 'data': data}, headers)

    def asset(self, headers, text):
        made = upload(self.base, f'/api/merchant/products/{self.item}/assets', headers, text.encode(), 'manual.txt', 'text/plain',
                      title=json.dumps(dict.fromkeys(('en', 'de', 'fr', 'es'), text)), kind='attachment')
        self.req(f"/api/merchant/assets/{made['id']}", {'public': True, 'digest': made['digest']}, headers, method='PUT')
        return made['id']

    def picture(self, headers, name):
        content = (ROOT / f'frontend/public/media/demo/fashion/{name}.webp').read_bytes()
        return upload(self.base, '/api/merchant/site/media', headers, content, f'{name}.webp', 'image/webp')['id']

    def edited(self, headers, sku, change):
        product = self.req(f'/api/merchant/products/{sku}', headers=headers)
        product['commerce'].pop('stock')
        change(product)
        self.req(f'/api/merchant/products/{sku}', product, headers, method='PUT')

    def set(self, headers, kind, name, change):
        """Changes a rule, promotion, flow, input or channel as the shop has it; one that is new starts empty."""
        rows = self.req('/api/automation', headers=headers)[kind]
        known = next((row for row in rows if row['id'] == name), {'revision': 0, 'data': {}})
        data = {key: value for key, value in known['data'].items() if key != 'actor'}
        data = change if known['revision'] == 0 else {**data, **change}
        self.req(f'/api/automation/{kind}/{name}', {'revision': known['revision'], 'data': data}, headers, method='PUT')

    def record(self, headers, name, **fields):
        known = next((row for row in self.req('/api/apps/workshop_notes/entities/notes', headers=headers)['elements'] if row['id'] == name), {'revision': 0})
        self.req('/api/apps/workshop_notes/entities/notes', {'id': name, 'revision': known['revision'], 'fields': {'title': name, 'done': False, **fields}}, headers)

    def built(self, owner):
        req = self.req
        self.group = self.category(owner, 'Tools')['id']
        self.edited(owner, self.item, lambda product: product['catalog'].update(categoryIds=[self.group]))
        self.manual = self.asset(owner, 'Care manual')
        self.picture(owner, 'bag')
        self.set(owner, 'channels', 'north', {'name': {'en-GB': 'North'}, 'kind': 'storefront', 'active': True, 'locales': ['en-GB', 'de-DE', 'es-ES', 'fr-FR'], 'productIds': [self.item]})
        self.master(owner, {'name': 'Bench GmbH', 'street': 'Example Road', 'houseNumber': '1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}, logo=10)
        self.master(owner, {'name': 'Bench North GmbH'}, 'north')
        self.settings(owner, lambda data: data['shipping'][0].update(price=4), 'north')
        self.source = req('/api/knowledge/documents', {'title': 'House rules', 'content': 'Sweep the floor.'}, owner)['id']
        self.set(owner, 'inputs', 'mail_boss', {'kind': 'mail', 'value': 'boss@bench.example.test'})
        self.set(owner, 'inputs', 'group_vip', {'kind': 'customerGroup', 'value': 'retail'})
        req('/api/b2b/company.save', {'id': 'acme', 'revision': 0, 'data': {'name': words(*['Acme'] * 4), 'active': True, 'vatId': 'SYNTHETIC'}}, owner)
        self.unit(owner, 'it', 0, 100000)
        self.record(owner, 'rules')

    def unit(self, headers, name, revision, budget):
        data = {'name': words(*[name.upper()] * 4), 'active': True, 'currency': 'EUR', 'approvalAboveMinor': 0, 'budgetMinor': budget, 'budgetPeriod': 'month',
                'restrictedCatalog': False, 'requirePurchaseOrder': False, 'costCenter': name}
        self.req('/api/b2b/unit.save', {'id': name, 'companyId': 'acme', 'revision': revision, 'data': data}, headers)

    def experiment(self, shop, name):
        """The draft of a page experiment as its row; its two pages are the page of the workshop and its new version."""
        design = {'title': name, 'locale': 'en-GB', 'channel': 'default', 'control': 'page:workshop-day', 'treatment': 'page:workshop-night', 'currency': 'EUR',
                  'durationHours': 24, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 100000, 'cupedTheta': 0.0}
        self.sql(f"INSERT INTO intelligence_experiments(tenant,id,channel,data,state,actor) VALUES('{shop}','{name}','default','{json.dumps(design)}','draft','suite')")

    def night(self, headers):
        """A second page, so that the experiment compares two."""
        self.req('/api/apps/site_builder/actions/save_page', {'id': 'workshop-night', 'revision': 0, 'fields': {
            'channel': 'default', 'slug': 'workshop-night', 'title': words(*['Night'] * 4), 'kind': 'page', 'status': 'published', 'starts_at': None,
            'content': {'blocks': [{'id': 'intro', 'kind': 'text', 'text': words(*['Open at night'] * 4)}]}, 'theme': {}, 'seo': None, 'author': None, 'category': None}}, headers)

    def edit(self, stage):
        """Changes one unit of every kind in the sandbox `stage`; returns their keys."""
        there, req = {**self.owner, 'x-tenant': stage}, self.req
        self.edited(there, self.item, lambda product: (product['commerce'].update(price=31.0), product['catalog'].update(categoryIds=[]), product['translations'].update(
            de={'name': 'Lampe', 'description': 'Hell'})))
        self.category(there, 'Instruments', self.group)
        self.row(stage, 'product_assets', "title=title||'{\"en\":\"Manual\"}',public=false", f"id='{self.manual}'")
        self.master(there, {'name': 'Bench and Sons GmbH'}, logo=200)
        self.master(there, {'name': 'Bench North and Sons GmbH'}, 'north')
        self.settings(there, lambda data: data['shipping'][0].update(price=9))
        self.settings(there, lambda data: data['shipping'][0].update(price=6), 'north')
        self.row(stage, 'experiences', "data=data||'{\"headline\":{\"en-GB\":\"New\"}}'")
        self.sql(f"DELETE FROM order_state_machines WHERE tenant='{stage}'")
        machine = default_workflow()
        machine['states'][0]['label']['en'] = 'Arrived'
        self.sql(f"INSERT INTO order_state_machines(tenant,data) VALUES('{stage}',$j${json.dumps(machine)}$j$)")
        known = req(f'/api/knowledge/documents/{self.source}', headers=there)
        known = known.get('document', known)
        req(f'/api/knowledge/documents/{self.source}', {**{key: known.get(key) for key in ('revision', 'title', 'kind', 'locale')}, 'content': 'Sweep the floor and close the windows. ' * 80}, there, method='PATCH')
        self.set(there, 'inputs', 'mail_boss', {'kind': 'mail', 'value': 'new-boss@bench.example.test'})
        self.set(there, 'inputs', 'group_vip', {'kind': 'customerGroup', 'value': 'business'})
        self.row(stage, 'b2b_companies', "data=data||'{\"vatId\":\"SYNTHETIC-2\"}'")
        self.unit(there, 'it', 1, 200000)
        self.record(there, 'rules', done=True)
        self.set(there, 'channels', 'north', {'name': {'en-GB': 'Far north'}})
        self.set(there, 'rules', 'big_order', {'condition': {'type': 'shopwareCondition', 'name': 'cartCartAmount', 'config': {'operator': '>', 'amount': 120}}})
        self.set(there, 'promotions', 'first_day', {'amount': 6})
        self.set(there, 'flows', 'tag_workshop', {'name': words(*['Tag orders'] * 4)})
        self.post('/capacity/pools', {'resourceKey': ROOM, 'totalCapacity': 6, 'unit': 'place'}, there)
        page = next(row for row in req('/api/apps/site_builder/entities/pages', headers=there)['elements'] if row['id'] == 'workshop-day')
        page['content']['blocks'][0]['text']['en-GB'] = 'Build something bigger'
        req('/api/apps/site_builder/actions/save_page', {'id': page['id'], 'revision': page['revision'], 'fields': {k: v for k, v in page.items() if k not in ('id', 'revision')}}, there)

    def add(self, stage):
        """Adds one unit of every kind that can be new; returns what the release added by kind."""
        there = {**self.owner, 'x-tenant': stage}
        lamp = Shop.product(self.view(there), 'Second lamp')
        self.category(there, 'Benches')
        self.asset(there, 'Second manual')
        self.picture(there, 'coat')
        self.set(there, 'channels', 'south', {'name': {'en-GB': 'South'}, 'kind': 'storefront', 'active': True, 'locales': ['en-GB'], 'productIds': [lamp]})
        self.master(there, {'name': 'Bench South GmbH'}, 'south')
        self.settings(there, lambda data: data['shipping'][0].update(price=2), 'south')
        self.settings(there, lambda data: data['shipping'].append({**data['shipping'][0], 'id': 'by-hand', 'name': 'By hand'}))
        self.req('/api/knowledge/documents', {'title': 'Opening hours', 'content': 'From nine to five.'}, there)
        self.set(there, 'inputs', 'group_new', {'kind': 'customerGroup', 'value': 'retail'})
        self.unit(there, 'hr', 0, 5000)
        self.record(there, 'second')
        # A sandbox starts without the experiments of the live shop, so one is always new.
        self.night(there)
        self.experiment(stage, 'hero')
        self.set(there, 'rules', 'any_order', {'name': words(*['Any order'] * 4), 'active': True, 'condition': {'type': 'alwaysValid'}})
        self.set(there, 'promotions', 'second_day', {'name': words(*['Second day'] * 4), 'active': True, 'code': 'SECONDDAY', 'kind': 'absolute', 'amount': 3,
                                                     'rule': {'type': 'alwaysValid'}, 'exclusive': False, 'priority': 1, 'maxUses': None, 'start': None, 'end': None})
        self.set(there, 'flows', 'greet', flow(words(*['Greet'] * 4), {'type': 'alwaysValid'}, step('tag', 'action.add.order.tag', {'tags': ['hello']})))
        self.post('/capacity/pools', {'resourceKey': 'yard', 'totalCapacity': 2, 'unit': 'place'}, there)
        self.post('/eis/evaluators', {'portId': 'tenth_free', 'version': '2.0.0', 'sourceWat': TENTH, 'unitSchema': {}}, there)

    def view(self, headers):
        """The shop as a sandbox sees it, for the steps that write with the rights of the owner."""
        other = object.__new__(type(self))
        other.__dict__.update({**self.__dict__, 'owner': headers, 'id': headers['x-tenant'], 'public': headers})
        return other
