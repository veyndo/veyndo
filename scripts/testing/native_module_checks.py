"""Native Rust modules in App Studio over real HTTP: contract, contract test, coding task and a descriptor that installs nothing."""
import copy
import json

from .runtime import ROOT

CATALOG = ROOT / 'src/project/catalog.json'
PATH = '/api/developer/modules'


def verify(call, owner, viewer, other):
    """`call(path, body, session, expected)` sends one request; `viewer` may read App Studio, `other` owns another shop."""
    catalog = json.loads(CATALOG.read_text())
    listed = call(PATH, None, owner)
    assert {m['name']: (m['sourceHash'], m['contractHash']) for m in listed['modules']} == {
        name: (m['sourceHash'], m['contractHash']) for name, m in catalog.items()} and listed['descriptors'] == []
    shown = call(f'{PATH}/shipping', None, owner)
    assert shown['module']['operations'].keys() == catalog['shipping']['operations'].keys()
    assert [c['id'] for c in shown['contracts']] == ['shipping.delivery'], shown['contracts']
    call(f'{PATH}/robotics', None, owner, 404)
    # The test asks this server and its database; a module that promises more than it serves is a unit test of the owner.
    for name in catalog:
        test = call(f'{PATH}/{name}/test', {}, viewer)
        kinds = {o['check'] for o in test['observed']}
        assert test['passed'] is True and test['sourceHash'] == catalog[name]['sourceHash'], (name, [o for o in test['observed'] if not o['passed']])
        for kind, declared in (('operation', 'operations'), ('table', 'tables')):
            assert (kind in kinds) == bool(catalog[name][declared]), (name, kind)
        # Every declared address is either compared or named as public; none is left out silently.
        routes = {o['subject'] for o in test['observed'] if o['check'] == 'route'}
        assert routes | set(test['notObserved']) == set(catalog[name]['routes']), name
        assert all(' /api/' in route for route in routes) and not any(' /api/' in route for route in test['notObserved']), name

    task = call(f'{PATH}/shipping/task', {'prompt': 'Weekend delivery days', 'agent': 'codex'}, owner)
    source = catalog['shipping']['sourceHash']
    assert 'Weekend delivery days' in task['task'] and source in task['task'] and task['source'] == 'components/shipping', task['task']
    assert owner['token'] not in json.dumps(task) and task['handIn']['path'] == PATH
    call(f'{PATH}/shipping/task', {'prompt': 'Weekend delivery days'}, viewer, 403)
    call(f'{PATH}/shipping/task', {'prompt': ' '}, owner, 400)

    # An agent hands in the entry its checkout produced. Nothing of it runs here.
    entry = copy.deepcopy(catalog['shipping'])
    entry.update(version='9.0.0', sourceHash='1' * 64, contractHash='2' * 64)
    call(PATH, {'module': 'shipping', 'descriptor': entry}, viewer, 403)
    call(PATH, {'module': 'shipping', 'descriptor': {**entry, 'installed': True}}, owner, 400)
    assert call(PATH, {'module': 'shipping', 'descriptor': entry}, owner)['state'] == 'not_installed'
    assert call(PATH, {'module': 'robotics', 'descriptor': entry}, owner)['state'] == 'not_installed'
    assert call(PATH, {'module': 'shipping', 'descriptor': {**entry, 'sourceHash': source}}, owner)['state'] == 'not_installed'
    assert call(PATH, {'module': 'shipping', 'descriptor': catalog['shipping']}, owner)['state'] == 'installed'
    states = {(d['module'], d['sourceHash'][:1] == '1'): d['state'] for d in call(PATH, None, owner)['descriptors']}
    assert states[('shipping', True)] == states[('robotics', True)] == 'not_installed', states
    assert call(f'{PATH}/shipping', None, owner)['module']['version'] == catalog['shipping']['version']
    call(f'{PATH}/robotics', None, owner, 404)
    assert call(PATH, None, other)['descriptors'] == []
    return f"{len(catalog)} native modules pass their contract test on the running server; a coding task names the exact source, and a descriptor with other hashes stays not installed"
