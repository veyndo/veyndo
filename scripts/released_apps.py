#!/usr/bin/env python3
"""An app that arrives by a release works like one that was installed: its contract comes along, so its ports answer, its tools keep what they state about themselves,
and a version goes back with the contract it had. Apps that need each other are judged by what the release leaves. HTTP and PostgreSQL; synthetic data only."""
import json
import uuid

from business_release import req, sql, verify
from release_merge import Merging, waiting
from release_take_back import look, states, take, units
from testing.app_approval import consent
from testing.business_records import Shop

SUFFIX = uuid.uuid4().hex[:6]
# The reader sorts before the app it needs, so no order of names helps a release.
NOTES, READER, PORT = f'zz_notes_{SUFFIX}', f'aa_reader_{SUFFIX}', 'workshop.notes'
FIELDS = [{'name': 'title', 'kind': 'string', 'required': False, 'indexed': False}]
LIST = {'name': 'entries', 'description': 'Read the notes', 'handler': 'list', 'entity': 'notes', 'public': False,
        'inputSchema': {'type': 'object', 'properties': {}, 'additionalProperties': False}, 'outputSchema': {'type': 'object'}}
SAVE = {'name': 'save_note', 'description': 'Write a note', 'handler': 'save', 'entity': 'notes', 'public': False, 'inputSchema': {
    'type': 'object', 'properties': {'id': {'type': 'string'}, 'revision': {'type': 'integer'}, 'fields': {'type': 'object'}}, 'required': ['id', 'fields'], 'additionalProperties': False}}
KEEPS = {'save_note': {'reversibility': {'kind': 'reversible'}, 'risk': 'low'}}


def check(text):
    print('PASS', text, flush=True)


def package(app, version, permissions=(), **contract):
    """An app with one entity and the contract it is installed with."""
    manifest = {'id': app, 'version': version, 'coreApi': '1', 'runtime': 'declarative', 'name': dict.fromkeys(('en', 'de', 'fr', 'es'), app),
                'permissions': ['data.read', 'data.write', *permissions], 'entities': [{'name': 'notes', 'fields': FIELDS, 'publicRead': False}],
                'slots': [], 'actions': [LIST, SAVE], 'events': []}
    return {'manifest': manifest, 'contract': {'app': app, 'version': version, 'tools': KEEPS, **contract}}


def notes(version):
    """The app that answers the port, in the version of the app."""
    port = {'name': PORT, 'version': version, 'action': 'entries', 'inputSchema': LIST['inputSchema'], 'outputSchema': LIST['outputSchema']}
    return package(NOTES, version, provides=[port])


def reader(version):
    return package(READER, version, consumes=[{'name': PORT, 'version': f'^{version}'}])


def install(headers, *packages):
    for one in packages:
        req('/api/apps', consent(one), headers)


def switch(headers, app, active):
    known = next(one for one in req('/api/apps', headers=headers)['packages'] if one['id'] == app)
    req(f'/api/apps/{app}', {'active': active, 'revision': known['revision']}, headers, method='PUT')


def answered(headers):
    """Who answers the port and in which version."""
    reply = req(f'/api/apps/{READER}/ports/{PORT}', {}, headers)
    return reply['provider'], reply['version'], [row['title'] for row in reply['result']['elements']]


