#!/usr/bin/env python3
"""Exercise four module combinations in one process and refuse removal with companies or registers."""
import argparse
import json
import os
import re
import shutil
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


def request(headers, path, body=None, expected=200, method=None):
    req = urllib.request.Request('http://'+address+path, method=method, headers={'Content-Type': 'application/json', **headers},
                                 data=json.dumps(body).encode() if body is not None else None)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            status, data = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        if error.code in (404, 405) and expected == 'unmounted':
            return None
        status, data = error.code, json.load(error)
        if expected == 'unmounted' and status == 403:
            assert data['errors'][0]['detail'] == 'API route has no registered permission', data
            return None
    assert status == expected, (path, status, expected, str(data)[:240])
    return data


def register(shop):
    created = request({}, '/api/auth/register', {'workspaceId': shop, 'name': 'Project fixture',
                      'email': shop+'@example.test', 'password': 'Synthetic-installation-2026!'})
    assert created['workspace'] == shop
    return {'x-tenant': shop, 'Authorization': 'Bearer '+created['token']}


def rpc(headers, method, params):
    return request(headers, '/mcp', {'jsonrpc': '2.0', 'id': 42, 'method': method, 'params': params})['result']


def inspect(headers, disabled, *, process=False, omitted=()):
    access = request(headers, '/api/auth/access')
    assert set(access.get('disabledModules', [])) == disabled
    assert ('b2b.manage' in access['permissions']) == ('b2b' not in disabled)
    assert ('pos.use' in access['permissions']) == ('pos' not in disabled)
    public = {'x-tenant': headers['x-tenant']}
    options = request(public, '/store-api/checkout/options')
    assert set(options.get('disabledModules', [])) == disabled
    profile = request(public, '/.well-known/ucp')['ucp']
    assert (B2B in profile['capabilities']) == ('b2b' not in disabled)
    described = request(public, '/api/capabilities')
    resource = rpc(headers, 'resources/read', {'uri': 'commerce://capabilities'})
    assert json.loads(resource['contents'][0]['text']) == described
    tools = rpc(headers, 'tools/list', {})['tools']
    listing = rpc(headers, 'tools/call', {'name': 'merchant.operations.list',
                                           'arguments': {'includeUnavailable': True}})['structuredContent']
    assert any(c['id'] == B2B for c in listing['ucpCapabilities']) == ('b2b' not in disabled)
    for name in ['b2b.companies', 'pos.channels']:
        module = name.split('.')[0]
        installed = module not in disabled
        for collection in [tools, described['capabilities'], listing['operations']]:
            names = {row['name'] for row in collection}
            assert 'cart.create' in names
            assert (name in names) == installed
            if not installed:
                assert not any(n.startswith(module+'.') for n in names)
        check = rpc(headers, 'tools/call', {'name': 'merchant.operations.check',
                    'arguments': {'steps': [{'name': name, 'arguments': {}}]}})
        assert check['structuredContent']['executable'] == installed
        if module in omitted:
            # A physically absent tool cannot be dispatched, even for an authenticated merchant.
            response = request(headers, '/mcp', {'jsonrpc': '2.0', 'id': 42, 'method': 'tools/call',
                                                'params': {'name': name, 'arguments': {}}})
            assert 'result' not in response and response['error']['code'] == -32602, response
            assert response['error']['message'] == 'Unknown or unavailable tool', response
            continue
        call = rpc(headers, 'tools/call', {'name': name, 'arguments': {}})
        assert call['isError'] != installed, (name, installed, str(call)[:200])
    # The system index names a module this shop left out as inactive and offers none of its operations.
    index = request(headers, '/api/apps/system-index?kind=native')
    modules = {row['name']: row for row in index['modules']}
    for module in ['b2b', 'pos']:
        assert (module in modules) == (module not in omitted), module
        if module in modules:
            assert (modules[module]['availability'] == 'native') == (module not in disabled), modules[module]
            assert {row['available'] for row in modules[module]['operations']} == {module not in disabled}
        assert any(name.startswith(module+'.') for name in index['admitted']) == (module not in disabled)
    denied = 'unmounted' if process else 403
    request(headers, '/api/b2b/companies', {}, denied if 'b2b' in disabled else 200)
    request(headers, '/api/pos/channels', expected=denied if 'pos' in disabled else 200)
    if 'b2b' in disabled:
        request(public, '/store-api/b2b/contexts', {}, denied)
        request(headers, '/api/b2b/company.create', {'id': 'blocked'}, denied)
        request(headers, '/api/b2b/settings.save', {}, denied)
    if 'pos' in disabled:
        request(headers, '/api/pos/register/create', {}, denied)


