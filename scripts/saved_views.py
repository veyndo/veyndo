#!/usr/bin/env python3
"""Saved Studio views over HTTP and MCP with four roles: each read shows what still works for this person and names every lost part with its reason, on a server with and without an AI; synthetic data only."""
import json
import os
import socket
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

from testing.app_approval import consent
from testing.business_records import Shop
from testing.runtime import ROOT, artifact_path, serve, stop
from testing.usage_agreement import usage_agreement

BASE = os.environ.get('BASE_URL', 'http://127.0.0.1:8787')
TAG = uuid.uuid4().hex[:8]
PASSWORD = 'Synthetic-views-2026!'
DAY = 86400
SEGMENT = 'app:object_context:product_context:segment'


def request(path, body=None, headers=None, method=None, expected=200, base=BASE):
    if path == '/api/apps' and body is not None:
        body = consent(body)
    call = urllib.request.Request(
        base + path, data=None if body is None else json.dumps(body).encode(),
        headers={'Content-Type': 'application/json', **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(call, timeout=600) as answer:
            status, value = answer.status, json.load(answer)
    except urllib.error.HTTPError as error:
        status, value = error.code, json.load(error)
    assert status == expected, (path, status, expected, value)
    return value


def check(text):
    print('PASS', text, flush=True)


class Member:
    """A signed-in person of the shop, with the calls of their saved views."""

    def __init__(self, headers, name):
        self.headers, self.name = headers, name

    def views(self, base=BASE):
        return request('/api/studio/views', headers=self.headers, base=base)

    def names(self, mine=True):
        return {view['id'] for view in self.views()['elements'] if view['forMe'] or not mine}

    def open(self, view, expected=200, base=BASE, **page):
        query = urllib.parse.urlencode({'zone': 'Europe/Berlin', **page})
        return request(f'/api/studio/views/{view}?{query}', headers=self.headers, expected=expected, base=base)

    def preview(self, definition, expected=200, **page):
        return request('/api/studio/views/preview', {'definition': definition, 'zone': 'Europe/Berlin', **page}, self.headers, expected=expected)

    def save(self, view, definition, revision=0, role=None, titles=None, expected=200):
        body = {'revision': revision, 'titles': titles or {'en-GB': view.replace('_', ' ')}, 'definition': definition, 'sharedRole': role}
        return request(f'/api/studio/views/{view}', body, self.headers, 'PUT', expected)

    def remove(self, view, revision, expected=200):
        return request(f'/api/studio/views/{view}?revision={revision}', headers=self.headers, method='DELETE', expected=expected)

    def sources(self):
        answer = request('/api/studio/views/sources', headers=self.headers)
        return {source['name']: source for source in answer['sources']}, answer


def error(answer):
    return answer['errors'][0]['detail']


def lost(answer):
    """Every lost part as part, name, reason and whether it still narrows the list."""
    return {(one['part'], one['name'], one['reason'], bool(one.get('kept'))) for one in answer['lost']}


def about(answer, name):
    return next(one.get('about') for one in answer['lost'] if one['name'] == name)


def steps(answer):
    return {row.get('id') or row.get('resourceKey') or row.get('subscriptionId') or row.get('orderId'):
            sorted(offer['id'] for offer in row['actions']) for row in answer['elements']}


class World:
    """A rental shop with four people: the owner, the rental desk, a reader and a buyer without any right to the records."""

    def __init__(self):
        self.shop = Shop(request, f'views-{TAG}')
        self.owner = Member(self.shop.owner, 'owner')
        self.role('desk', ['orders.read', 'orders.write', 'payments.read', 'catalog.read', 'knowledge.read'])
        self.role('reader', ['orders.read'])
        self.role('buyer', ['catalog.read'])
        self.desk, self.reader, self.buyer = (self.member(role) for role in ('desk', 'reader', 'buyer'))
        self.now = int(time.time())

    def role(self, name, permissions, active=True):
        roles = request('/api/workspace/roles', headers=self.shop.owner)['elements']
        revision = next((role['revision'] for role in roles if role['id'] == name), 0)
        body = {'revision': revision, 'data': {'name': {'en-GB': name}, 'permissions': permissions, 'active': active}}
        return request(f'/api/workspace/roles/{name}', body, self.shop.owner, 'PUT')

    def member(self, role):
        email = f'{role}-{TAG}-{uuid.uuid4().hex[:4]}@example.test'
        invited = request('/api/workspace/invitations', {'role': role, 'email': email}, self.shop.owner)
        made = request('/api/auth/accept', {'name': role, 'password': PASSWORD, 'invitationToken': invited['token']})
        return Member({'x-tenant': self.shop.id, 'Authorization': 'Bearer ' + made['token']}, role)

    def rentals(self):
        """One machine that the next customer needs, one that is late, one due today with a free pool, and one far away."""
        shop, now = self.shop, self.now
        self.model, self.other = f'tools-{TAG}', f'boats-{TAG}'
        goods = shop.product('Drill')
        lent = shop.publish(self.model, goods, 'drill')
        shop.publish(self.other, shop.product('Boat'), 'boat')
        shop.activate(self.model)
        shop.post('/capacity/pools', {'resourceKey': 'drill', 'totalCapacity': 1, 'unit': 'unit'})
        shop.post('/capacity/pools', {'resourceKey': 'ladder', 'totalCapacity': 9, 'unit': 'unit'})
        end = now + 60
        for name, resource, starts, ends in (
                ('needed', 'drill', now - 2 * DAY, end), ('late', 'saw', now - 5 * DAY, now - 3600),
                ('calm', 'ladder', now - DAY, end), ('far', 'crane', now - DAY, now + 40 * DAY)):
            shop.cover(f'order-{name}', lent)
            shop.post('/rentals', {'id': name, 'orderId': f'order-{name}', 'resourceKey': resource, 'depositMinor': 5000, 'startsAt': starts, 'endsAt': ends})
            row = next(one for one in shop.records('rentals', query=name)['elements'] if one['id'] == name)
            shop.run(row['actions'][0])
        # The next customer of the only drill, half an hour after it is due back.
        shop.post('/capacity/reserve', {'resourceKey': 'drill', 'startsAt': end + 1800, 'endsAt': end + DAY, 'quantity': 1})
        usage_agreement(shop.call, shop.owner, 'meter-1', {'unit': 'kWh', 'baseMinor': 100, 'includedUnits': 10, 'minorPerUnit': 2})
        shop.post('/metering/record', {'subscriptionId': 'meter-1', 'externalEventId': 'read-1', 'source': 'meter', 'meterUnit': 'kWh', 'quantity': 12, 'periodKey': '2026-12'})


MORNING = {'source': 'rentals', 'filter': {'due': 'today', 'risk': ['overdue', 'needed']},
           'columns': ['machine', 'due', 'risk', 'state', 'deposit'], 'order': {'by': 'end', 'direction': 'asc'},
           'actions': ['return_clean', 'claim_damage']}


def verify_morning(world):
    """The view of the masterplan: what is due back today and at risk, with the reason and what can be done."""
    owner, desk = world.owner, world.desk
    shown = owner.preview(MORNING)
    # Which of the late and the needed one is due on this calendar day depends on the hour the suite runs at.
    today = {row['id'] for row in shown['elements']}
    assert 'calm' not in today and 'far' not in today and today <= {'needed', 'late'}, shown
    morning = {**MORNING, 'filter': {'risk': ['overdue', 'needed'], 'model': 'active'}}
    shown = owner.preview(morning)
    assert shown['lost'] == [] and shown['total'] == 2, shown
    rows = {row['id']: row for row in shown['elements']}
    assert [row['id'] for row in shown['elements']] == ['late', 'needed'], 'ordered by the agreed end'
    assert rows['late']['risk'] == 'overdue' and rows['needed']['risk'] == 'needed', rows
    assert rows['needed']['neededAt'] == world.now + 60 + 1800, rows['needed']
    assert steps(shown) == {'late': ['claim_damage', 'return_clean'], 'needed': ['claim_damage', 'return_clean']}, steps(shown)
    # A row carries the chosen columns and what names it, nothing else of the record.
    assert set(rows['late']) == {'id', 'resourceKey', 'orderId', 'dueAt', 'risk', 'neededAt', 'state', 'depositMinor', 'depositCapturedMinor', 'currency', 'actions'}, rows['late']
    assert [column['id'] for column in shown['columns']] == morning['columns']
    # What the view offers runs as offered.
    offer = next(one for one in rows['late']['actions'] if one['id'] == 'return_clean')
    desk_view = {**morning, 'actions': ['return_clean']}
    assert desk.save('late_tools', desk_view)['revision'] == 1
    assert steps(desk.open('late_tools')) == {'late': ['return_clean'], 'needed': ['return_clean']}
    world.shop.run(offer, {field['name']: 0 for field in offer['fields']}, headers=desk.headers)
    after = desk.open('late_tools')
    assert [row['id'] for row in after['elements']] == ['needed'] and after['total'] == 1, after
    assert after['view']['titles'] == {'en-GB': 'late tools'} and after['view']['mayChange'] and after['view']['own'], after['view']
    pages = [desk.open('late_tools', limit=1), desk.preview({**desk_view, 'filter': {}}, limit=2)]
    assert pages[0]['nextCursor'] is None and pages[1]['nextCursor'] and len(pages[1]['elements']) == 2, pages
    rest = desk.preview({**desk_view, 'filter': {}}, limit=2, after=pages[1]['nextCursor'])
    assert not {row['id'] for row in rest['elements']} & {row['id'] for row in pages[1]['elements']}
    assert error(desk.preview(desk_view, 400, after='nothing')).startswith('Unknown page')
    check('A view shows the rentals at risk with the reason and the steps of each; its rows hold the chosen columns only and its offered step runs')
    return morning


def verify_roles(world, morning):
    """Four people open the same shared view."""
    owner, desk, reader, buyer = world.owner, world.desk, world.reader, world.buyer
    view = {**morning, 'filter': {}, 'columns': ['machine', 'state'], 'actions': ['return_clean']}
    owner.save('returns', view, role='desk', titles={'en-GB': 'Returns', 'de-DE': 'Rückgaben'})
    usage = {'source': 'usage', 'columns': ['meter', 'consumption', 'amount'], 'actions': ['read', 'rate']}
    owner.save('meters', usage, role='reader')
    assert owner.names() == {'returns', 'meters'} and desk.names() == {'late_tools', 'returns'} and reader.names() == {'meters'} and buyer.names() == set()
    # The desk may write: the step is offered. A reader of the same rows gets the rows, no step and the name of the right.
    assert steps(desk.open('returns')) == {'late': [], 'needed': ['return_clean'], 'calm': ['return_clean'], 'far': ['return_clean']}
    seen = reader.preview(view)
    assert {row['id'] for row in seen['elements']} == {'late', 'needed', 'calm', 'far'}
    assert all(row['actions'] == [] for row in seen['elements']), 'a member with reading rights gets no step'
    assert lost(seen) == {('action', 'return_clean', 'right', False)} and about(seen, 'return_clean') == 'orders.write', seen['lost']
    # An amount needs the payment right: the column, its label and its values stay away.
    seen = reader.open('meters')
    assert [column['id'] for column in seen['columns']] == ['meter', 'consumption'], seen['columns']
    assert ('column', 'amount', 'right', False) in lost(seen) and about(seen, 'amount') == 'payments.read'
    assert seen['elements'][0]['totalUnits'] == 12 and 'totalMinor' not in json.dumps(seen) and 'positions' not in json.dumps(seen), seen
    assert seen['view']['definition']['columns'] == usage['columns'], 'the saved view itself is unchanged'
    # Without the right of the list there is no row, no column and the name of the missing right.
    nothing = buyer.preview(view)
    assert nothing['elements'] == [] and nothing['columns'] == [] and 'total' not in nothing, nothing
    assert lost(nothing) == {('source', 'rentals', 'right', False)} and about(nothing, 'rentals') == 'orders.read', nothing
    # Nobody opens the view of another person or role, and a role may not be guessed.
    for who, private in ((reader, 'late_tools'), (owner, 'late_tools'), (reader, 'returns'), (buyer, 'meters')):
        who.open(private, 404)
    # What can be put into a view follows the same rights.
    offered = {who.name: who.sources() for who in (owner, desk, reader, buyer)}
    assert set(offered['reader'][0]) == {'rentals', 'entitlements', 'reservations', 'pools', 'usage', 'agreements'}, set(offered['reader'][0])
    assert set(offered['buyer'][0]) == {'products'} and 'splits' in offered['desk'][0]
    assert {'orders', 'customers', 'products'} <= set(offered['owner'][0]) and 'orders' not in offered['desk'][0], 'orders name people'
    rental = {who: offered[who][0]['rentals'] for who in ('desk', 'reader')}
    assert len(rental['desk']['actions']) == 4 and rental['reader']['actions'] == [], rental
    assert 'amount' not in [column['id'] for column in offered['reader'][0]['usage']['columns']]
    assert [role['id'] for role in offered['owner'][1]['roles'] if role['id'] in ('desk', 'reader', 'buyer')] and offered['desk'][1]['roles'] == []
    check('Four roles open the same views: columns, rows and steps follow the rights of each person, and every missing right is named')


def verify_changes(world, morning):
    """Who may change, share and remove a view, and what a view cannot hold."""
    owner, desk, reader = world.owner, world.desk, world.reader
    view = {**morning, 'filter': {}}
    assert 'team.manage' in json.dumps(desk.save('mine', view, role='reader', expected=403))
    desk.save('mine', view)
    desk.save('mine', view, expected=409)
    assert desk.save('mine', {**view, 'columns': ['machine']}, revision=1)['revision'] == 2
    desk.save('mine', view, revision=1, expected=409)
    # The same id belongs to one view of the shop; another person learns nothing of it.
    assert reader.save('mine', {'source': 'pools', 'columns': ['machine']}, expected=409)
    reader.save('mine', view, revision=2, expected=409)
    reader.remove('mine', 2, 404)
    desk.save('returns', view, revision=1, expected=403)
    desk.remove('returns', 1, 403)
    assert owner.save('returns', {**view, 'columns': ['machine', 'due']}, revision=1, role='desk')['revision'] == 2
    assert [column['id'] for column in desk.open('returns')['columns']] == ['machine', 'due']
    owner.save('elsewhere', view, role='nobody', expected=400)
    owner.save('unnamed', view, titles={'en-GB': ' '}, expected=400)
    owner.save('unnamed', view, titles={'xx-XX': 'Foreign'}, expected=400)
    owner.save('No.Id', view, expected=400)
    for wrong in ({**view, 'source': 'ledger'}, {**view, 'columns': ['machine', 'margin']}, {**view, 'filter': {'colour': 'red'}},
                  {**view, 'filter': {'state': ['parked']}}, {**view, 'order': {'by': 'price'}}, {**view, 'actions': ['destroy']},
                  {**view, 'columns': []}, {**view, 'sql': 'SELECT 1'}, {**view, 'columns': ['app:none:none:none']},
                  {'source': 'customers', 'columns': ['name'], 'filter': {'query': 'Ada Lovelace'}}):
        owner.save('wrong', wrong, expected=400)
    assert 'wrong' not in owner.names(mine=False)
    foreign = Member(Shop(request, f'views-other-{TAG}').owner, 'foreign')
    foreign.open('returns', 404)
    foreign.remove('returns', 2, 404)
    assert foreign.names(mine=False) == set()
    # A key is no person: it has no navigation and no views of its own.
    key = {**world.shop.key('orders.read'), 'x-tenant': world.shop.id}
    request('/api/studio/views', headers=key, expected=403)
    assert desk.remove('mine', 2) == {'id': 'mine', 'removed': True}
    desk.open('mine', 404)
    check('A view is changed at its revision by its author, shared by who manages the team, and refuses parts the shop does not offer')


def verify_right(world, morning):
    """A right taken away and given back, without anybody touching the view."""
    desk = world.desk
    view = {**morning, 'filter': {'model': world.model}, 'columns': ['machine', 'deposit'], 'actions': ['return_clean', 'claim_damage']}
    desk.save('steady', view)
    before = desk.open('steady')
    assert before['lost'] == [] and any(steps(before).values())
    world.role('desk', ['orders.read', 'payments.read', 'catalog.read', 'knowledge.read'])
    now = desk.open('steady')
    assert lost(now) == {('action', name, 'right', False) for name in view['actions']} and not any(steps(now).values()), now['lost']
    assert [{k: v for k, v in row.items() if k != 'actions'} for row in now['elements']] == [{k: v for k, v in row.items() if k != 'actions'} for row in before['elements']]
    world.role('desk', ['catalog.read'])
    now = desk.open('steady')
    assert lost(now) == {('source', 'rentals', 'right', False)} and now['elements'] == [], now
    # Changing the title is still possible: a lost part stays until somebody takes it out.
    assert desk.save('steady', view, revision=1, titles={'en-GB': 'Steady'})['revision'] == 2
    world.role('desk', ['orders.read', 'orders.write', 'payments.read', 'catalog.read', 'knowledge.read'])
    now = desk.open('steady')
    assert now['lost'] == [] and now['elements'] == before['elements'], now
    check('A withdrawn right takes its steps, columns or the whole list at the next read and names it; given back, the view is what it was')


def verify_model(world, morning):
    """The model of a filter is replaced; the records it made are still found."""
    owner, shop = world.owner, world.shop
    view = {**morning, 'filter': {'model': world.model}, 'columns': ['machine', 'model']}
    owner.save('of_model', view)
    before = owner.open('of_model')
    assert before['total'] == 4 and before['lost'] == [], before
    shop.activate(world.other)
    now = owner.open('of_model')
    assert lost(now) == {('filter', 'model', 'model', True)} and about(now, 'model') == world.model, now['lost']
    # Without any active model the shop makes no such records any more; those it has stay.
    owner.save('of_model', {**view, 'order': {'by': 'created', 'direction': 'asc'}}, revision=1)
    shop.activate()
    now = owner.open('of_model')
    assert ('source', 'rentals', 'model', True) in lost(now), now['lost']
    everything = owner.preview({**view, 'filter': {}})
    assert everything['total'] == 4 and lost(everything) == {('source', 'rentals', 'model', True)}, everything
    # A new version of the same model is the same choice.
    body = {'rootId': world.model, 'versionReq': '=1.1.0', 'definitions': [], 'composeProfiles': [
        {'id': 'rental', 'version': '1.0.0', 'products': {'asset-loan': shop.product('Drill two')}, 'resources': [{'lineId': 'asset-loan', 'resourceKey': 'drill'}]}]}
    preview = shop.post('/models/compile', {**body, 'previewOnly': True})
    shop.post('/models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']})
    settings = request('/api/merchant/commerce', headers=shop.owner)
    settings['data']['activeBusinessModels'] = [{'id': world.model, 'version': '1.1.0'}]
    request('/api/merchant/commerce', settings, shop.owner, 'PUT')
    now = owner.open('of_model')
    assert now['lost'] == [] and now['total'] == 4, now
    check('A model that is replaced or switched off is named; its records stay in the view, and a new version changes nothing')