def works(headers):
    """Everything a shop knows about the two apps from their contracts."""
    listed = req('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}, headers)['result']['tools']
    tools = {tool['name']: tool for tool in listed if tool['name'].split('.')[1:2] in ([NOTES], [READER])}
    assert len(tools) == 4 and all(tool['declared'] for name, tool in tools.items() if name.endswith('save_note')), tools
    declared = {app: req(f'/api/apps/{app}/sandbox', headers=headers)['declared'] for app in (NOTES, READER)}
    capabilities = {app: req(f'/api/apps/{app}/capability-contracts', headers=headers) for app in (NOTES, READER)}
    return json.loads(json.dumps([tools, declared, capabilities]))


def refused(answer):
    [error] = answer['errors']
    return error['pointer'], error['detail']


def verify_first_release(shop, installed):
    """Two new apps arrive together. The one that needs the other cannot come alone."""
    install(installed.owner, notes('1.0.0'), reader('1.0.0'))
    stage = Merging(shop, 'Notes')
    install(stage.owner, notes('1.0.0'), reader('1.0.0'))
    req(f'/api/apps/{NOTES}/actions/save_note', {'id': 'first', 'fields': {'title': 'Oil the hinges'}}, stage.owner)
    assert answered(stage.owner) == (NOTES, '1.0.0', ['Oil the hinges'])
    before = units(shop)
    pointer, detail = refused(stage.onto(f'app:{READER}', expected=409))
    assert pointer == '/contract/consumes' and PORT in detail and units(shop) == before, (pointer, detail)
    stage.onto()
    assert answered(shop.owner) == (NOTES, '1.0.0', ['Oil the hinges'])
    assert works(shop.owner) == works(installed.owner)
    stored = f"SELECT jsonb_object_agg(id,contract) FROM app_packages WHERE id IN ('{NOTES}','{READER}') AND tenant="
    assert json.loads(sql(f"{stored}'{shop.id}'")) == json.loads(sql(f"{stored}'{installed.id}'"))
    verify(shop)
    check('Two apps arrive by one release and work like installed ones: the port answers, the tools state the same and the capabilities are the same; the one that needs the other is refused alone')


def verify_new_sandbox(shop):
    """A sandbox has the ports of its shop, and a change of the switch alone is released with the contract."""
    stage = Merging(shop, 'Notes again')
    assert answered(stage.owner)[:2] == (NOTES, '1.0.0') and stage.comparison() == {}, stage.comparison()
    for app in (READER, NOTES):
        switch(stage.owner, app, False)
    pointer, detail = refused(stage.onto(f'app:{NOTES}', expected=409))
    assert pointer == '/contract/provides' and READER in detail and answered(shop.owner)[1] == '1.0.0', (pointer, detail)
    stage.onto()
    assert not any(one['active'] for one in req('/api/apps', headers=shop.owner)['packages'] if one['id'] in (NOTES, READER))
    for app in (NOTES, READER):
        switch(stage.owner, app, True)
    stage.onto()
    assert answered(shop.owner) == (NOTES, '1.0.0', ['Oil the hinges'])
    verify(shop)
    check('A new sandbox has the ports of its shop; switched off and on by a release, both apps keep their contracts, and one another app needs does not go alone')
    return stage


def verify_next_version(shop, stage):
    """Both apps go to a version that no longer fits the other one of today, in one release, and back in one step."""
    switch(stage.owner, READER, False)
    install(stage.owner, notes('2.0.0'), reader('2.0.0'))
    for app in (READER, NOTES):
        assert PORT in refused(stage.onto(f'app:{app}', expected=409))[1]
    before = units(shop)
    release = stage.onto()['id']
    assert answered(shop.owner) == (NOTES, '2.0.0', ['Oil the hinges'])
    review = look(shop, release)
    assert states(review) == {'back': {f'app:{NOTES}', f'app:{READER}'}} and 'blocked' not in review, review
    taken = take(shop, release)['id']
    assert answered(shop.owner) == (NOTES, '1.0.0', ['Oil the hinges']) and units(shop) == before
    verify(shop, '--take-back', taken)
    take(shop, taken)
    assert answered(shop.owner)[:2] == (NOTES, '2.0.0')
    verify(shop)
    check('Two apps that change together are judged by what the release leaves; taking it back brings both versions back with the contracts they had')


def verify_unknown_contract(shop):
    """The live shop states a contract for a version a sandbox has had without one. The switch the sandbox changed is released and the contract stays."""
    late = package(f'late_{SUFFIX}', '1.0.0')
    app = late['manifest']['id']
    key, stored = f'app:{app}', f"SELECT active,contract FROM app_packages WHERE id='{app}' AND tenant='{shop.id}'"
    install(shop.owner, {'manifest': late['manifest']})
    stage = Merging(shop, 'Before the contract')
    install(shop.owner, late)
    assert stage.comparison() == {}, stage.comparison()
    contract = json.loads(sql(stored).split('|')[1])
    assert set(contract['tools']) == set(KEEPS), contract
    switch(stage.owner, app, False)
    # Both shops changed the app since, so a person says which one stands.
    assert set(waiting(stage.onto(key, expected=409))) == {(key, '')}
    release = stage.onto(key, decisions={key: {'': 'ai'}})['id']
    active, after = sql(stored).split('|')
    assert active == 'f' and json.loads(after) == contract, (active, after)
    verify(shop)
    take(shop, release)
    active, after = sql(stored).split('|')
    assert active == 't' and json.loads(after) == contract, (active, after)
    verify(shop)
    check('An app keeps the contract its version was published with when a sandbox that knows of none releases it, and on the way back')


def verify_rights(shop):
    """A contract grants nothing: who releases an app needs the rights it uses, as for its installation."""
    stage = Merging(shop, 'Notes about orders')
    app = package(f'orders_{SUFFIX}', '1.0.0', ['orders.read'])
    install(stage.owner, app)
    helper = shop.key('environments.read', 'environments.manage', 'apps.read', 'apps.manage')
    key = f"app:{app['manifest']['id']}"
    answer = stage.onto(key, expected=403, headers=helper)
    assert answer['errors'][0]['scope'] == 'orders.read' and key not in units(shop), answer
    stage.onto(key, headers=shop.key('environments.read', 'environments.manage', 'apps.read', 'apps.manage', 'orders.read'))
    assert key in units(shop)
    check('Whoever releases an app needs every right it uses, with or without a contract')


def main():
    shop, installed = Shop(req, f'released-{SUFFIX}'), Shop(req, f'installed-{SUFFIX}')
    verify_first_release(shop, installed)
    stage = verify_new_sandbox(shop)
    verify_next_version(shop, stage)
    verify_unknown_contract(shop)
    verify_rights(shop)
    print('PASS released apps')


if __name__ == '__main__':
    main()