def open_register(headers, permitted):
    channel = {'name': {'en-GB': 'Register', 'de-DE': 'Kasse'}, 'kind': 'pos', 'active': True,
               'locales': ['en-GB', 'de-DE'], 'productIds': [],
               'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {}}}
    request(headers, '/api/automation/channels/register', {'revision': 0, 'data': channel},
            expected=200 if permitted else 403, method='PUT')
    saved = request(headers, '/api/automation')['channels']
    assert any(c['id'] == 'register' for c in saved) == permitted, 'failed channel write did not roll back'
    if permitted:
        cart = request(headers, '/api/pos/register/create', {})['cart']
        assert cart['checkout']['paymentMethodId'] == 'pos-cash'


def triggers(headers, disabled):
    advertised = request(headers, '/api/automation/catalog')['events']
    tool = rpc(headers, 'tools/call', {'name': 'automation.catalog', 'arguments': {}})
    assert set(tool['structuredContent']['events']) == set(advertised)
    assert 'payment.state_changed' in advertised, 'the orders module still provides payment changes'
    for module, event in [('pos', 'pos.discount_changed'), ('b2b', 'b2b.organization_changed')]:
        assert (event in advertised) == (module not in disabled)
        flow = {'name': {'en-GB': 'Audit'}, 'event': event, 'active': True,
                'condition': {'type': 'alwaysValid'}, 'action': 'note',
                'instruction': {'en-GB': 'Reviewed'}, 'locale': 'en-GB'}
        result = request(headers, '/api/automation/flows/audit_'+module, {'revision': 0, 'data': flow},
                         expected=400 if module in disabled else 200, method='PUT')
        if module in disabled:
            assert 'Flow trigger is unavailable' in json.dumps(result)
    saved = {f['id'] for f in request(headers, '/api/automation')['flows']}
    for module in ['pos', 'b2b']:
        assert ('audit_'+module in saved) == (module not in disabled)


def stock_cycle(headers):
    """Reservations and cancellation remain operational across provider combinations."""
    public = {'x-tenant': headers['x-tenant'], 'Cache-Control': 'no-cache'}
    def quantity():
        return request(public, '/store-api/product/notebook')['product']['stock']
    before = quantity()
    cart = request(public, '/store-api/checkout/cart', {'session': uuid.uuid4().hex})
    shopper = {**public, 'sw-context-token': cart['token']}
    request(shopper, '/store-api/checkout/cart/line-item',
            {'items': [{'referencedId': 'notebook', 'quantity': 2}]})
    purchase = {**shopper, 'Idempotency-Key': 'purchase-' + uuid.uuid4().hex}
    order = request(purchase, '/store-api/checkout/order', {})
    assert request(purchase, '/store-api/checkout/order', {})['id'] == order['id']
    assert quantity() == before - 2
    path = '/api/merchant/orders/' + order['id'] + '/transition'
    command = {'revision': order['revision'], 'kind': 'order', 'state': 'cancelled'}
    cancelled = request(headers, path, command)
    assert quantity() == before
    request(headers, path, {**command, 'revision': cancelled['revision']}, expected=409)
    assert quantity() == before


def manual_order(headers):
    # A merchant can still review, complete and replay an assisted order without the cashier.
    address = {'name': 'Ada Project', 'firstName': 'Ada', 'lastName': 'Project', 'street': 'Test 1',
               'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
    buyer = request(headers, '/api/merchant/customers',
                    {'email': headers['x-tenant']+'-buyer@example.test', 'customerGroup': 'consumer',
                     'profile': {'name': 'Ada Project', 'firstName': 'Ada', 'lastName': 'Project'},
                     'billingAddress': address, 'shippingAddress': None, 'requestKey': 'buyer-'+uuid.uuid4().hex})
    path = '/api/merchant/order-drafts/'
    identity = {'channelId': 'default', 'locale': 'de-DE'}
    assert request(headers, path+'context', identity)['channels']
    review = request(headers, path+'review', {
        **identity, 'currency': 'EUR', 'customerId': buyer['id'], 'items': [{'id': 'chair', 'quantity': 1}],
        'checkout': {'country': 'DE', 'shippingMethodId': 'standard', 'paymentMethodId': 'demo-card',
                     'address': address, 'billingAddress': address}})
    cart = review['cart']
    assert cart['customerId'] == buyer['id'] and cart['locale'] == 'de-DE'
    # The public storefront must still refuse an operator-owned cart when POS is absent.
    request({'x-tenant': headers['x-tenant'], 'sw-context-token': cart['token']},
            '/store-api/checkout/cart', expected=403)
    completion = {**identity, 'cartToken': cart['token'], 'revision': cart['revision'],
                  'totalMinor': cart['price']['totalMinor'], 'approve': True, 'customerAcknowledgement': True,
                  'policyVersion': review['policy']['policyVersion'], 'terms': True, 'digitalImmediate': False,
                  'requestKey': 'manual-'+uuid.uuid4().hex}
    order = request(headers, path+'complete', completion)
    assert order['orderCustomer']['customerId'] == buyer['id']
    assert request(headers, path+'complete', completion)['id'] == order['id']
    # Erasing the buyer reaches the components this server has, and leaves the order.
    account = '/api/merchant/customers/'+headers['x-tenant']+'-buyer@example.test'
    revision = request(headers, account)['revision']
    assert request(headers, account, {'revision': revision}, method='DELETE') == {'erased': True, 'customerId': buyer['id']}
    kept = request(headers, '/api/merchant/orders/'+order['id'])
    assert kept['orderCustomer']['customerId'] == buyer['id']


def company(headers):
    shop = headers['x-tenant']
    registration = request({'x-tenant': shop}, '/store-api/account/register',
            {'email': 'buyer-'+shop+'@example.test', 'password': 'Synthetic-buyer-2026!',
             'name': 'Ada Project', 'firstName': 'Ada', 'lastName': 'Project'})
    session = {'x-tenant': shop, 'x-customer-token': registration['customerToken']}
    buyer = request(session, '/store-api/account/profile')['id']
    created = request(headers, '/api/b2b/company.create', {'id': 'c'+uuid.uuid4().hex[:8], 'revision': 0,
            'data': {'name': {'en-GB': 'Example'}, 'active': True, 'vatId': ''}, 'customerId': buyer})
    assert request(headers, '/api/b2b/companies', {})['companies']
    return created, session


def upgraded_catalog(owner):
    created, session = company(owner)
    unit = created['unitId']
    saved = request(owner, '/api/b2b/unit.save', {'id': unit, 'companyId': created['id'], 'revision': 1,
                    'data': {'name': {'en-GB': 'Restricted'}, 'active': True, 'currency': 'EUR',
                             'restrictedCatalog': True, 'budgetPeriod': 'month'}})
    cart = request(session, '/store-api/checkout/cart', {})
    session['sw-context-token'] = cart['token']
    request(session, '/store-api/b2b/select', {'unitId': unit, 'revision': cart['revision']})
    criteria = {'ids': ['chair', 'lamp'], 'limit': 1}
    assert request(session, '/store-api/product', criteria)['elements'] == []
    request(owner, '/api/b2b/catalog.save', {'unitId': unit, 'revision': saved['revision'], 'productIds': ['lamp']})
    assert [p['id'] for p in request(session, '/store-api/product', criteria)['elements']] == ['lamp']
    request(session, '/store-api/product/chair', expected=404)
    request({'x-tenant': owner['x-tenant']}, '/store-api/product/chair')
    print('PASS private and public product visibility after procurement installation')


def fresh_installations(env, directory, profiles, locks, suffix):
    # This portion requires an empty database. The shared regression database deliberately
    # already contains companies and tills that must prevent a process-wide removal.
    process_lock = Path(directory) / 'restricted.lock.json'
    shop = 'inherited-' + suffix
    owner = None
    for key in ('plain', 'retail', 'wholesale', 'plain'):
        process_lock.write_text(json.dumps(locks[key]))
        with artifact_path('process-runtime.log').open('ab') as log:
            process = serve(env, 'http://'+address, log, project_lock=process_lock)
            try:
                if owner is None:
                    owner = register(shop)
                inspect(owner, profiles[key], process=True)
                stock_cycle(owner)
                if key == 'plain':
                    open_register(owner, False)
                print(f'PASS inherited {key} process installation for {shop}', flush=True)
            finally:
                stop(process)


def orphaned_company_cart(owner):
    """Simulate a persisted context after company data is gone, on a fresh fixture only."""
    shop = owner['x-tenant']
    public = {'x-tenant': shop}
    cart = request(public, '/store-api/checkout/cart', {'session': uuid.uuid4().hex})
    shopper = {**public, 'sw-context-token': cart['token']}
    def query(statement):
        return database(statement, '-v', 'shop='+shop, '-v', 'token='+cart['token'])
    predicate = " WHERE tenant=:'shop' AND token=:'token'"
    revision = query("""UPDATE carts SET data=jsonb_set(data,'{b2b}',
        '{"unitId":"missing","customerId":"missing"}'::jsonb)""" + predicate + ' RETURNING revision;')
    assert revision.isdigit()
    request(shopper, '/store-api/checkout/cart', expected=403)
    request(shopper, '/store-api/checkout/cart/line-item',
            {'items': [{'referencedId': 'notebook', 'quantity': 1}]}, expected=403)
    assert query("SELECT revision FROM carts" + predicate + " AND data ? 'b2b';") == revision
    print('PASS stored company cart cannot become a regular purchase')


def web_bundle(directory, lock):
    """Fetch the selected shell and its real entry chunks from the packaged server."""
    project = json.loads(lock.read_text())
    manifest = json.loads((directory / 'ui.json').read_text())
    files = manifest.pop('files')
    assert 'index.html' in files and 'mcp/storefront-parts.js' in files
    assert manifest == {'lockSha256': project['lockSha256'], 'studio': project['lock']['selected']['studio']}
    dist = directory / 'frontend/dist'
    with urllib.request.urlopen('http://'+address+'/', timeout=10) as response:
        html = response.read()
    assert html == (dist / 'index.html').read_bytes()
    assets = re.findall(r'(?:src|href)="(/assets/[a-zA-Z0-9._-]+)"', html.decode())
    assert any(path.endswith('.js') for path in assets)
    for path in assets:
        with urllib.request.urlopen('http://'+address+path, timeout=10) as response:
            assert response.read() == (dist / path[1:]).read_bytes(), path
    assert (dist / 'mcp/storefront-parts.js').stat().st_size
    print('PASS packaged UI and HTTP assets for', len(manifest['studio']), 'Studio extensions')


def database(statement, *variables):
    from testing.database import psql
    from urllib.parse import urlsplit
    command = psql(os.environ.get('TEST_DB_CONTAINER', 'veyndo-postgres-1'),
                   urlsplit(os.environ['DATABASE_URL']).username or 'commerce',
                   os.environ['TEST_DATABASE'], '-XqAt', '-v', 'ON_ERROR_STOP=1', *variables)
    return subprocess.check_output(command, input=statement, text=True).strip()


def procurement_schema(installed):
    """Check physical tables, enforced isolation, cross-component keys and actual ledger entries."""
    tables = set(database("""SELECT relname FROM pg_class WHERE relnamespace='public'::regnamespace
                            AND relkind='r' AND left(relname,4)='b2b_';""").splitlines())
    expected = set()
    if installed:
        expected.update({'b2b_units', 'b2b_catalog', 'b2b_companies', 'b2b_members', 'b2b_lists', 'b2b_quotes', 'b2b_approvals', 'b2b_budget_allocations'})
    assert tables == expected, tables
    assert database("""SELECT count(*) FROM pg_class WHERE relnamespace='public'::regnamespace
                       AND relkind='r' AND left(relname,4)='b2b_' AND relrowsecurity AND relforcerowsecurity;""") == str(len(tables))
    keys = database("""SELECT count(*) FROM pg_constraint WHERE contype='f' AND convalidated
                    AND connamespace='public'::regnamespace AND conname IN
                    ('app_record_references_tenant_company_id_fkey','app_record_references_tenant_unit_id_fkey',
                     'b2b_approvals_tenant_cart_id_fkey','b2b_quotes_tenant_cart_id_fkey',
                     'b2b_members_tenant_customer_id_fkey','b2b_budget_allocations_tenant_order_id_fkey');""")
    assert keys == ('6' if installed else '0'), keys
    canonical = database("""SELECT count(*) FROM commerce_migrations WHERE version IN
        ('apps/0001-baseline','b2b/0001-baseline','customers/0001-baseline','orders/0001-baseline','checkout/0001-baseline');""")
    assert canonical == ('5' if installed else '0'), canonical
    guard = database("""SELECT count(*) FROM pg_constraint WHERE conname='app_no_procurement'
                        AND conrelid='public.app_record_references'::regclass AND convalidated;""")
    assert guard == ('0' if installed else '1'), guard
    if not installed:
        assert database("SELECT count(*) FROM commerce_migrations WHERE version LIKE '%/without-procurement-v2';") == '5'
    print('PASS procurement schema', len(tables), 'tables and', keys, 'cross-component keys')


def enable_procurement(env, tenant):
    """Fail the final ledger insert on the disposable fixture, then retry with the full binary."""
    procurement_schema(False)
    orders = "SET rac.system='on'; SELECT to_jsonb(o) FROM orders o WHERE tenant=:'shop' ORDER BY id;"
    # Even direct writes must not create dangling references while the owner is absent.
    for field in ('company_id', 'unit_id'):
        database(f"""SET rac.system='on';
            DO $$ DECLARE blocked text;
            BEGIN
                INSERT INTO app_record_references(tenant,app,entity,record_id,field,position,{field})
                VALUES ('fixture','test','test','test','test',1,'missing');
                RAISE EXCEPTION 'Missing app reference guard';
            EXCEPTION WHEN check_violation THEN
                GET STACKED DIAGNOSTICS blocked = CONSTRAINT_NAME;
                IF blocked <> 'app_no_procurement' THEN RAISE; END IF;
            END $$;""")
    before = database(orders, '-v', 'shop=' + tenant)
    assert len(before.splitlines()) >= 2
    serve_only = {**env, 'BOOTSTRAP_MODE': 'serve', 'DATABASE_RUNTIME_URL': env['DATABASE_URL']}
    early = subprocess.run([HOST], cwd=ROOT, env=serve_only, capture_output=True, timeout=30)
    assert early.returncode and b'Schema not ready: b2b/0001-baseline' in early.stderr, early.stderr
    migrate = {**env, 'BOOTSTRAP_MODE': 'migrate'}
    database("""ALTER TABLE commerce_migrations ADD CONSTRAINT fixture_block_completion
                CHECK (version <> 'apps/0001-baseline');""")
    try:
        failed = subprocess.run([HOST], cwd=ROOT, env=migrate, capture_output=True, timeout=60)
        assert failed.returncode and b'record complete baseline' in failed.stderr, failed.stderr
        procurement_schema(False)
        assert database(orders, '-v', 'shop=' + tenant) == before
    finally:
        database("ALTER TABLE commerce_migrations DROP CONSTRAINT fixture_block_completion;")
    subprocess.run([HOST], cwd=ROOT, env=migrate, check=True)
    procurement_schema(True)
    assert database(orders, '-v', 'shop=' + tenant) == before
    print('PASS procurement rollback and retry preserve existing orders')


def packaged_server(bundle, omitted):
    """Run on a disposable DB, then create obligations with the full binary and refuse downgrade."""
    binary = bundle.resolve() / 'veyndo'
    lock = bundle.resolve() / 'project.lock.json'
    env = {**os.environ, 'BIND_ADDR': address}
    env.pop('VEYNDO_PROJECTS_FILE', None)
    catalog = json.loads(subprocess.check_output([binary, '--module-contracts']))
    for executable in [HOST, binary]:
        check = json.loads(subprocess.check_output([executable, '--project-check', lock, '--runtime']))
        assert check['matches'] and check['supportedByBuild'] and not check['missingCapabilities']
    standard = json.loads(subprocess.check_output([HOST, '--module-contracts']))
    assert set(catalog) == set(standard) - omitted
    routes = {route for module in catalog.values() for route in module['routes']}
    for route in ['GET /ucp/2026-10-13/b2b-negotiation.json',
                  'POST /ucp/v1/checkout-sessions/{id}/b2b/{operation}']:
        assert (route in routes) == ('b2b' not in omitted)
    capabilities = json.loads(subprocess.check_output([binary, '--capability-contracts']))['capabilities']
    assert set(capabilities) == {module['id'] for module in catalog.values()}
    assert all(set(module['dependencies']) <= set(capabilities) for module in capabilities.values())
    assert not any(op['name'].split('.')[0] in omitted for op in
                   json.loads(subprocess.check_output([binary, '--operation-contracts']))['operations'])
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([HOST, 'init', 'commerce'], cwd=folder, check=True)
        full = Path(folder) / 'full.lock'
        full.write_bytes(subprocess.check_output([HOST, '--project-lock', Path(folder) / 'veyndo.json']))
        check = subprocess.run([binary, '--project-check', full], capture_output=True)
        if omitted:
            expected = {'unknown capability ' + standard[m]['id'] for m in omitted}
            assert check.returncode == 2 and check.stderr.decode().strip() in expected, check.stderr
        else:
            check.check_returncode()
        broken = Path(folder) / 'broken'
        dist = broken / 'frontend/dist'
        shutil.copytree(binary.parent / 'frontend/dist', dist)
        for file in [binary, lock, binary.parent / 'ui.json']:
            shutil.copy2(file, broken)

        def refuse(message):
            result = subprocess.run([broken / 'veyndo', '--serve-project', broken / lock.name],
                                    env=env, cwd=ROOT, capture_output=True, timeout=30)
            assert result.returncode and message in result.stderr, result.stderr

        manifest = broken / 'ui.json'
        original = json.loads(manifest.read_text())
        manifest.write_text(json.dumps({**original, 'lockSha256': '0' * 64}))
        refuse(b'UI and project locks differ')
        manifest.write_text(json.dumps({**original, 'studio': original['studio'][:-1]}))
        refuse(b'Studio selection differs')
        manifest.write_text(json.dumps(original))
        (dist / 'index.html').write_text('wrong profile')
        refuse(b'Web assets disagree')
        print('PASS refused inconsistent project digest, Studio selection and web assets')
    procurement_schema('b2b' not in omitted)
    profile = 'without-'+'-'.join(sorted(omitted)) if omitted else 'full'
    with artifact_path(profile+'.log').open('wb') as log:
        process = serve(env, 'http://'+address, log, binary=binary, project_lock=lock)
        try:
            web_bundle(binary.parent, lock)
            owner = register('reduced-'+uuid.uuid4().hex[:12])
            inspect(owner, omitted, process=True, omitted=omitted)
            triggers(owner, omitted)
            open_register(owner, 'pos' not in omitted)
            if 'b2b' in omitted:
                orphaned_company_cart(owner)
                request(owner, '/ucp/v1/checkout-sessions/test/b2b/contexts', {}, 'unmounted')
                stage = request(owner, '/api/environments', {'name': 'Project preview'})['id']
                assert not request(owner, '/api/environments/'+stage+'/diff')['changes']
            else:
                company(owner)
            stock_cycle(owner)
            manual_order(owner)
            if 'pos' in omitted:
                settings = request(owner, '/api/merchant/commerce')
                settings['data']['payments'].append({'id': 'fixture-cash', 'name': 'Cash',
                    'active': True, 'businessOnly': False, 'mode': 'cash'})
                request(owner, '/api/merchant/commerce', settings, method='PUT')
                public = {'x-tenant': owner['x-tenant']}
                options = request(public, '/store-api/checkout/options')
                assert not any(m['id'] == 'fixture-cash' for m in options['payments'])
            print('PASS packaged server, operations, events, customer and manual orders', profile)
            if not omitted:
                return
        finally:
            stop(process)
        if 'b2b' in omitted:
            # The standard server contains company code, but this database has no company tables yet.
            process = serve(env, 'http://'+address, log, project_lock=lock)
            try:
                manual_order(owner)
                print('PASS standard server erases a customer before company tables exist')
            finally:
                stop(process)
            enable_procurement(env, owner['x-tenant'])
        process = serve(env, 'http://'+address, log)
        try:
            if 'b2b' in omitted:
                upgraded_catalog(owner)
                reason = b'existing companies'
            else:
                open_register(owner, True)
                reason = b'existing registers'
        finally:
            stop(process)
        for args in ([], ['--serve-project', lock]):
            refused = subprocess.run([binary, *args], env=env, cwd=ROOT, capture_output=True, timeout=60)
            assert refused.returncode != 0 and reason in refused.stderr, refused.stderr[-400:]
        print('PASS refusing startup with and without a lock for', reason.decode())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--fresh', action='store_true', help='also switch the process on a fresh isolated database')
    builds = parser.add_mutually_exclusive_group()
    builds.add_argument('--full', type=Path, help='test a complete bundle on a fresh isolated database')
    builds.add_argument('--without-register', type=Path, help='test a wholesale bundle on a fresh isolated database')
    builds.add_argument('--without-b2b', type=Path, help='test a retail bundle on a fresh isolated database')
    builds.add_argument('--without-both', type=Path, help='test a bundle without B2B or POS on a fresh isolated database')
    args = parser.parse_args()
    if args.full:
        return packaged_server(args.full, set())
    if args.without_register:
        return packaged_server(args.without_register, {'pos'})
    if args.without_b2b:
        return packaged_server(args.without_b2b, {'b2b'})
    if args.without_both:
        return packaged_server(args.without_both, {'pos', 'b2b'})
    suffix = uuid.uuid4().hex[:12]
    profiles = {'full': set(), 'plain': {'b2b', 'pos'}, 'retail': {'b2b'}, 'wholesale': {'pos'}}
    tenants = {key: key+'-'+suffix for key in profiles}
    with tempfile.TemporaryDirectory() as directory:
        spec, installations = Path(directory)/'desired.json', Path(directory)/'projects.json'
        catalog = json.loads(subprocess.check_output([HOST, '--capability-contracts']))['capabilities']
        subprocess.run([HOST, 'init', 'commerce'], cwd=directory, check=True)
        installation = Path(directory) / 'process.lock.json'
        installation.write_bytes(subprocess.check_output([HOST, '--project-lock', Path(directory) / 'veyndo.json']))
        locks = {}
        for key, disabled in profiles.items():
            if not disabled:
                continue  # Exercise the unchanged full-profile default.
            spec.write_text(json.dumps({'format': 1, 'capabilities': [
                entry['select'] for entry in catalog.values() if entry['provider'] not in disabled]}))
            locks[key] = json.loads(subprocess.check_output([HOST, '--project-lock', spec]))
        # Use the same lock as the process for one tenant, old server-only locks for the rest.
        entries = [{'tenant': tenants[k], 'project': lock} for k, lock in locks.items()]
        entries.append({'tenant': tenants['full'], 'project': json.loads(installation.read_text())})
        installations.write_text(json.dumps(entries))
        env = {**os.environ, 'BIND_ADDR': address, 'VEYNDO_PROJECTS_FILE': str(installations)}
        process_env = {k: v for k, v in env.items() if k != 'VEYNDO_PROJECTS_FILE'}
        restricted = Path(directory) / 'restricted.lock.json'
        restricted.write_text(json.dumps(locks['plain']))
        refused = subprocess.run([HOST, '--serve-project', restricted], cwd=ROOT, env=env,
                                 capture_output=True, timeout=30)
        assert refused.returncode == 2 and b'absent from the process installation' in refused.stderr
        if args.fresh:
            fresh_installations(process_env, directory, profiles, locks, suffix)
        with artifact_path('project-runtime.log').open('wb') as log:
            process = serve(env, 'http://'+address, log, project_lock=installation)
            try:
                owners = {key: register(shop) for key, shop in tenants.items()}
                for key, disabled in profiles.items():
                    inspect(owners[key], disabled)
                    triggers(owners[key], disabled)
                    stock_cycle(owners[key])
                    open_register(owners[key], 'pos' not in disabled)
                    if 'pos' in disabled:
                        manual_order(owners[key])
                    if 'b2b' not in disabled:
                        company(owners[key])
                    print(f'PASS {key} with disabled modules {sorted(disabled)}', flush=True)
                inspect(owners['plain'], profiles['plain'])
                stage = request(owners['plain'], '/api/environments', {'name': 'Project preview'})['id']
                preview = {**owners['plain'], 'x-tenant': stage}
                assert set(request(preview, '/api/auth/access')['disabledModules']) == profiles['plain']
                request(preview, '/api/b2b/companies', {}, 403)
                open_register(preview, False)
                assert not request(owners['plain'], '/api/environments/'+stage+'/diff')['changes']
                print('PASS manual order and replay without POS, restricted preview cannot add a till')
                print('PASS HTTP, MCP tools, resources, planning, UCP, Studio and customer options')
            finally:
                stop(process)
        for key, reason in [('wholesale', 'existing companies'), ('retail', 'existing registers')]:
            installations.write_text(json.dumps([{'tenant': tenants[key], 'project': locks['plain']}]))
            refused = subprocess.run([HOST], cwd=ROOT, env=env, capture_output=True, timeout=30)
            assert refused.returncode != 0 and reason.encode() in refused.stderr, reason
            process_profile = 'retail' if key == 'wholesale' else 'wholesale'
            restricted.write_text(json.dumps(locks[process_profile]))
            refused = subprocess.run([HOST, '--serve-project', restricted], cwd=ROOT, env=process_env,
                                     capture_output=True, timeout=60)
            assert refused.returncode != 0 and reason.encode() in refused.stderr, (reason, refused.stderr[-250:])
            print(f'PASS refusing tenant and process removal with {reason}')


if __name__ == '__main__':
    main()