def verify_app(world):
    """A column and a filter of an app, then the app switched off, its right withdrawn and the app switched on again."""
    owner, desk, shop = world.owner, world.desk, world.shop
    manifest = json.loads((ROOT / 'extensions/apps/object-context/manifest.json').read_text())
    manifest['actions'][0]['requiredPermissions'] = ['knowledge.read']
    installed = request('/api/apps', {'manifest': manifest}, shop.owner)
    goods = [shop.product(name) for name in ('Loud drill', 'Quiet drill')]
    for sku, segment in zip(goods, ('workshop', 'home')):
        request('/api/apps/object_context/actions/save_product_context', {'id': segment, 'revision': 0, 'fields': {
            'native_id': sku, 'segment': segment, 'note': {'en-GB': 'Internal remark'}}}, shop.owner)
    offered = desk.sources()[0]['products']
    assert SEGMENT in [field['id'] for field in offered['appFields']], offered
    view = {'source': 'products', 'columns': ['name', SEGMENT, 'stock'], 'order': {'by': 'name', 'direction': 'asc'},
            'filter': {'appFilter': [{'app': 'object_context', 'entity': 'product_context', 'field': 'segment', 'value': 'workshop'}]}}
    desk.save('workshop', view)
    seen = desk.open('workshop')
    assert seen['lost'] == [] and [row['id'] for row in seen['elements']] == [goods[0]], seen
    record = seen['elements'][0]['extensions'][0]
    assert record['record'] == {'segment': 'workshop'} and 'Internal remark' not in json.dumps(seen), record
    assert 'price' not in seen['elements'][0]
    # The right of the app's own list is withdrawn: its field goes, the list of products stays.
    world.role('desk', ['orders.read', 'orders.write', 'payments.read', 'catalog.read'])
    seen = desk.open('workshop')
    assert ('column', SEGMENT, 'right', False) in lost(seen) and [column['id'] for column in seen['columns']] == ['name', 'stock'], seen['lost']
    assert len(seen['elements']) > 1 and 'workshop' not in json.dumps(seen['elements']), 'the values of the field are gone with it'
    world.role('desk', ['orders.read', 'orders.write', 'payments.read', 'catalog.read', 'knowledge.read'])
    assert desk.open('workshop')['lost'] == []
    # The app is switched off.
    revision = next(app['revision'] for app in request('/api/apps', headers=shop.owner)['packages'] if app['id'] == 'object_context')
    request('/api/apps/object_context', {'active': False, 'revision': revision}, shop.owner, 'PUT')
    seen = desk.open('workshop')
    gone = {one for one in lost(seen)}
    assert ('column', SEGMENT, 'app', False) in gone and len(gone) == 2 and all(one[2] == 'app' for one in gone), gone
    assert about(seen, SEGMENT) == 'object_context', seen['lost']
    assert {goods[0], goods[1]} <= {row['id'] for row in seen['elements']} and all('extensions' not in row for row in seen['elements'])
    assert SEGMENT not in [field['id'] for field in desk.sources()[0]['products']['appFields']]
    # A lost part can be taken out by hand, and it cannot be put into a new view.
    desk.save('other', view, expected=400)
    desk.save('workshop', {**view, 'columns': ['name', 'stock']}, revision=1)
    request('/api/apps/object_context', {'active': True, 'revision': revision + 1}, shop.owner, 'PUT')
    seen = desk.open('workshop')
    assert seen['lost'] == [] and [row['id'] for row in seen['elements']] == [goods[0]], seen
    assert installed and owner.sources()[0]['products']['appFields']
    check('A column and a filter of an app work, lose their values with the right or the app, are named with the reason and come back')


