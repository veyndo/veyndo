"""Run empty and full project entry points, including live HTTP probes without database credentials."""
import hashlib
import json
import os
from pathlib import Path
import selectors
import subprocess
import tempfile
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
HOST = ROOT / 'target/debug/veyndo-host'
MODULES = ROOT / 'target/debug/veyndo-modules'
APP = ROOT / 'target/debug/veyndo'
EMPTY = ROOT / 'docs/plans/agent-commerce/examples/empty.json'


def isolated():
    # Keep compiler coverage variables, but never let a fallback application reach an actual DB.
    keys = ('VEYNDO_WIT_PROVIDERS_FILE', 'DATABASE_URL', 'DATABASE_RUNTIME_URL', 'VEYNDO_PROJECTS_FILE', 'MERCHANT_TOKEN',
            'BOOTSTRAP_MODE', 'PROCESS_ROLE')
    return {**{k: v for k, v in os.environ.items() if k not in keys}, 'BIND_ADDR': '127.0.0.1:0'}


def run(cwd, binary, *args, error=None, stdin='', **extra):
    result = subprocess.run([binary, *args], env={**isolated(), **extra}, cwd=cwd,
                            input=stdin, capture_output=True, timeout=15, text=True)
    assert result.returncode == (2 if error else 0), (args, result.stderr[:300])
    if error:
        assert error in result.stderr and not result.stdout, (args, result.stderr[:300])
    return result.stdout


def probe(cwd, binary, *args):
    with subprocess.Popen([binary, *args], cwd=cwd, env=isolated(),
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) as child:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(child.stdout, selectors.EVENT_READ)
                assert selector.select(15), 'server did not start'
                line = child.stdout.readline().strip()
            assert line.startswith('veyndo listening on http://127.0.0.1:'), line
            url = line.split()[-1]
            with urllib.request.urlopen(url + '/health', timeout=5) as response:
                assert json.load(response) == {'status': 'ok', 'modules': []}
            for path in ('/', '/api/capabilities', '/api/merchant/health', '/store-api/checkout/options',
                         '/api/auth/register', '/mcp', '/.well-known/ucp'):
                data = b'{}' if path in ('/mcp', '/api/auth/register') else None
                try:
                    urllib.request.urlopen(url + path, data=data, timeout=5)
                except urllib.error.HTTPError as error:
                    assert error.code == 404, (path, error.code)
                else:
                    raise AssertionError(f'Unexpected business endpoint: {path}')
        finally:
            child.terminate()
            try:
                logs = child.communicate(timeout=10)[0]
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
                raise
        assert child.returncode == 0 and 'shutdown_requests_drained' in logs, logs[:300]


def check_regions(cwd, binary, operation):
    """Exercise every bundled country and region through the public stream."""
    cases = []
    for country in json.loads((ROOT / 'fixtures/geography.json').read_text()):
        code = country['code']
        states = country.get('states', [])
        cases.append((code, '', not states))
        cases.extend((code, state['code'], True) for state in states)
        cases.append((code, 'invalid', False))
    cases.extend([('US', 'DE-BY', False), ('DE', 'US-CA', False), ('XX', '', False)])
    requests = [json.dumps({'name': operation, 'input': {'country': code, 'region': region}})
                for code, region, _ in cases]
    replies = run(cwd, binary, 'dev', stdin='\n'.join(requests)).splitlines()
    for case, reply in zip(cases, replies, strict=True):
        assert json.loads(reply) == {'result': {'valid': case[2]}}, (case, reply)
    print(f'PASS {len(cases)} region checks through {binary.name}')


