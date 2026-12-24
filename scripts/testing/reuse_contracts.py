"""The contract of an app one shop offers and another one takes over: read field by field, approved by its digest, and never exchanged under one version."""
import copy

from testing.app_approval import consent
from testing.reuse_shops import BASE, Shop, decided

APP, PORT = 'note_desk', 'reuse.notes'
KEPT = {'type': 'object', 'additionalProperties': False, 'properties': {'id': {'type': 'string'}, 'fields': {'type': 'object'}}, 'required': ['id', 'fields']}


def app():
    """An app a person wrote in App Studio: notes and one action that writes them."""
    texts = {'de-DE': 'Notizen am Tisch', 'en-GB': 'Notes at the desk', 'es-ES': 'Notas en la mesa'}
    field = {'name': 'title', 'kind': 'string', 'required': True, 'label': texts}
    return {'id': APP, 'version': '1.0.0', 'coreApi': '1', 'runtime': 'declarative', 'license': 'MIT', 'name': texts, 'permissions': ['data.read', 'data.write'],
            'entities': [{'name': 'notes', 'label': texts, 'fields': [field]}],
            'actions': [{'name': 'save', 'handler': 'save', 'entity': 'notes', 'description': 'Save a note', 'public': False,
                         'inputSchema': KEPT, 'outputSchema': {'type': 'object'}}]}


def contract(version='1.0.0'):
    """An agent saves a note without asking, and other apps call it under the name of its port, as a shop keeps it."""
    port = {'name': PORT, 'version': '1.0.0', 'action': 'save', 'inputSchema': KEPT, 'outputSchema': {'type': 'object'}}
    facts = {'reversibility': {'kind': 'reversible'}, 'risk': 'low', 'effects': [], 'data': {'entities': [], 'money': False, 'stock': False, 'pii': False}}
    return {'app': APP, 'version': version, 'tools': {'save': facts}, 'provides': [port]}


def held(shop, tenant):
    return shop.server.sql(f"SELECT coalesce(contract->>'version','none') FROM app_packages WHERE tenant='{tenant}' AND id='{APP}'")


def tool(shop):
    listed = shop.call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'})['result']['tools']
    return next(one for one in listed if one['name'] == f'app.{APP}.save')


def staged(shop, build, expected=200, **approved):
    return shop.call(f"/api/developer/builds/{build['id']}/stage", {'approve': True, 'digest': build['digest'], **approved}, expected)


def contract_story(north, server, passed):
    """Offered without a contract, then with one: each offer brings what its owner looked at."""
    built = north.imported(app())
    north.reviewed(built)
    first = north.share('app', built['id'], '1.0.0')
    assert first['digest'] == built['digest'], first
    north.release(built)
    # The shop publishes the contract of this version with the installation, as for any package.
    north.call('/api/apps', consent({'manifest': built['manifest'], 'contract': contract()}))
    assert held(north, north.id) == '1.0.0'

    early = Shop(server, 'early', 'en-GB')
    taken = early.take(first['id'], first['digest'])['taken']
    plain = early.build(taken['targetId'])
    assert plain['contract'] is None and plain['contractDigest'] is None, plain
    staged(early, plain)
    assert held(early, early.environment) == 'none'

    decisions = decided(north.preview('app', built['id'], '1.0.0')['offer'])
    seen = north.preview('app', built['id'], '1.0.0', decisions=decisions)['offer']
    both = north.offer('app', built['id'], '1.0.0', seen['offerDigest'], decisions=decisions, expected=409)
    assert 'withdraw that offer first' in both['detail'], both
    north.call(f"{BASE}/{first['id']}/withdraw", {'approve': True})
    shown = {field['pointer']: field['value'] for field in seen['leaving'] if field['pointer'].startswith('/contract')}
    assert shown['/contract/tools/save/risk'] == 'low' and shown['/contract/provides/0/name'] == PORT, shown
    assert seen['digest'] != built['digest'], 'The digest of the offer says nothing about the contract'
    offer = north.offer('app', built['id'], '1.0.0', seen['offerDigest'], decisions=decisions)

    late = Shop(server, 'later', 'en-GB')
    detail = late.call(f"{BASE}/{offer['id']}")
    assert detail['document']['contract'] == contract(), detail['document']
    assert late.take(offer['id'], first['digest'], expected=409)['detail'].startswith('Read the offer again')
    taken = late.take(offer['id'], offer['digest'])['taken']
    mine = late.build(taken['targetId'])
    assert (mine['digest'], mine['manifest'], mine['contract']) == (built['digest'], built['manifest'], contract()), mine
    for wrong in ({}, {'contractDigest': None}, {'contractDigest': mine['digest']}):
        refused = staged(late, mine, 409, **wrong)
        assert refused['pointer'] == '/contractDigest', refused
    assert held(late, late.environment) == '', 'A version arrived whose contract nobody approved'
    staged(late, mine, contractDigest=mine['contractDigest'])
    assert held(late, late.environment) == '1.0.0'
    late.reviewed(mine)
    change = next(one for one in late.call(f'/api/environments/{late.environment}/diff')['changes'] if one['key'] == f'app:{APP}')
    late.call(f'/api/environments/{late.environment}/release', {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]})
    listed = tool(late)
    assert (listed['declared'], listed['requiresApproval'], listed['facts']['risk']) == (True, False, 'low'), listed
    desk = {**copy.deepcopy(app()), 'id': 'note_reader', 'license': 'MIT', 'actions': [], 'entities': []}
    late.call('/api/apps', consent({'manifest': desk, 'contract': {'app': 'note_reader', 'version': '1.0.0', 'consumes': [{'name': PORT, 'version': '^1.0'}]}}))
    answer = late.call(f'/api/apps/note_reader/ports/{PORT}', {'id': 'one', 'fields': {'title': 'Through the port'}})
    assert (answer['provider'], answer['version']) == (APP, '1.0.0'), answer
    assert late.take(offer['id'], offer['digest'])['replayed'] is True
    passed('an app is offered with the contract its shop published, field by field; the shop that takes it over installs it only with the digest of that contract, and its port answers')

    # The other shop has this version without a contract. It keeps what it has.
    refused = early.take(offer['id'], offer['digest'], expected=409)
    assert 'keeps its own' in refused['detail'] and early.build(plain['id'])['contract'] is None, refused
    assert held(early, early.environment) == 'none'
    north.call(f"{BASE}/{offer['id']}/withdraw", {'approve': True})
    passed('an offer made without a contract brings none, one version is on offer once, and a version a shop has never gets another contract under its number')