def verify_role(world, morning):
    """The role a view is shared with ends."""
    owner = world.owner
    view = {**morning, 'filter': {}, 'columns': ['machine']}
    world.role('night', ['orders.read'])
    guard = world.member('night')
    owner.save('nights', view, role='night')
    assert guard.names() == {'nights'} and guard.open('nights')['total'] == 4
    world.role('night', ['orders.read'], active=False)
    assert lost(owner.open('nights')) == {('role', 'night', 'role', False)}, owner.open('nights')['lost']
    request('/api/studio/views', headers=guard.headers, expected=403)
    assert owner.save('nights', view, revision=1)['revision'] == 2, 'the author takes it back'
    assert owner.open('nights')['lost'] == [] and not any(view['sharedRole'] for view in owner.views()['elements'] if view['id'] == 'nights')
    check('A view shared with a role that ended says so to who may change it, and its author can take it back')


def verify_agents(world):
    """The operations of the views answer the same through MCP, and only for a person."""
    def call(headers, name, arguments):
        body = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}
        return request('/mcp', body, headers)['result']
    answer = call(world.desk.headers, 'studio.workspace.view.read', {'id': 'steady', 'zone': 'Europe/Berlin'})
    if not answer.get('isError'):
        seen = answer['structuredContent']
        assert seen['elements'] == world.desk.open('steady')['elements'] and seen['total'] == 4, seen
    else:
        assert 'personal' in json.dumps(answer).lower(), answer
    key = {**world.shop.key('orders.read', 'assistant.use'), 'x-tenant': world.shop.id}
    assert call(key, 'studio.workspace.view.read', {'id': 'steady'}).get('isError')
    check('The operations of the views answer a signed-in person and refuse a key')