def check_local(cwd, spec, lock, empty):
    quote, allocate = 'pricing.quantity', 'pricing.allocate'
    request = {'unitMinor': 1190, 'quantity': 3, 'scale': 2, 'taxBps': 1900}
    expected = {'totalMinor': 3570, 'taxMinor': 570, 'scale': 2}
    catalog = json.loads(run(cwd, MODULES, '--project-catalog'))
    app = json.loads(run(cwd, APP, '--project-catalog'))
    region = 'geography.validate_region'
    assert set(catalog) == {quote, allocate, region}
    assert all(app[name] == provider for name, provider in catalog.items())
    assert set(app) - set(catalog) == set(json.loads(run(cwd, APP, '--module-contracts')))
    before = spec.read_bytes()
    run(cwd, MODULES, 'add', quote, 'missing.capability', error='unknown capability')
    assert before == spec.read_bytes()
    selected = json.loads(run(cwd, MODULES, 'add', quote))
    assert selected['operations'] == selected['modules'] == [quote]
    assert not any(v for k, v in selected.items() if k not in ('modules', 'operations'))
    lock.write_text(run(cwd, MODULES, '--project-lock', spec))
    assert lock.read_text() == run(cwd, APP, '--project-lock', spec)
    run(cwd, HOST, '--project-tools', lock, error='unknown capability')
    before = spec.read_bytes()
    run(cwd, APP, 'add', allocate, quote, error='already selected')
    run(cwd, APP, 'remove', quote, allocate, error='not an explicit root')
    assert before == spec.read_bytes() and not (cwd / 'veyndo.json.pending').exists()
    for binary in (MODULES, APP):
        runtime = json.loads(run(cwd, binary, '--project-check', lock, '--runtime'))
        assert runtime['supportedByBuild'] and runtime['mode'] == 'local'
        assert runtime['localOperations'] == [quote] and not runtime['requiresApplicationChecks']
        tools = json.loads(run(cwd, binary, '--project-tools', lock))
        assert [t['name'] for t in tools] == [quote]
        assert set(tools[0]['inputSchema']['required']) == set(request)
        assert set(tools[0]['outputSchema']['required']) == set(expected)
        for args in [('call', quote), ('--project-run', lock, quote)]:
            assert json.loads(run(cwd, binary, *args, stdin=json.dumps(request))) == expected
            run(cwd, binary, *args, stdin=json.dumps(dict(request, quantity=0)), error='positive quantity')
            run(cwd, binary, *args, stdin=json.dumps(dict(request, tenant='x')), error='unknown field')
        run(cwd, binary, 'call', allocate, error='no installed local operation')
        run(cwd, binary, 'call', 'cart.create', error='no installed local operation')
        lines = ['bad', json.dumps({'name': allocate, 'input': {}}), json.dumps({'name': quote, 'input': request})]
        for args in [('dev',), ('--serve-project', lock)]:
            results = run(cwd, binary, *args, stdin='\n'.join(lines)).splitlines()
            bad, absent, valid = map(json.loads, results)
            assert 'error' in bad and 'no installed' in absent['error'] and valid == {'result': expected}
    run(cwd, MODULES, 'call', quote, stdin=' ' * 1048577, error='exceeds 1 MiB')
    run(cwd, MODULES, 'dev', stdin=' ' * 1048577, error='exceeds 1 MiB')
    run(cwd, MODULES, 'dev', PROCESS_ROLE='worker', error='cannot run')
    forged = json.loads(lock.read_text())
    forged['lock']['providers'][quote]['sourceHash'] = '0' * 64
    raw = json.dumps(forged['lock'], sort_keys=True, separators=(',', ':')).encode()
    forged['lockSha256'] = hashlib.sha256(raw).hexdigest()
    lock.write_text(json.dumps(forged))
    run(cwd, APP, '--project-run', lock, quote, error='disagrees')
    run(cwd, APP, 'add', allocate)
    data = json.dumps({'totalsMinor': [100, 200], 'discountMinor': 30})
    assert json.loads(run(cwd, MODULES, 'call', allocate, stdin=data)) == {'totalsMinor': [90, 180]}
    run(cwd, MODULES, 'remove', quote)
    run(cwd, APP, 'call', quote, error='no installed local operation')
    run(cwd, MODULES, 'remove', allocate)
    run(cwd, MODULES, 'add', region)
    for binary in (MODULES, APP):
        check_regions(cwd, binary, region)
        run(cwd, binary, 'call', region, stdin='{"country":"US","region":"US-CA","tenant":"other"}', error='unknown field')
    run(cwd, APP, 'remove', region)
    assert run(cwd, APP, '--project-lock', spec) == empty
    print('PASS atomic install and removal, local calls and streams, schema discovery and source drift')


