"""Assert package resolution through real merchant admission, tenant isolation and versioned consent."""
import hashlib
import json
import uuid
from pathlib import Path


def project(app):
    return {'format': 1, 'capabilities': [
        {'id': 'app.' + app, 'version': '^1'},
        {'id': 'catalog.resources', 'version': '^1'},
    ]}


def resolution(call, headers, spec, *, expected=None, refused=False):
    args = {'desired': spec}
    if expected is not None:
        args['expectedLockSha256'] = expected
    request = {'jsonrpc': '2.0', 'id': 42, 'method': 'tools/call',
               'params': {'name': 'merchant.project.resolve', 'arguments': args}}
    response = call('/mcp', request, headers)
    if refused:
        assert 'error' in response or response['result']['isError'], 'resolution should have been refused'
        content = response.get('result', {}).get('structuredContent', {})
        if content:
            assert set(content) == {'errors'}, 'refusal returned plan data'
            assert content['errors'][0]['status'] in (403, 409)
        return None
    assert not response['result']['isError'], response['result'].get('content')
    value = response['result']['structuredContent']
    assert value['installationPerformed'] is False
    readiness = value['runtimeReadiness']
    assert readiness['providerHealth'] == 'notProbed'
    assert 'merchant.products' in readiness['registeredNative']
    assert spec['capabilities'][0]['id'] in readiness['activePackages']
    review = value['resolution']
    assert review['mode'] == 'workspace-preview-only'
    data = json.dumps(review['lock'], sort_keys=True, ensure_ascii=False, separators=(',', ':')).encode()
    assert hashlib.sha256(data).hexdigest() == review['lockSha256']
    current = value['currentAdmission']
    assert not set(current['admitted']).intersection(current['denied'])
    assert sorted(current['admitted'] + current['denied']) == review['lock']['selected']['operations']
    return value


def native_profile_checks(call, owner):
    catalog = json.loads((Path(__file__).resolve().parents[2] / 'src/project/catalog.json').read_text())
    spec = {'format': 1, 'capabilities': [{'id': m['id'], 'version': '='+m['version']} for m in catalog.values()]}
    expected = sorted(name for m in catalog.values() for name in m['operations'])
    for name, args in [('merchant.operations.list', {'includeUnavailable': True}),
                       ('merchant.project.resolve', {'desired': spec})]:
        request = {'jsonrpc': '2.0', 'id': 42, 'method': 'tools/call',
                   'params': {'name': name, 'arguments': args}}
        out = call('/mcp', request, owner)['result']
        assert not out['isError'], out.get('content')
        content = out['structuredContent']
        if name == 'merchant.operations.list':
            assert sorted(op['name'] for op in content['operations']) == expected
        else:
            assert content['resolution']['lock']['selected']['operations'] == expected
            assert content['runtimeReadiness']['registeredNative'] == expected
    print(f'PASS complete authenticated catalogue and project resolution for {len(expected)} native operations')


def workspace_checks(call, owner, app, package_digest):
    native_profile_checks(call, owner)
    spec = project(app)
    result = resolution(call, owner, spec)
    review = result['resolution']
    lock = review['lock']
    assert lock['providers']['app.' + app]['package']['digest'] == package_digest
    assert 'apps' in lock['order']
    assert 'merchant.products' in result['currentAdmission']['admitted']
    digest = review['lockSha256']
    assert resolution(call, owner, spec, expected=digest)['resolution'] == review
    suffix = uuid.uuid4().hex[:10]
    password = 'Synthetic-project-regression-2026!'
    other = call('/api/auth/register', {'name': 'Other', 'password': password, 'email': suffix+'@example.test',
                                        'workspaceId': 'other-'+suffix})
    foreign = {'Authorization': 'Bearer '+other['token'], 'x-tenant': other['workspace']}
    resolution(call, foreign, spec, refused=True)
    member = call('/api/workspace/invitations', {'role': 'viewer', 'email': 'reader-'+suffix+'@example.test'}, owner)
    user = call('/api/auth/accept', {'name': 'Reader', 'password': password, 'invitationToken': member['token']})
    headers = {'Authorization': 'Bearer '+user['token'], 'x-tenant': owner['x-tenant']}
    for permissions in [['apps.read'], ['catalog.read']]:
        call('/api/workspace/members/'+user['user']['id'],
             {'role': 'viewer', 'active': True, 'permissions': permissions}, owner, method='PUT')
        if 'apps.read' in permissions:
            reader = resolution(call, headers, spec, expected=digest)
            assert reader['resolution'] == review
            assert 'merchant.products' in reader['currentAdmission']['denied']
        else:
            resolution(call, headers, spec, refused=True)
    print('PASS project lock equality across roles, live revocation and foreign workspace refusal')
    return digest