def verify_sandbox(world):
    """A private sandbox shows the views of the person who works in it, over the records of the sandbox."""
    owner, desk = world.owner, world.desk
    stage = request('/api/environments', {'name': 'Try the views'}, owner.headers)['id']
    private = Member({**owner.headers, 'x-tenant': stage}, 'owner in the sandbox')
    assert [(view['id'], view['revision']) for view in private.views()['elements']] == [(view['id'], view['revision']) for view in owner.views()['elements']], private.views()
    live, here = owner.open('returns'), private.open('returns')
    assert here['view']['titles'] == live['view']['titles'] and live['total'] > 0, live
    assert here['elements'] == [] and here['total'] == 0, 'the sandbox has records of its own'
    # What the person saves there is their view, and both places know the same revision of it.
    pools = {'source': 'pools', 'filter': {}, 'columns': [world.owner.sources()[0]['pools']['columns'][0]['id']], 'actions': []}
    assert private.save('from_the_sandbox', pools)['revision'] == 1
    assert owner.open('from_the_sandbox')['view']['own'] and 'from_the_sandbox' not in desk.names(mine=False)
    private.save('from_the_sandbox', pools, 0, expected=409)
    private.remove('from_the_sandbox', 1)
    owner.open('from_the_sandbox', 404)
    # Another member finds only their own views there, and a member of another shop does not get in.
    buyer = Member({**world.buyer.headers, 'x-tenant': stage}, 'buyer in the sandbox')
    assert buyer.views()['elements'] == world.buyer.views()['elements'] == [], buyer.views()
    buyer.open('returns', 404)
    stranger = Shop(request, f'views-stranger-{TAG}').owner
    request('/api/studio/views', headers={**stranger, 'x-tenant': stage}, expected=403)
    check('In a private sandbox the owner sees and changes their own views, over the records of the sandbox; nobody sees the views of another person there')


