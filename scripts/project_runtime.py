#!/usr/bin/env python3
"""Exercise two native installations in one process, then refuse removal with outstanding companies."""
import json
import os
import socket
import subprocess
import tempfile
import urllib.error
import urllib.request
import uuid
from pathlib import Path

from testing.runtime import ROOT, artifact_path, serve, stop

HOST = ROOT / 'target/debug/veyndo'
B2B = 'ai.veyndo.app.shopping.b2b_negotiation'
with socket.socket() as port:
    port.bind(('127.0.0.1', 0))
    address = f'127.0.0.1:{port.getsockname()[1]}'


def request(headers, path, body=None, expected=200):
    req = urllib.request.Request('http://'+address+path, headers={'Content-Type': 'application/json', **headers},
                                 data=json.dumps(body).encode() if body is not None else None)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            status, data = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        status, data = error.code, json.load(error)
    assert status == expected, (path, status, expected, str(data)[:240])
    return data


def register(shop):
    created = request({}, '/api/auth/register', {'workspaceId': shop, 'name': 'Project fixture',
                      'email': shop+'@example.test', 'password': 'Synthetic-installation-2026!'})
    assert created['workspace'] == shop
    return {'x-tenant': shop, 'Authorization': 'Bearer '+created['token']}


def rpc(headers, method, params):
    return request(headers, '/mcp', {'jsonrpc': '2.0', 'id': 42, 'method': method, 'params': params})['result']


def inspect(headers, installed):
    access = request(headers, '/api/auth/access')
    assert ('b2b.manage' in access['permissions']) == installed
    assert ('b2b' not in access.get('disabledModules', [])) == installed
    public = {'x-tenant': headers['x-tenant']}
    options = request(public, '/store-api/checkout/options')
    assert ('b2b' not in options.get('disabledModules', [])) == installed
    profile = request(public, '/.well-known/ucp')['ucp']
    assert (B2B in profile['capabilities']) == installed
    described = request(public, '/api/capabilities')
    resource = rpc(headers, 'resources/read', {'uri': 'commerce://capabilities'})
    assert json.loads(resource['contents'][0]['text']) == described
    tools = rpc(headers, 'tools/list', {})['tools']
    listing = rpc(headers, 'tools/call', {'name': 'merchant.operations.list',
                                           'arguments': {'includeUnavailable': True}})['structuredContent']
    assert any(c['id'] == B2B for c in listing['ucpCapabilities']) == installed
    for collection in [tools, described['capabilities'], listing['operations']]:
        names = {row['name'] for row in collection}
        assert 'cart.create' in names
        assert ('b2b.companies' in names) == installed
        if not installed:
            assert not any(name.startswith('b2b.') for name in names)
    check = rpc(headers, 'tools/call', {'name': 'merchant.operations.check',
                'arguments': {'steps': [{'name': 'b2b.companies', 'arguments': {}}]}})
    assert check['structuredContent']['executable'] == installed
    call = rpc(headers, 'tools/call', {'name': 'b2b.companies', 'arguments': {}})
    assert call['isError'] != installed
    request(headers, '/api/b2b/companies', {}, 200 if installed else 403)
    if not installed:
        request(public, '/store-api/b2b/contexts', {}, 403)
        request(headers, '/api/b2b/company.create', {'id': 'blocked'}, 403)
        request(headers, '/api/b2b/settings.save', {}, 403)


def company(headers):
    shop = headers['x-tenant']
    request({'x-tenant': shop}, '/store-api/account/register',
            {'email': 'buyer-'+shop+'@example.test', 'password': 'Synthetic-buyer-2026!',
             'name': 'Ada Project', 'firstName': 'Ada', 'lastName': 'Project'})
    buyer = request(headers, '/api/merchant/customers/lookup?limit=20&query=Ada%20Project')['elements'][0]['id']
    request(headers, '/api/b2b/company.create', {'id': 'c'+uuid.uuid4().hex[:8], 'revision': 0,
            'data': {'name': {'en-GB': 'Example'}, 'active': True, 'vatId': ''}, 'customerId': buyer})
    assert request(headers, '/api/b2b/companies', {})['companies']


def main():
    suffix = uuid.uuid4().hex[:12]
    plain, full = 'plain-'+suffix, 'full-'+suffix
    with tempfile.TemporaryDirectory() as directory:
        spec, installations = Path(directory)/'desired.json', Path(directory)/'projects.json'
        catalog = json.loads(subprocess.check_output([HOST, '--capability-contracts']))['capabilities']
        spec.write_text(json.dumps({'format': 1, 'capabilities': [
            entry['select'] for entry in catalog.values() if entry['provider'] != 'b2b']}))
        frozen = json.loads(subprocess.check_output([HOST, '--project-lock', spec]))
        installations.write_text(json.dumps([{'tenant': plain, 'project': frozen}]))
        env = {**os.environ, 'BIND_ADDR': address, 'VEYNDO_PROJECTS_FILE': str(installations)}
        with artifact_path('project-runtime.log').open('wb') as log:
            process = serve(env, 'http://'+address, log)
            try:
                reduced, normal = register(plain), register(full)
                inspect(reduced, False)
                inspect(normal, True)
                company(normal)
                inspect(reduced, False)
                print('PASS two tenants, HTTP, MCP tools, resources, planning, UCP, Studio and customer options')
            finally:
                stop(process)
        installations.write_text(json.dumps([{'tenant': full, 'project': frozen}]))
        refused = subprocess.run([HOST], cwd=ROOT, env=env, capture_output=True, timeout=30)
        assert refused.returncode != 0 and b'keep B2B installed for existing companies' in refused.stderr
        print('PASS refusing to remove company purchasing with existing companies')


if __name__ == '__main__':
    main()
