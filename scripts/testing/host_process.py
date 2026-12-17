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
APP = ROOT / 'target/debug/veyndo'
EMPTY = ROOT / 'docs/plans/agent-commerce/examples/empty.json'


def isolated():
    # Keep compiler coverage variables, but never let a fallback application reach an actual DB.
    keys = ('DATABASE_URL', 'DATABASE_RUNTIME_URL', 'VEYNDO_PROJECTS_FILE', 'MERCHANT_TOKEN',
            'BOOTSTRAP_MODE', 'PROCESS_ROLE')
    return {**{k: v for k, v in os.environ.items() if k not in keys}, 'BIND_ADDR': '127.0.0.1:0'}


def run(cwd, binary, *args, error=None, **extra):
    result = subprocess.run([binary, *args], env={**isolated(), **extra}, cwd=cwd,
                            capture_output=True, timeout=15, text=True)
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


def check():
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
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
            probe(cwd, binary, 'dev')
            probe(cwd, binary, '--serve-project', lock)
            run(cwd, binary, '--serve-project', lock, BOOTSTRAP_MODE='migrate', error='empty project')
            run(cwd, binary, 'dev', VEYNDO_PROJECTS_FILE='nothing', error='empty project')
            run(cwd, binary, 'dev', PROCESS_ROLE='app-worker', error='empty project')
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
        assert modules == sorted(json.loads(run(cwd, APP, '--module-contracts')))
        run(cwd, HOST, '--serve-project', lock, error='unknown capability')
        lock.write_text(run(cwd, APP, '--project-lock', EMPTY.with_name('purchase.json')))
        run(cwd, APP, '--serve-project', lock, error='partial process installation unsupported')
        run(cwd, APP, '--serve-project', error='expected')
    print('PASS identical empty locks, four empty processes with HTTP and shutdown, full selection, '
          'no fallback on invalid, rehashed, incomplete or incompatible projects')


if __name__ == '__main__':
    check()