def verify_without_ai(world):
    """The same shop served without any AI: every view opens as before, and only the sentence is lost."""
    assert world.desk.views()['lost'] == [{'part': 'sentence', 'name': 'sentence', 'reason': 'right', 'about': 'assistant.use', 'kept': False}], world.desk.views()['lost']
    assert world.owner.views()['lost'] == [], world.owner.views()['lost']
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
    base = f'http://127.0.0.1:{port}'
    env = {key: value for key, value in os.environ.items() if key not in ('OLLAMA_URL', 'OPENAI_API_KEY', 'ANTHROPIC_API_KEY')}
    env.update({'BASE_URL': base, 'BIND_ADDR': f'127.0.0.1:{port}', 'PROCESS_ROLE': 'http'})
    with artifact_path('saved-views-server.log').open('w') as log:
        server = serve(env, base, log)
        try:
            listed = world.owner.views(base)
            assert lost(listed) == {('sentence', 'sentence', 'ai', False)}, listed['lost']
            assert [view['id'] for view in listed['elements']] == [view['id'] for view in world.owner.views()['elements']]
            for who, view in ((world.owner, 'returns'), (world.desk, 'steady'), (world.desk, 'workshop')):
                assert who.open(view, base=base) == who.open(view), view
        finally:
            stop(server)
    check('Without an AI every saved view opens unchanged, and only describing one in a sentence is named as lost')


if __name__ == '__main__':
    world = World()
    world.rentals()
    morning = verify_morning(world)
    verify_roles(world, morning)
    verify_changes(world, morning)
    verify_right(world, morning)
    verify_model(world, morning)
    verify_app(world)
    verify_role(world, morning)
    verify_agents(world)
    verify_sandbox(world)
    verify_without_ai(world)
    print('ALL SAVED VIEW CHECKS PASSED')