def check_wit(cwd):
    """Use the embedded bounded WIT executor through the real project CLI."""
    source = (ROOT / 'extensions/sdk/wit/snapshot-price.component.wat').read_text()
    providers = cwd / 'wit.json'
    row = {'publisher': 'laboratory', 'provider': 'laboratory.component', 'id': 'laboratory.calculate',
           'version': '2.0.0', 'source': source, 'artifactDigest': hashlib.sha256(source.encode()).hexdigest()}
    providers.write_text(json.dumps([row]))
    config = {'VEYNDO_WIT_PROVIDERS_FILE': str(providers)}
    spec, lock = cwd / 'wit-project.json', cwd / 'wit-project.lock.json'
    spec.write_text(json.dumps({'format': 1, 'capabilities': [{'id': row['id'], 'version': '^2'}]}))
    lock.write_text(run(cwd, APP, '--project-lock', spec, **config))
    selection = json.loads(lock.read_text())['lock']
    assert selection['providers'][row['provider']]['sourceHash'] == row['artifactDigest']
    assert selection['selected']['operations'] == [row['id']]
    assert not selection['selected']['migrationFiles']
    payload = {'minor': 25000, 'currency': 'EUR', 'scale': 2, 'input': '{}'}
    call = (cwd, APP, '--project-run', lock, row['id'])
    assert json.loads(run(*call, stdin=json.dumps(payload), **config))['minor'] == 250
    run(*call, stdin=json.dumps(dict(payload, tenant='other')), error='unknown field', **config)
    run(*call, stdin=json.dumps(payload), error='unknown capability')
    row['source'] += ' '
    row['artifactDigest'] = hashlib.sha256(row['source'].encode()).hexdigest()
    providers.write_text(json.dumps([row]))
    run(*call, stdin=json.dumps(payload), error='disagrees', **config)
    print('PASS isolated WIT component, declared input, missing provider and artifact drift')


def check():
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        check_wit(cwd)
        spec, lock = cwd / 'veyndo.json', cwd / 'project.lock.json'
        run(cwd, APP, 'dev', error='veyndo.json')
        run(cwd, HOST, 'init', 'empty')
        run(cwd, APP, 'init', 'commerce', error='veyndo.json')
        assert json.loads(spec.read_text()) == json.loads(EMPTY.read_text())
        frozen = run(cwd, HOST, '--project-lock', spec)
        assert frozen == run(cwd, APP, '--project-lock', spec)
        selected = json.loads(frozen)['lock']['selected']
        assert selected and not any(selected.values())
        lock.write_text(frozen)
        for binary in (HOST, APP):
            assert json.loads(run(cwd, binary, '--project-check', lock))['matches']
            runtime = json.loads(run(cwd, binary, '--project-check', lock, '--runtime'))
            assert runtime['mode'] == 'empty' and runtime['supportedByBuild']
            probe(cwd, binary, 'dev')
            probe(cwd, binary, '--serve-project', lock)
            run(cwd, binary, '--serve-project', lock, BOOTSTRAP_MODE='migrate', error='empty project')
            run(cwd, binary, 'dev', VEYNDO_PROJECTS_FILE='nothing', error='empty project')
            run(cwd, binary, 'dev', PROCESS_ROLE='app-worker', error='empty project')
        check_local(cwd, spec, lock, frozen)
        spec.write_text('{}')
        run(cwd, APP, 'dev', error='missing field')
        forged = json.loads(frozen)
        forged['lock']['selected']['operations'] = ['cart.create']
        lock.write_text(json.dumps(forged))
        run(cwd, APP, '--serve-project', lock, error='altered project lock')
        raw = json.dumps(forged['lock'], sort_keys=True, separators=(',', ':')).encode()
        forged['lockSha256'] = hashlib.sha256(raw).hexdigest()
        lock.write_text(json.dumps(forged))
        run(cwd, HOST, '--serve-project', lock, error='disagrees')
        run(cwd, APP, '--serve-project', lock, error='disagrees')
        spec.unlink()
        run(cwd, APP, 'init', 'commerce')
        lock.write_text(run(cwd, APP, '--project-lock', spec))
        modules = json.loads(lock.read_text())['lock']['selected']['modules']
        before = spec.read_bytes()
        run(cwd, APP, 'remove', 'runtime.transactions', error='still required')
        assert spec.read_bytes() == before
        assert modules == sorted(json.loads(run(cwd, APP, '--project-catalog')))
        run(cwd, HOST, '--serve-project', lock, error='unknown capability')
        selected = json.loads(run(cwd, APP, 'remove', 'pos.register', 'procurement.approval'))
        assert set(modules) - set(selected['modules']) == {'pos', 'b2b'}
        assert not any(name.startswith(('pos.', 'b2b.')) for name in selected['operations'])
        lock.write_text(run(cwd, APP, '--project-lock', EMPTY.with_name('purchase.json')))
        runtime = json.loads(run(cwd, APP, '--project-check', lock, '--runtime'))
        assert runtime['mode'] == 'application' and runtime['requiresApplicationChecks']
        assert runtime['supportedByBuild'] and not runtime['missingCapabilities']
        run(cwd, APP, '--serve-project', error='expected')
    print('PASS identical empty locks, four empty processes with HTTP and shutdown, full selection, '
          'no fallback on invalid, rehashed, incomplete or incompatible projects')


if __name__ == '__main__':
    check()
