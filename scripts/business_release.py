#!/usr/bin/env python3
"""A business model goes through sandbox, comparison and release: what is sold changes, what was agreed stays, and every release states exactly what the shop consists of. HTTP and PostgreSQL; synthetic data only."""
import json
import os
import subprocess
import time
import urllib.error
import urllib.request
import uuid
from concurrent.futures import ThreadPoolExecutor

import release_manifest
from testing import published_sale
from testing.app_approval import consent
from testing.business_records import COMMERCE, Shop
from testing.database import psql, target
from testing.model_plans import digest
from testing.runtime import ROOT
from testing.usage_agreement import publish_tariff

BASE = os.environ.get('BASE_URL', 'http://127.0.0.1:8787')
SUFFIX = uuid.uuid4().hex[:8]
MODEL = f'fleet-{SUFFIX}'
READING = {'unit': 'reading', 'baseMinor': 2900, 'includedUnits': 1000}
REPLACED = "This offer has changed since it was put in the cart; take it out and add it again"


def req(path, body=None, headers=None, expected=200, method=None):
    if path == '/api/apps' and body is not None:
        body = consent(body)
    call = urllib.request.Request(
        BASE + path, data=None if body is None else json.dumps(body).encode(),
        headers={'Content-Type': 'application/json', **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(call, timeout=60) as answer:
            status, raw = answer.status, answer.read()
    except urllib.error.HTTPError as error:
        status, raw = error.code, error.read()
    value = json.loads(raw)
    assert status == expected, (path, status, expected, json.dumps(value)[:900])
    return value


def sql(statement):
    run = subprocess.run(psql(*target(), '-XqtA', '-v', 'ON_ERROR_STOP=1'), input=statement, text=True, capture_output=True)
    if run.returncode:
        raise RuntimeError(run.stderr.strip())
    return run.stdout.strip()


def check(text):
    print('PASS', text, flush=True)


def told(refused):
    return refused['errors'][0]['detail']


def verify(shop, *options, differs=()):
    """Runs the independent script as an operator does; `differs` are the units it has to name."""
    run = subprocess.run(['python3', str(ROOT / 'scripts/release_manifest.py'), '--shop', shop.id, *options], text=True, capture_output=True, cwd=ROOT)
    assert run.stdout, run.stderr
    report = json.loads(run.stdout.splitlines()[-1])
    assert (run.returncode, [found['unit'] for found in report['differences']]) == (1 if differs else 0, list(differs)), run.stdout
    return report


class Sandbox:
    """A private copy of the shop with its comparison and releases."""

    def __init__(self, shop, name):
        self.shop, self.req = shop, shop.req
        self.id = self.req('/api/environments', {'name': name}, shop.owner)['id']
        self.owner, self.public = {**shop.owner, 'x-tenant': self.id}, {**shop.owner, 'x-tenant': self.id}

    def comparison(self, headers=None):
        answer = self.req(f'/api/environments/{self.id}/diff', headers=headers or self.shop.owner)
        return {change['key']: change for change in answer['changes']}

    def release(self, *keys, expected=200, headers=None):
        """Releases these units, or every change."""
        changes = self.comparison()
        chosen = [{'key': key, 'digest': changes[key]['digest']} for key in keys or changes]
        return self.req(f'/api/environments/{self.id}/release', {'approve': True, 'selections': chosen}, headers or self.shop.owner, expected)


class Fleet(Shop):
    """A shop that rents bicycles out and bills their usage under one model."""

    def __init__(self, name):
        super().__init__(req, name)
        self.rental, self.usage = self.product('Bicycle rental'), self.product('Kilometres')
        self.post('/capacity/pools', {'resourceKey': 'bicycle', 'totalCapacity': 40, 'unit': 'bicycle'})
        self.start = int(time.time()) // 86400 * 86400 + 90 * 86400
        self.made = {}

    def publish_fleet(self, version, per_unit, headers=None):
        rental = published_sale.part(published_sale.LOAN, self.rental, 'bicycle')
        self.made[version] = publish_tariff(req, headers or self.owner, MODEL, {**READING, 'minorPerUnit': per_unit}, version, (rental,), self.usage)
        return self.made[version]

    def lines(self, version, buyer):
        """The cart lines of a rental with metered usage, as the storefront puts them in a cart."""
        self.start += 86400
        return published_sale.cart_lines(req, buyer, self.id, self.made[version], (self.start, self.start + 86400))

    def cart(self, version):
        """A guest who has a rental under a version of the model in the cart."""
        return self.fill(lambda buyer: self.lines(version, buyer))

    def sell(self, version, label):
        return self.place(self.cart(version), f'{label}-{SUFFIX}')

    def bill(self, order, period, units=1300):
        self.post('/metering/record', {'subscriptionId': order, 'externalEventId': f'{order}-{period}', 'source': 'odometer', 'meterUnit': 'reading', 'quantity': units, 'periodKey': period})
        return self.post('/metering/rate', {'subscriptionId': order, 'periodKey': period})['kernelTotalMinor']

    def activate_version(self, version, headers=None):
        settings = req('/api/merchant/commerce', headers=headers or self.owner)
        settings['data']['activeBusinessModels'] = [{'id': MODEL, 'version': version}]
        req('/api/merchant/commerce', settings, headers or self.owner, method='PUT')

    def sold(self, headers=None):
        """What the storefront offers under the model: its version and what a reading costs."""
        model = next(m for m in req('/store-api/commerce/models', headers=headers or self.public)['models'] if m['id'] == MODEL)
        assert model['latestVersion'] >= model['version'], model
        line = next(line for line in model['offerPlan']['lines'] if line['lineId'].endswith('usage-meter'))
        return model['version'], line['tariff']['minorPerUnit']


def save_page(headers, text, revision):
    req('/api/apps/site_builder/actions/save_page', {'id': 'bicycles', 'revision': revision, 'fields': {
        'channel': 'default', 'slug': 'bicycles', 'title': {'en-GB': 'Bicycles', 'de-DE': 'Fahrräder'}, 'kind': 'page', 'status': 'published', 'starts_at': None,
        'content': {'blocks': [{'id': 'intro', 'kind': 'text', 'text': {'en-GB': text}}]}, 'theme': {}, 'seo': None, 'author': None, 'category': None}}, headers)


def save_flow(headers, tag, revision):
    req('/api/automation/flows/tag_rentals', {'revision': revision, 'data': {
        'name': {'en-GB': 'Tag rentals', 'de-DE': 'Mieten kennzeichnen'}, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'},
        'action': 'pipeline', 'instruction': {'en-GB': 'Tag the order'}, 'locale': 'en-GB',
        'pipeline': {'entry': 'tag', 'nodes': [{'kind': 'action', 'id': 'tag', 'action': 'action.add.order.tag', 'config': {'tags': [tag]}, 'next': None}]}}}, headers, method='PUT')


PAGE, FLOW = 'appdata:site_builder:pages:bicycles', 'flow:tag_rentals'
MODELS = {f'model:{MODEL}@2.0.0', f'offer:offer:{MODEL}@2.0.0'}
CHANGED = {*MODELS, 'settings', PAGE, FLOW}


def state(shop):
    """Everything the live shop consists of, read from its rows."""
    return digest(release_manifest.live_units(release_manifest.Database(shop.id)))


def open_shop():
    """The live shop sells version 1. Three agreements are made on it, one of them ends."""
    shop = Fleet(f'fleet-{SUFFIX}')
    shop.publish_fleet('1.0.0', 2)
    shop.activate_version('1.0.0')
    req('/api/apps', {'builtIn': 'site_builder'}, shop.owner)
    save_page(shop.owner, 'Rent a bicycle', 0)
    save_flow(shop.owner, 'rental', 0)
    orders = [shop.sell('1.0.0', label) for label in ('first', 'second', 'ended')]
    ended = req(f'/api/merchant/orders/{orders.pop()}', headers=shop.owner)
    req(f"/api/merchant/orders/{ended['id']}/transition", {'revision': ended['revision'], 'kind': 'order', 'state': 'cancelled'}, shop.owner)
    assert shop.bill(orders[0], '2027-01') == 3500
    return shop, orders


def prepare(shop):
    """In a sandbox the model gets a new unit price, one page and one flow change."""
    stage = Sandbox(shop, 'New price')
    assert stage.comparison() == {}, stage.comparison().keys()
    assert shop.sold(stage.public) == ('1.0.0', 2)
    shop.publish_fleet('2.0.0', 5, stage.owner)
    listed = next(m for m in req('/store-api/commerce/models', headers=stage.public)['models'] if m['id'] == MODEL)
    assert (listed['version'], listed['latestVersion']) == ('1.0.0', '2.0.0'), listed
    # Studio plans the work on the same version the storefront sells.
    assert req(f'{COMMERCE}/tasks/{MODEL}/admin', headers=stage.owner)['profileVersion'] == '1.0.0'
    assert set(stage.comparison()) == MODELS, stage.comparison().keys()
    assert shop.sold(stage.public) == ('1.0.0', 2)
    shop.activate_version('2.0.0', stage.owner)
    save_page(stage.owner, 'Rent a bicycle at the new price', 1)
    save_flow(stage.owner, 'rental-2', 1)
    return stage


def verify_comparison(shop, stage):
    """Exactly these units, each with the agreements that stay on version 1."""
    changes = stage.comparison()
    assert set(changes) == CHANGED, set(changes) ^ CHANGED
    assert not any(change['conflict'] for change in changes.values()), changes
    replaced = [{'model': MODEL, 'version': '1.0.0', 'open': 2}]
    assert {key: change.get('agreements', []) for key, change in changes.items()} == {
        key: [] if key in (PAGE, FLOW) else replaced for key in CHANGED}, changes
    needs = {key: set(change.get('needs', [])) for key, change in changes.items()}
    assert needs == {PAGE: set(), FLOW: set(), 'settings': MODELS, f'offer:offer:{MODEL}@2.0.0': {f'model:{MODEL}@2.0.0'}, f'model:{MODEL}@2.0.0': {f'offer:offer:{MODEL}@2.0.0'}}, needs
    # A new version is compared with the one it replaces.
    for kind in ('model:', 'offer:offer:'):
        sold = changes[f'{kind}{MODEL}@2.0.0']['replaces']
        assert sold['key'] == f'{kind}{MODEL}@1.0.0' and sold['value'] == release_manifest.live_units(release_manifest.Database(shop.id))[sold['key']], sold
    counted = sql(f"""SELECT count(DISTINCT a.id) FROM kernel_agreements a JOIN kernel_obligations o ON o.tenant=a.tenant AND o.agreement_id=a.id
        JOIN kernel_model_locks l ON l.tenant=a.tenant AND l.id=a.model_lock_id WHERE a.tenant='{shop.id}' AND l.model_id='{MODEL}' AND o.state IN ('pending','ready')""")
    assert counted == '2', counted
    for key, change in changes.items():
        assert digest(change['after']) == change['digest'], key
    # Another agreement counts at once: the number is read from the kernel, not kept in the sandbox.
    third = shop.sell('1.0.0', 'third')
    assert stage.comparison()['settings']['agreements'][0]['open'] == 3
    check('The comparison of the sandbox shows exactly the changed model, its offer, the settings, the page and the flow, with the open agreements of version 1')
    return third


def verify_refusal(shop, stage):
    """The settings cannot sell a version that is neither live nor part of the release."""
    before = state(shop)
    for left_out in ({f'model:{MODEL}@2.0.0', f'offer:offer:{MODEL}@2.0.0'}, {f'model:{MODEL}@2.0.0'}):
        refused = told(stage.release(*(CHANGED - left_out), expected=409))
        assert f'{MODEL}@2.0.0' in refused and 'neither live nor part of this release' in refused, refused
    # A model without its offer would be sold on terms nobody reviewed.
    offer = f'offer:offer:{MODEL}@2.0.0'
    for chosen in (CHANGED - {offer}, {f'model:{MODEL}@2.0.0'}):
        refused = stage.release(*chosen, expected=409)
        assert 'is sold by offer' in told(refused) and refused['errors'][0]['pointer'] == f'/release/offer/{MODEL}@2.0.0', refused
    alone = stage.release('settings', expected=409)
    assert f'{MODEL}@2.0.0' in told(alone) and alone['errors'][0]['pointer'] == f'/release/model/{MODEL}@2.0.0', alone
    assert state(shop) == before and shop.sold() == ('1.0.0', 2)
    assert sql(f"SELECT count(*) FROM release_manifests WHERE tenant='{shop.id}'") == '0'
    assert req('/api/environments', headers=shop.owner)['releases'] == []
    kept = shop.sell('1.0.0', 'refused-release')
    check('A release without the model its settings sell or without the offer of a model is refused with 409, changes nothing and leaves version 1 on sale')
    return kept


def verify_release(shop, stage, orders):
    """After the release version 2 is sold and version 1 stays what it was for its agreements."""
    waiting = shop.cart('1.0.0')
    done = stage.release()
    assert set(done['published']) == CHANGED, done
    assert shop.sold() == ('2.0.0', 5)
    tasks = req(f'/store-api/commerce/tasks/{MODEL}', headers=shop.public)
    assert tasks['profileVersion'] == '2.0.0', tasks
    new = shop.sell('2.0.0', 'new')
    assert told(shop.place(waiting, f'late-{SUFFIX}', 409)) == REPLACED
    late = shop.visitor()
    assert told(req('/store-api/checkout/cart/line-item', {'items': shop.lines('1.0.0', late)}, late, 409)) == REPLACED
    check('After the release the storefront and the checkout sell version 2 and refuse a cart of version 1')
    assert shop.bill(orders[0], '2027-02') == 3500 and shop.bill(orders[1], '2027-02') == 3500
    assert shop.bill(new, '2027-02') == 4400
    check('Agreements of version 1 close their next period at their own unit price, the new one at the new price')
    assert stage.comparison() == {}, stage.comparison().keys()
    report = verify(shop, '--manifest', done['id'])
    assert report['manifests'] == 2 and report['units'] == len(release_manifest.live_units(release_manifest.Database(shop.id))), report
    check('The independent script reads the shop from the database and finds no difference to the manifest of the release')
    return done


def verify_manifest(shop, stage, done):
    """The stored manifest covers the whole shop and names what the release changed."""
    listed = req('/api/environments', headers=shop.owner)['releases']
    assert [(r['id'], r['recorded']) for r in listed] == [(done['id'], True)], listed
    contents = req(f"/api/releases/{done['id']}", headers=shop.owner)
    changed = {unit['key']: unit['change'] for unit in contents['units'] if unit['change']}
    assert changed == {key: 'added' if key in MODELS else 'changed' for key in CHANGED}, changed
    assert {unit['kind'] for unit in contents['units']} >= {'model', 'offer', 'pool', 'settings', 'product', 'appdata', 'app', 'flow', 'order-workflow'}
    assert (contents['format'], contents['origin'], contents['environment'], contents['digest']) == (1, 'release', stage.id, done['digest']), contents
    assert contents['requires']['capabilities'] and contents['requires']['apps'] == [], contents['requires']
    assert contents['software']['version'] and contents['removed'] == [], contents
    before = req(f"/api/releases/{contents['parent']['id']}", headers=shop.owner)
    assert (before['origin'], before['parent'], before['position']) == ('live', None, 1), before
    assert not any(unit['key'] in MODELS for unit in before['units']) and before['digest'] == contents['parent']['digest']
    stored = sql(f"SELECT count(*), count(DISTINCT digest) FROM release_unit_values WHERE tenant='{shop.id}'").split('|')
    assert stored[0] == stored[1] and int(stored[0]) == len({unit['digest'] for unit in before['units'] + contents['units']}), stored
    # Bookings, orders, customers and agreements never enter a manifest.
    text = sql(f"SELECT string_agg(value,' ') FROM release_unit_values WHERE tenant='{shop.id}'")
    held = sql(f"SELECT id FROM capacity_allocations WHERE tenant='{shop.id}' LIMIT 1")
    assert held and held not in text and '@example.test' not in text
    req(f"/api/releases/{done['id']}", headers=Shop(req, f'other-{SUFFIX}').owner, expected=404)
    check('A release stores format, parent, software, needed capabilities and every unit of the shop once per content; a past release can be read again')
    # Recording the unchanged shop writes nothing; a change made in the live shop directly gets a manifest of its own.
    again = req('/api/releases', {}, shop.owner)
    assert (again['written'], again['id']) == (False, done['id']), again
    shop.post('/capacity/pools', {'resourceKey': 'bicycle', 'totalCapacity': 41, 'unit': 'bicycle'})
    verify(shop, differs=['pool:bicycle'])
    recorded = req('/api/releases', {}, shop.owner)
    assert recorded['written'] and recorded['position'] == 3, recorded
    verify(shop)
    assert req(f"/api/releases/{recorded['id']}", headers=shop.owner)['parent'] == {'id': done['id'], 'digest': done['digest']}
    check('The live shop is recorded on request, once per state')


def verify_named_values(shop):
    """The record of a shop keeps the names its flows and rules use, and no address behind them."""
    values = {'crew': ('customerGroup', 'b2b'), 'desk': ('mail', 'someone@example.test'), 'hook': ('webhook', 'https://hooks.example.test/?to=someone%40example.test'), 'later': ('mail', None)}
    for name, (kind, value) in values.items():
        req(f'/api/automation/inputs/{name}', {'revision': 0, 'data': {'kind': kind, 'value': value}}, shop.owner, method='PUT')
    recorded = req('/api/releases', {}, shop.owner)
    found = {unit['key']: unit['value'] for unit in req(f"/api/releases/{recorded['id']}", headers=shop.owner)['units'] if unit['change']}
    assert found == {'input:crew': {'kind': 'customerGroup', 'value': 'b2b'}, 'input:desk': {'kind': 'mail', 'valued': True},
                     'input:hook': {'kind': 'webhook', 'valued': True}, 'input:later': {'kind': 'mail', 'valued': False}}, found
    verify(shop)
    req('/api/automation/inputs/later', {'revision': 1, 'data': {'kind': 'mail', 'value': 'nobody@example.test'}}, shop.owner, method='PUT')
    verify(shop, differs=['input:later'])
    assert req('/api/releases', {}, shop.owner)['written']
    verify(shop)
    check('A record of the shop names the values of its flows and rules, and says of an address only that there is one')


class Altered(release_manifest.Database):
    """The database with one byte of one stored unit changed."""

    def __init__(self, shop, wanted):
        super().__init__(shop)
        self.wanted = wanted

    def rows(self, columns, source, **values):
        found = super().rows(columns, source, **values)
        if 'release_unit_values' in source:
            return [[name, text[:-2] + ('x' if text[-2] != 'x' else 'y') + text[-1] if name == self.wanted else text] for name, text in found]
        return found


def verify_one_byte(shop):
    """One changed byte in the live rows or in the stored content is named with its unit."""
    unit = f'model:{MODEL}@2.0.0'
    row = f"tenant='{shop.id}' AND model_id='{MODEL}' AND version='2.0.0'"
    kept = sql(f'SELECT definition FROM business_model_definitions WHERE {row}')
    assert '"minorPerUnit": 5' in kept, kept[:400]
    # A published definition cannot be changed; only the owner of the database can, with its guards off.
    write = lambda document: sql(f"BEGIN; SET LOCAL session_replication_role=replica; UPDATE business_model_definitions SET definition=$d${document}$d$ WHERE {row}; COMMIT;")
    write(kept.replace('"minorPerUnit": 5', '"minorPerUnit": 6', 1))
    try:
        verify(shop, differs=[unit])
    finally:
        write(kept)
    flow = f"commerce_flows SET data=jsonb_set(data,'{{name,en-GB}}','\"%s\"') WHERE tenant='{shop.id}' AND id='tag_rentals'"
    sql('UPDATE ' + flow % 'Tag rentalz')
    try:
        verify(shop, differs=[FLOW])
    finally:
        sql('UPDATE ' + flow % 'Tag rentals')
    verify(shop)
    stored = json.loads(sql(f"SELECT document FROM release_manifests WHERE tenant='{shop.id}' ORDER BY position DESC LIMIT 1"))
    wanted = next(part['digest'] for part in stored['units'] if part['key'] == unit)
    found = release_manifest.check(Altered(shop.id, wanted), stored_only=True)['differences']
    assert [part['unit'] for part in found] == [unit], found
    for table, column in (('release_unit_values', 'value'), ('release_manifests', 'document')):
        try:
            sql(f"UPDATE {table} SET {column}={column}||' ' WHERE tenant='{shop.id}'")
        except RuntimeError as refused:
            assert 'digest_check' in str(refused), refused
        else:
            raise AssertionError(f'{table} accepted content that its digest does not name')
    check('One changed byte in a live row or in the stored content is named with its unit, and the database refuses content its digest does not name')


def verify_apps(shop):
    """An app and an operation a released model needs have to be live or part of the release."""
    stage = Sandbox(shop, 'Engraving')
    req('/api/apps', {'builtIn': 'engraving'}, stage.owner)
    entry = {'kind': 'capability', 'entryId': 'deliver', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}

    def publish(name, app, headers):
        definition = {'id': name, 'version': '1.0.0', 'parameters': {}, 'entries': [entry], 'exports': ['deliver']}
        return req(f'{COMMERCE}/models/compile', {'rootId': name, 'versionReq': '=1.0.0', 'definitions': [definition], 'bindApps': [{'app': app}]}, headers)

    publish('engraved-gifts', 'engraving', stage.owner)
    changes = stage.comparison()
    model = [key for key in changes if 'engraved-gifts' in key]
    assert 'app:engraving' in changes['model:engraved-gifts@1.0.0']['needs'], changes['model:engraved-gifts@1.0.0']
    before = state(shop)
    refused = stage.release(*model, expected=409)['errors'][0]
    assert 'engraving' in refused['detail'] and refused['pointer'] == '/release/binding/engraved-gifts@1.0.0', refused
    assert state(shop) == before
    done = stage.release('app:engraving', *model)
    assert 'app:engraving' in done['published']
    # The model is live and not sold: only the settings decide what the shop needs to sell.
    assert req(f"/api/releases/{done['id']}", headers=shop.owner)['requires']['apps'] == []
    # The service of this app is not connected, so its operations cannot run in the live shop.
    documents = json.loads((ROOT / 'extensions/apps/edi/manifest.json').read_text())
    req('/api/apps', {'manifest': documents}, shop.owner)
    served = Sandbox(shop, 'Documents')
    req('/api/apps', {'manifest': documents}, served.owner)
    assert publish('document-orders', 'edi', served.owner)['missingBindings']
    model = [key for key in served.comparison() if 'document-orders' in key]
    before = state(shop)
    refused = told(served.release(*model, expected=409))
    assert 'document-orders@1.0.0 needs' in refused and 'app.edi.' in refused, refused
    assert state(shop) == before
    verify(shop, '--manifest', done['id'], '--stored')
    check('A model is released only with the apps and operations it needs')


def verify_app_of_model_on_sale():
    """An app cannot go live in a version that stops a model on sale; with a fitting version of the model it can."""
    shop = Fleet(f'gifts-{SUFFIX}')
    app = json.loads((ROOT / 'extensions/apps/engraving/manifest.json').read_text())
    app = {**app, 'id': 'gift_notes', 'name': {language: 'Gift notes' for language in ('en-GB', 'de-DE', 'es-ES', 'fr-FR')}}
    req('/api/apps', {'manifest': app}, shop.owner)

    def publish(version, headers):
        body = {'rootId': 'gifts', 'versionReq': f'={version}', 'definitions': [], 'bindApps': [{'app': 'gift_notes'}],
                'composeProfiles': [{'id': 'digital-access', 'version': '1.0.0', 'products': {}}]}
        preview = req(f'{COMMERCE}/models/compile', {**body, 'previewOnly': True}, headers)
        req(f'{COMMERCE}/models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, headers)

    def sell(version, headers):
        settings = req(COMMERCE, headers=headers)
        settings['data']['activeBusinessModels'] = [{'id': 'gifts', 'version': version}]
        req(COMMERCE, settings, headers, method='PUT')

    def on_sale():
        recorded = req('/api/releases', {}, shop.owner)['id']
        needed = req(f'/api/releases/{recorded}', headers=shop.owner)['requires']['apps']
        return req('/store-api/commerce/tasks/gifts', headers=shop.public)['profileVersion'], needed

    publish('1.0.0', shop.owner)
    # The newest version is on sale while the settings name none; then the one they name.
    for named, old, new, notes in ((False, '1.0.0', '2.0.0', '9.0.0'), (True, '2.0.0', '3.0.0', '10.0.0')):
        if named:
            sell(old, shop.owner)
        version, [needed] = on_sale()
        assert version == old and needed['id'] == 'gift_notes', (version, needed)
        stage = Sandbox(shop, f'Notes {notes}')
        req('/api/apps', {'manifest': {**app, 'version': notes}}, stage.owner)
        before = state(shop)
        refused = stage.release('app:gift_notes', expected=409)['errors'][0]
        assert refused['pointer'] == f'/release/app/gifts@{old}', refused
        assert state(shop) == before and on_sale()[0] == old
        publish(new, stage.owner)
        if named:
            sell(new, stage.owner)
        stage.release()
        assert on_sale() == (new, [{'id': 'gift_notes', 'version': f'^{notes}'}]), on_sale()
    check('An app is not released in a version that stops a model on sale, unless a fitting version of the model goes on sale with it')


def verify_agents():
    """Agents and visitors who buy over the kernel protocol are offered the version the settings name."""
    shop = Shop(req, f'agents-{SUFFIX}')
    line = {'lineId': 'seat', 'resourceType': 'catalog_product', 'commitment': 'grant_access', 'charge': 'once', 'requiresSlot': False, 'timing': 'advance'}
    kinds = {'unitMinor': 'integer', 'taxBps': 'integer', 'currency': 'string', 'commitments': 'array'}

    def publish(version, price):
        definition = {'id': 'plan', 'version': version, 'parameters': {name: {'valueType': kind, 'required': True} for name, kind in kinds.items()},
                      'values': {'unitMinor': price, 'taxBps': 1900, 'currency': 'EUR', 'commitments': [line]}, 'exports': [],
                      'entries': [{'kind': 'capability', 'entryId': 'access', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}]}
        req(f'{COMMERCE}/models/compile', {'rootId': 'plan', 'versionReq': f'={version}', 'definitions': [definition]}, shop.owner)

    def sell(version):
        settings = req(COMMERCE, headers=shop.owner)
        settings['data']['activeBusinessModels'] = [{'id': 'plan', 'version': version}]
        req(COMMERCE, settings, shop.owner, method='PUT')

    def ask(verb, args, expected=200, path='/store-api/commerce/eis/execute', headers=None):
        return req(path, {'verb': verb, 'idempotencyKey': uuid.uuid4().hex, 'args': args}, headers or shop.public, expected)

    def quote(version, expected=200):
        return ask('request_quote', {'offerId': 'offer:plan', 'offerVersion': version, 'valuationInput': {'selectionKey': 'seat', 'quantity': 1}}, expected)

    def offered(**ways):
        return {row['offer']['modelLockId'] for row in ask('discover_offers', {}, **ways)['result']['offers']}

    def quotable():
        space = req('/store-api/commerce/eis/action-space', headers=shop.public)
        return {entry['defaults'].get('offerId') for entry in space['actions'] + space['blockedActions'] if entry['verb'] == 'request_quote'}

    req(f'{COMMERCE}/eis/setup', {
        'principals': [{'id': 'buyer', 'partyRef': 'guest', 'displayKind': 'customer', 'active': True},
                       {'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
        'mandates': [{'id': 'm-guest', 'principalId': 'buyer', 'role': 'buyer', 'allowedActions': ['request_quote'], 'active': True},
                     {'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}]}, shop.owner)
    publish('1.0.0', 1000)
    assert offered() == {'plan@1.0.0'} and quote(1)['result']['quote']['totalMinor'] == 1190
    publish('2.0.0', 2000)
    assert offered() == {'plan@2.0.0'} and quote(2)['result']['quote']['totalMinor'] == 2380
    # Naming the earlier version puts it back on sale, as the next version of the one offer the model has.
    sell('1.0.0')
    promised = quote(3)['result']['quote']
    assert offered() == {'plan@1.0.0'} and quotable() == {'offer:plan'} and promised['totalMinor'] == 1190
    sell('2.0.0')
    assert offered() == {'plan@2.0.0'} and quotable() == {'offer:plan'}
    assert quote(4)['result']['quote']['totalMinor'] == 2380 and 'not found' in told(quote(3, 400))
    assert ask('commit_agreement', {'quoteId': promised['id']}, path=f'{COMMERCE}/eis/execute', headers=shop.owner)['result']['agreement']['modelLockId'] == 'plan@1.0.0'
    tool = req('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': 'eis.discover_offers', 'arguments': {}}}, shop.public)
    assert 'plan@1.0.0' not in json.dumps(tool) and 'error' not in tool, tool
    assert 'plan@1.0.0' in offered(path=f'{COMMERCE}/eis/query', headers=shop.owner)
    check('Agents and visitors are offered and quoted only the version the settings put on sale; a quote made before holds, and a merchant still sees the replaced version')


class Pass(Shop):
    """A shop that sells access under one model with one offer; every version of the model states how long it runs."""

    def __init__(self, name):
        super().__init__(req, name)
        self.item = self.product('Day pass')

    def publish_pass(self, version, days, headers=None):
        line = {'lineId': 'seat', 'resourceType': 'catalog_product', 'commitment': 'grant_access', 'charge': 'once', 'requiresSlot': False, 'timing': 'advance'}
        definition = {'id': 'pass', 'version': version, 'parameters': {name: {'valueType': kind, 'required': True} for name, kind in (('commitments', 'array'), ('accessTerms', 'object'))},
                      'values': {'commitments': [line], 'accessTerms': {'seat': {'days': days}}}, 'exports': [],
                      'entries': [{'kind': 'capability', 'entryId': 'access', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}]}
        req(f'{COMMERCE}/models/compile', {'rootId': 'pass', 'versionReq': f'={version}', 'definitions': [definition]}, headers or self.owner)

    def put_on_sale(self, version, headers=None):
        """Names the version in the settings, or none."""
        settings = req(COMMERCE, headers=headers or self.owner)
        settings['data']['activeBusinessModels'] = [{'id': 'pass', 'version': version}] if version else []
        req(COMMERCE, settings, headers or self.owner, method='PUT')

    def offer(self, headers=None):
        return next(offer for offer in req(f'{COMMERCE}/offers', headers=headers or self.owner)['offers'] if offer['id'] == 'offer:pass')

    def change(self, headers=None, step='revise', **fields):
        now = self.offer(headers)
        expected = {'expectedVersion': now['version']} if now['state'] == 'on_sale' else {}
        return req(f'{COMMERCE}/offers/{step}', {'offerId': 'offer:pass', **expected, **fields}, headers or self.owner)

    def sold(self, headers=None):
        """What the storefront, Studio and the plan of the work say is sold: the model version, the offer version and the days of access."""
        shown = next((m for m in req('/store-api/commerce/models', headers=headers or self.public)['models'] if m['id'] == 'pass'), None)
        if not shown:
            return None
        offer = self.offer({**self.owner, 'x-tenant': (headers or self.public)['x-tenant']})
        listed = next(one for one in offer['versions'] if one['onSale'])
        days = shown['parameters']['accessTerms']['seat']['days']
        assert (shown['offer'], listed['model'], offer['lines'][0]['accessTerms']['days']) == (
            {'id': 'offer:pass', 'version': offer['version']}, f"pass@{shown['version']}", days), (shown, offer)
        assert req(f'{COMMERCE}/tasks/pass/admin', headers={**self.owner, 'x-tenant': (headers or self.public)['x-tenant']})['profileVersion'] == shown['version']
        return shown['version'], offer['version'], days

    def cart(self, version):
        line = {'lineId': 'seat', 'commitment': 'grant_access', 'resourceType': 'catalog_product', 'charge': 'once'}
        return self.fill([published_sale.cart_line(self.id, 'offer:pass', 'pass', line, self.item, version)])


def verify_one_offer():
    """A model that is no composition has one offer. It sells the version the settings name, also after a release."""
    shop = Pass(f'pass-{SUFFIX}')
    shop.publish_pass('1.0.0', 1)
    shop.publish_pass('2.0.0', 2)
    assert shop.sold() == ('2.0.0', 2, 2)
    shop.publish_pass('1.5.0', 15)
    shop.publish_pass('3.0.0-rc.1', 31)
    assert shop.sold() == ('2.0.0', 2, 2), 'neither a lower version nor a pre-release replaces the one on sale'
    shop.put_on_sale('2.0.0')
    assert shop.sold() == ('2.0.0', 2, 2)
    shop.publish_pass('3.0.0', 3)
    assert shop.sold() == ('2.0.0', 2, 2), 'publishing is not selling while the settings name a version'
    shop.change(accessTerms={'seat': {'days': 20}})
    assert shop.sold() == ('2.0.0', 3, 20)
    waiting = shop.cart(3)
    shop.put_on_sale('3.0.0')
    assert shop.sold() == ('3.0.0', 4, 3)
    assert told(shop.place(waiting, f'replaced-{SUFFIX}', 409)) == REPLACED
    shop.place(shop.cart(4), f'pass-{SUFFIX}')
    # The version before comes back with the terms the shop had given its offer.
    shop.put_on_sale('2.0.0')
    assert shop.sold() == ('2.0.0', 5, 20)
    shop.put_on_sale(None)
    assert shop.sold() == ('2.0.0', 5, 20), 'the settings name no version any more, so the offer decides'
    shop.put_on_sale('2.0.0')
    by_hand = {'offers': [{'id': 'offer:pass', 'modelLockId': 'pass@3.0.0', 'offerVersion': 6, 'parameters': {}, 'active': True}]}
    assert 'sell another version' in told(req(f'{COMMERCE}/eis/setup', by_hand, shop.owner, 409))
    check('A model with one offer is sold in the version the settings name, with the terms its offer had for that version; without a name the offer decides')

    stage = Sandbox(shop, 'Longer pass')
    shop.publish_pass('4.0.0', 4, stage.owner)
    assert set(stage.comparison()) == {'model:pass@4.0.0'} and shop.sold(stage.public) == ('2.0.0', 5, 20)
    shop.put_on_sale('4.0.0', stage.owner)
    shop.change(stage.owner, accessTerms={'seat': {'days': 40}})
    assert shop.sold(stage.public) == ('4.0.0', 7, 40)
    offer, changes = 'offer:offer:pass', stage.comparison()
    assert set(changes) == {'model:pass@4.0.0', offer, 'settings'}
    assert set(changes[offer]['needs']) == {'model:pass@4.0.0', 'settings'}, changes[offer]
    before = state(shop)
    refused = stage.release('model:pass@4.0.0', offer, expected=409)
    assert refused['errors'][0]['pointer'] == '/release/sale/pass@2.0.0', refused
    refused = stage.release('model:pass@4.0.0', 'settings', expected=409)
    assert refused['errors'][0]['pointer'] == '/release/offer/pass@4.0.0', refused
    assert state(shop) == before and shop.sold() == ('2.0.0', 5, 20)
    waiting = shop.cart(5)
    stage.release()
    assert shop.sold() == ('4.0.0', 7, 40) and stage.comparison() == {}
    assert told(shop.place(waiting, f'released-{SUFFIX}', 409)) == REPLACED
    shop.place(shop.cart(7), f'longer-{SUFFIX}')
    check('A release sells the reviewed offer with the version its settings name; the offer or the settings alone are refused and change nothing')

    shop.change(stage.owner, 'withdraw')
    assert set(stage.comparison()) == {offer}
    stage.release()
    assert shop.sold() is None and shop.offer()['state'] == 'withdrawn' and stage.comparison() == {}, shop.offer()
    shop.change()
    assert shop.sold() == ('4.0.0', 8, 40)
    # Both shops made another version 9: the reviewer learns it, nothing is overwritten.
    stage = Sandbox(shop, 'Two changes')
    shop.change(stage.owner, accessTerms={'seat': {'days': 41}})
    shop.change(accessTerms={'seat': {'days': 42}})
    assert stage.comparison()[offer]['conflict']
    stage.release(expected=409)
    assert shop.sold() == ('4.0.0', 9, 42)
    check('A sale that ends in the sandbox ends in the live shop with the release, and two changes of one offer are a conflict')
    return shop


def verify_names(shop):
    """What buyers read about an offer is part of it: a sandbox has it, a release brings it and the manifest covers it."""
    offer, texts = 'offer:offer:pass', {'de': {'name': 'Tageskarte', 'description': 'Gilt am Tag des Kaufs'}, 'en': {'name': 'Day ticket'}}

    def called(headers, locale):
        shown = next(m for m in req('/store-api/commerce/models', headers={**headers, 'x-commerce-locale': locale})['models'] if m['id'] == 'pass')
        return shown['title'], shown['description']

    unnamed = called(shop.public, 'de-DE')
    stage = Sandbox(shop, 'A name')
    shop.change(stage.owner, translations=texts)
    changes = stage.comparison()
    assert set(changes) == {offer}, changes.keys()
    assert changes[offer]['after']['parameters']['translations'] == {'de': texts['de'], 'en': {'name': 'Day ticket', 'description': None}}, changes[offer]['after']
    assert called(stage.public, 'de-DE') == ('Tageskarte', 'Gilt am Tag des Kaufs') and called(shop.public, 'de-DE') == unnamed
    done = stage.release()
    assert called(shop.public, 'de-DE') == ('Tageskarte', 'Gilt am Tag des Kaufs') and called(shop.public, 'fr-FR') == ('Day ticket', None)
    assert stage.comparison() == {} and verify(shop, '--manifest', done['id'])['differences'] == []
    # The next version of the model is sold under the same name, in a new sandbox as well.
    stage = Sandbox(shop, 'Next version')
    shop.publish_pass('6.0.0', 6, stage.owner)
    shop.put_on_sale('6.0.0', stage.owner)
    assert shop.sold(stage.public)[0] == '6.0.0' and called(stage.public, 'de-DE')[0] == 'Tageskarte'
    # A name nobody released is found by the independent script.
    sql("""BEGIN; SET LOCAL session_replication_role=replica; UPDATE kernel_offers SET parameters=jsonb_set(parameters,'{translations,de,name}','"Monatskarte"')
        WHERE tenant='%s' AND id='offer:pass' AND active; COMMIT;""" % shop.id)
    assert called(shop.public, 'de-DE')[0] == 'Monatskarte'
    verify(shop, '--manifest', done['id'], differs=(offer,))
    check('The name and the description of an offer are reviewed and released with it, stay with the next version of the model and are covered by the manifest')


def verify_name_beside_a_version():
    """A name somebody gives the offer while the next version of its model is published is the name of that version."""
    shop = Pass(f'both-{SUFFIX}')
    shop.publish_pass('1.0.0', 1)
    offer = json.dumps([shop.id, 'offer:pass'], separators=(',', ':'))
    waiting = f"SELECT count(*) FROM pg_locks, (SELECT hashtextextended('{offer}',7737) AS key) o WHERE locktype='advisory' AND NOT granted " \
              'AND classid::bigint=((o.key>>32)&4294967295) AND objid::bigint=(o.key&4294967295)'
    with ThreadPoolExecutor(3) as pool:
        # Whoever holds the offer decides the order: first the name, then the version.
        held = pool.submit(sql, f"BEGIN; SELECT pg_advisory_xact_lock(hashtextextended('{offer}',7737)); SELECT pg_sleep(6); COMMIT;")
        time.sleep(1)
        changes = []
        for number, change in enumerate((lambda: shop.change(translations={'en': {'name': 'Day ticket'}}), lambda: shop.publish_pass('2.0.0', 2)), 1):
            changes.append(pool.submit(change))
            while sql(waiting) != str(number):
                assert not held.done(), 'both changes wait for the offer'
                time.sleep(.05)
        for change in (held, *changes):
            change.result()
    now = shop.offer()
    assert (shop.sold(), now['name']) == (('2.0.0', 3, 2), 'Day ticket'), now
    check('A name given while the next version of the model is published stays: the version takes it over')
    # Whoever waits longer than a connection may wait is told to come back, not that the server has a fault.
    with ThreadPoolExecutor(1) as pool:
        held = pool.submit(sql, f"BEGIN; SELECT pg_advisory_xact_lock(hashtextextended('{offer}',7737)); SELECT pg_sleep(14); COMMIT;")
        time.sleep(1)
        dearer = {'offerId': 'offer:pass', 'expectedVersion': now['version'], 'unitMinor': 990}
        refused = req(f'{COMMERCE}/offers/revise', dearer, shop.owner, 503)['errors'][0]
        assert refused['kind'] == 'temporarily_unavailable' and refused['retryable'] and 'still being written' in refused['detail'], refused
        assert not held.done(), 'the answer came while the offer was still held'
        held.result()
    assert shop.offer() == now
    check('A change that waits too long for another one of the same offer is answered with 503, may be sent again and has changed nothing')


def verify_versions():
    """Build data belongs to a version: its agreements are counted for it and for no other."""
    shop = Fleet(f'builds-{SUFFIX}')
    for version in ('1.0.0', '1.0.0+eu'):
        shop.publish_fleet(version, 2)
        shop.activate_version(version)
        shop.sell(version, 'plain' if version == '1.0.0' else 'build')
    shop.sell('1.0.0+eu', 'again')
    stage = Sandbox(shop, 'Next')
    shop.publish_fleet('2.0.0', 5, stage.owner)
    shop.activate_version('2.0.0', stage.owner)
    assert stage.comparison()['settings']['agreements'] == [{'model': MODEL, 'version': '1.0.0+eu', 'open': 2}], stage.comparison()['settings']
    check('The comparison counts the agreements of exactly the version it replaces, also when versions differ only in their build data')


def verify_pool(shop):
    """A pool definition is a unit; what is booked on it is not."""
    stage = Sandbox(shop, 'More bicycles')
    stage.req(f'{COMMERCE}/capacity/pools', {'resourceKey': 'bicycle', 'totalCapacity': 60, 'unit': 'bicycle'}, stage.owner)
    stage.req(f'{COMMERCE}/capacity/pools', {'resourceKey': 'trailer', 'totalCapacity': 5, 'unit': 'trailer'}, stage.owner)
    booked = sql(f"SELECT count(*) FROM capacity_allocations WHERE tenant='{shop.id}'")
    changes = stage.comparison()
    assert set(changes) == {'pool:bicycle', 'pool:trailer'}, changes.keys()
    assert changes['pool:bicycle']['before'] == {'resourceKey': 'bicycle', 'totalCapacity': 41, 'unit': 'bicycle'}, changes
    stage.release('pool:bicycle')
    assert set(stage.comparison()) == {'pool:trailer'}
    pools = {pool['resourceKey']: pool['totalCapacity'] for pool in shop.records('pools')['elements']}
    assert pools == {'bicycle': 60}, pools
    assert sql(f"SELECT count(*) FROM capacity_allocations WHERE tenant='{shop.id}'") == booked and int(booked)
    # The live shop changed meanwhile: the reviewer decides, nothing is overwritten.
    shop.post('/capacity/pools', {'resourceKey': 'trailer', 'totalCapacity': 9, 'unit': 'trailer'})
    assert stage.comparison()['pool:trailer']['conflict']
    stage.release('pool:trailer', expected=409)
    verify_pool_saved_during_release(shop)
    check('A capacity pool is released as a definition: bookings stay, a pool changed in the live shop is a conflict, and one saved during a release is not lost')


def until(activity):
    """Waits for a session of the database in this state."""
    for _ in range(300):
        if sql(f'SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND {activity}') != '0':
            return
        time.sleep(.02)
    raise AssertionError(activity)


def verify_release_while_indexing():
    """A release of several products and the worker that indexes them never wait for each other."""
    shop = Fleet(f'indexing-{SUFFIX}')
    first, second, third = sorted((shop.rental, shop.usage, shop.product('Helmet')))
    stage = Sandbox(shop, 'New names')
    everything = "SET rac.system='on';"
    sql(f"{everything} UPDATE products SET name=name||' new' WHERE tenant='{stage.id}' AND id IN ('{first}','{second}','{third}')")
    sql(f"""{everything} INSERT INTO embedding_jobs(tenant,kind,object_id,error_code,attempts,available_at)
        SELECT tenant,'product',id,'embedding_provider_unavailable',7,now()+interval '1 hour' FROM products WHERE tenant='{shop.id}'
        ON CONFLICT(tenant,kind,object_id) DO UPDATE SET error_code=EXCLUDED.error_code,attempts=7,lease=NULL,lease_until=NULL,available_at=EXCLUDED.available_at""")
    chosen = [{'key': key, 'digest': change['digest']} for key, change in stage.comparison().items()]
    assert len(chosen) == 3, chosen
    with ThreadPoolExecutor(2) as pool:
        # The release has written the first product and waits before the second when the worker reports on the third.
        held = pool.submit(sql, f"{everything} BEGIN; SELECT 1 FROM embedding_jobs WHERE tenant='{shop.id}' AND kind='product' AND object_id='{second}' FOR UPDATE; SELECT pg_sleep(4); COMMIT;")
        until("wait_event='PgSleep'")
        release = pool.submit(req, f'/api/environments/{stage.id}/release', {'approve': True, 'selections': chosen}, shop.owner)
        until("wait_event_type='Lock' AND query LIKE 'UPDATE products%'")
        sql(f"{everything} UPDATE embedding_jobs SET error_code='embedding_admission_busy' WHERE tenant='{shop.id}' AND kind='product' AND object_id='{third}'")
        assert not held.done(), 'the worker waited for the release'
        assert len(release.result()['published']) == 3
        held.result()
    for _ in range(100):
        shown = {error['code']: error['count'] for error in req('/api/knowledge/status', headers=shop.owner)['errors']}
        counted = json.loads(sql(f"{everything} SELECT coalesce(jsonb_object_agg(error_code,jobs),'{{}}') FROM (SELECT error_code,count(*) AS jobs FROM embedding_jobs WHERE tenant='{shop.id}' AND error_code IS NOT NULL GROUP BY 1) counted"))
        if shown == counted:
            break
        time.sleep(.05)
    else:
        raise AssertionError((shown, counted))
    check('A release of several products goes through while the indexing worker reports on one of them, and the error counts stay exact')


def verify_pool_saved_during_release(shop):
    """A pool that is saved in the live shop while a release runs is written after it and not lost."""
    stage = Sandbox(shop, 'Even more bicycles')
    for resource, total in (('bicycle', 70), ('cart', 7)):
        stage.req(f'{COMMERCE}/capacity/pools', {'resourceKey': resource, 'totalCapacity': total, 'unit': resource}, stage.owner)
    chosen = [{'key': key, 'digest': change['digest']} for key, change in stage.comparison().items() if key in ('pool:bicycle', 'pool:cart')]
    with ThreadPoolExecutor(4) as pool:
        # A row of the catalogue holds the release up after it has read the pools.
        held = pool.submit(sql, f"BEGIN; SELECT count(*) FROM (SELECT 1 FROM products WHERE tenant='{shop.id}' FOR UPDATE) held; SELECT pg_sleep(3); COMMIT;")
        until("wait_event='PgSleep'")
        release = pool.submit(req, f'/api/environments/{stage.id}/release', {'approve': True, 'selections': chosen}, shop.owner)
        until("wait_event_type='Lock'")
        saved = [pool.submit(shop.post, '/capacity/pools', {'resourceKey': resource, 'totalCapacity': total, 'unit': resource}) for resource, total in (('bicycle', 45), ('cart', 4))]
        assert set(release.result()['published']) == {'pool:bicycle', 'pool:cart'}
        for one in [held, *saved]:
            one.result()
    pools = {pool['resourceKey']: pool['totalCapacity'] for pool in shop.records('pools')['elements']}
    assert (pools['bicycle'], pools['cart']) == (45, 4), pools
    recorded = req('/api/releases', {}, shop.owner)
    assert recorded['written'] and verify(shop)['differences'] == []


def replaced_offers(shop):
    """How Studio lists the offers of the fleet model, by its version."""
    offers = req(f'{COMMERCE}/offers', headers=shop.owner)['offers']
    return {offer['id'].rpartition('@')[2]: offer['state'] for offer in offers if offer['modelId'] == MODEL}


def verify_earlier_sandbox(shop):
    """A sandbox made before models, offers and pools were units shows no change it did not make."""
    stage = Sandbox(shop, 'Made earlier')
    sql(f"""UPDATE shop_environments SET baseline=jsonb_build_object(
        'stage',(SELECT jsonb_object_agg(key,value) FROM jsonb_each(baseline->'stage') WHERE split_part(key,':',1) NOT IN ('model','offer','pool')),
        'live',(SELECT jsonb_object_agg(key,value) FROM jsonb_each(baseline->'live') WHERE split_part(key,':',1) NOT IN ('model','offer','pool')))
        WHERE tenant='{stage.id}'""")
    assert stage.comparison() == {}, stage.comparison().keys()
    shop.publish_fleet('3.0.0', 7, stage.owner)
    assert set(stage.comparison()) == {f'model:{MODEL}@3.0.0', f'offer:offer:{MODEL}@3.0.0'}
    stage.release()
    # Published is not sold: version 2 stays on sale until the settings name another.
    assert shop.sold() == ('2.0.0', 5)
    assert replaced_offers(shop) == {'1.0.0': 'replaced', '2.0.0': 'on_sale', '3.0.0': 'replaced'}, replaced_offers(shop)
    check('A sandbox made earlier shows only its own changes, and a released version is sold only when the settings name it')


def verify_waiting_order(shop):
    """An order that arrives while another version goes on sale waits and is decided by what is sold then."""
    switched = json.dumps([{'id': MODEL, 'version': '3.0.0'}])
    waiting = shop.cart('2.0.0')
    with ThreadPoolExecutor(1) as pool:
        switch = pool.submit(sql, f"""BEGIN; UPDATE commerce_settings SET revision=revision+1, data=jsonb_set(data,'{{activeBusinessModels}}','{switched}')
            WHERE tenant='{shop.id}'; SELECT pg_sleep(4); COMMIT;""")
        until("wait_event='PgSleep'")
        refused = shop.place(waiting, f'waiting-{SUFFIX}', 409)
        assert switch.done(), 'the order did not wait for the version going on sale'
        switch.result()
    assert told(refused) == REPLACED, refused
    shop.sell('3.0.0', 'switched')
    shop.activate_version('2.0.0')
    assert shop.sold() == ('2.0.0', 5)
    check('An order that arrives while another version goes on sale waits for it and is refused when its version was replaced')


def verify_order_during_recording(shop):
    """An order and a recording of the shop take the settings before the products, so neither stops the other."""
    waiting = shop.cart('2.0.0')
    with ThreadPoolExecutor(3) as pool:
        # A row of the catalogue holds the recording up after it has locked the settings.
        held = pool.submit(sql, f"BEGIN; SELECT count(*) FROM (SELECT 1 FROM products WHERE tenant='{shop.id}' FOR UPDATE) held; SELECT pg_sleep(3); COMMIT;")
        until("wait_event='PgSleep'")
        recorded = pool.submit(req, '/api/releases', {}, shop.owner)
        until("wait_event_type='Lock'")
        ordered = pool.submit(shop.place, waiting, f'recorded-{SUFFIX}')
        until("wait_event_type='Lock' AND query LIKE '%FROM commerce_settings%FOR SHARE%'")
        assert not held.done(), 'the order did not meet the recording'
        assert recorded.result()['id'] and ordered.result()
        held.result()
    check('An order that arrives while the shop is recorded waits for the recording, and both succeed')


def verify_sandbox_during_recording(shop):
    """A new sandbox takes the company data before the list of sandboxes, as a release and a recording do."""
    lock = lambda space: f"hashtextextended('{shop.id}',{space})"
    with ThreadPoolExecutor(2) as pool:
        held = pool.submit(sql, f"BEGIN; SELECT pg_advisory_xact_lock({lock(731)}); SELECT pg_sleep(2); COMMIT;")
        until("wait_event='PgSleep'")
        made = pool.submit(req, '/api/environments', {'name': 'Beside'}, shop.owner)
        until("wait_event_type='Lock' AND query LIKE '%pg_advisory_xact_lock%'")
        assert sql(f"SELECT pg_try_advisory_xact_lock({lock(16)})") == 't', 'a sandbox that waits for the company data keeps a release waiting'
        assert not held.done() and made.result()['id']
        held.result()
    check('A sandbox can be made while the shop is recorded or released')


def verify_rights(shop):
    """Reading and releasing the business model takes the rights of its native screens."""
    stage = Sandbox(shop, 'Rights')
    shop.publish_fleet('4.0.0', 8, stage.owner)
    save_flow(stage.owner, 'rental-3', 1)
    reader = shop.key('environments.read')
    seen = stage.comparison(reader)
    assert not any(key.startswith(('model:', 'offer:', 'pool:', 'settings')) for key in seen), seen.keys()
    newest = req('/api/releases', {}, shop.owner)['id']
    units = req(f'/api/releases/{newest}', headers=reader)['units']
    assert not any(unit['kind'] in ('model', 'offer', 'pool', 'settings') for unit in units), units
    req('/api/releases', {}, reader, 403)
    manager = shop.key('environments.read', 'environments.manage', 'settings.read')
    assert f'model:{MODEL}@4.0.0' in stage.comparison(manager)
    stage.release(f'model:{MODEL}@4.0.0', headers=manager, expected=403)
    many = [{'key': f'product:{number}', 'digest': '0' * 64} for number in range(req(f'/api/environments/{stage.id}/diff', headers=shop.owner)['limit'] + 1)]
    refused = told(req(f'/api/environments/{stage.id}/release', {'approve': True, 'selections': many}, shop.owner, 400))
    assert 'at most' in refused and str(len(many)) in refused, refused
    check('Models, offers and pools are read and released with the settings rights; a release above the limit is refused with the limit')


def main():
    shop, orders = open_shop()
    stage = prepare(shop)
    orders.append(verify_comparison(shop, stage))
    orders.append(verify_refusal(shop, stage))
    done = verify_release(shop, stage, orders)
    verify_manifest(shop, stage, done)
    verify_named_values(shop)
    verify_one_byte(shop)
    verify_pool(shop)
    verify_apps(shop)
    verify_app_of_model_on_sale()
    verify_agents()
    verify_names(verify_one_offer())
    verify_name_beside_a_version()
    verify_versions()
    verify_release_while_indexing()
    verify_earlier_sandbox(shop)
    verify_waiting_order(shop)
    verify_order_during_recording(shop)
    verify_sandbox_during_recording(shop)
    verify_rights(shop)
    req('/api/releases', {}, shop.owner)
    assert verify(shop)['manifests'] >= 7
    check('After every release and change of this run the script confirms the recorded shop')


if __name__ == '__main__':
    main()
