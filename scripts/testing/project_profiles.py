"""Check the real offline host against the published native catalog and sample project changes."""
import hashlib
import itertools
import tempfile
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SAMPLES = ROOT / 'docs/plans/agent-commerce/examples'


def run(*args, expected=0):
    result = subprocess.run([ROOT / 'target/debug/veyndo', *args], cwd=ROOT, timeout=30, capture_output=True)
    if result.returncode != expected:
        raise AssertionError(f'{args} returned {result.returncode}: {result.stderr[:500]}')
    return result.stdout


def checksum(lock):
    body = json.dumps(lock, ensure_ascii=False, sort_keys=True, separators=(',', ':'))
    return hashlib.sha256(body.encode()).hexdigest()


def capability_checks(catalog):
    public = json.loads(run('--capability-contracts'))
    native = json.loads(run('--operation-contracts'))
    assert public['nativeOperations'] == native
    ops = {op['name']: op for op in native['operations']}
    resolve = ops[public['resolve']]
    assert public['requestSchema'] == resolve['inputSchema']
    assert public['resultSchema'] == resolve['outputSchema']
    assert set(public['capabilities']) == {row['id'] for row in catalog.values()}
    with tempfile.TemporaryDirectory() as tmp:
        spec = Path(tmp) / 'project.json'
        file = Path(tmp) / 'project.lock.json'
        requests = []
        for name, row in catalog.items():
            entry = public['capabilities'][row['id']]
            assert entry['provider'] == name and entry['version'] == row['version']
            assert entry['checks'] == row['tests']
            assert entry['operations'] == row['operations']
            for operation, facts in entry['operations'].items():
                assert 'inputSchema' in ops[operation]
                assert facts['hasOutput'] == ('outputSchema' in ops[operation])
                assert facts['requiresApproval'] == ops[operation]['requiresApproval']
            deps = {catalog[k]['id']: {'provider': k, 'version': catalog[k]['version'], 'kind': kind}
                    for k, kind in row['bindings'].items()}
            assert deps == entry['dependencies']
            requests.append(entry['select'])
            spec.write_text(json.dumps({'format': 1, 'capabilities': [entry['select']]}))
            file.write_bytes(run('--project-lock', spec))
            locked = json.loads(file.read_text())
            assert checksum(locked['lock']) == locked['lockSha256']
            assert json.loads(run('--project-check', file)) == {'matches': True, 'lockSha256': locked['lockSha256']}
            provider = locked['lock']['providers'][name]
            assert provider['sourceHash'] == row['sourceHash'] and len(row['sourceHash']) == 64
            assert provider['contractHash'] == row['contractHash']
        spec.write_text(json.dumps({'format': 1, 'capabilities': requests}))
        file.write_bytes(run('--project-lock', spec))
        full = json.loads(file.read_text())
        assert set(full['lock']['selected']['operations']) == set(ops)
        same = json.loads(run('--project-plan', spec, file))
        assert not same['changedProviders'] and not any(same['added'].values()) and not any(same['removed'].values())
        full['lock']['providers']['checkout']['sourceHash'] = '0'*64
        file.write_text(json.dumps(full))
        run('--project-check', file, expected=2)
        run('--project-plan', spec, file, expected=2)
        full['lockSha256'] = checksum(full['lock'])
        file.write_text(json.dumps(full))
        run('--project-check', file, expected=2)
        assert json.loads(run('--project-plan', spec, file))['changedProviders'] == ['checkout']
    print(f'PASS {len(catalog)} individual selections, full profile, altered and rehashed lock refusal, source drift')


def check():
    catalog = json.loads((ROOT / 'src/project/catalog.json').read_text())
    assert json.loads(run('--module-contracts')) == catalog, 'compiled module export drift'
    capability_checks(catalog)
    from host_process import check as check_process
    check_process()
    from project_build import check as check_build
    check_build()
    files = sorted(SAMPLES.glob('*.json'))
    assert {'account', 'purchase', 'physical'} <= {f.stem for f in files}
    snapshots = {}
    for path in files:
        result = json.loads(run('--project-plan', path))
        assert result['mode'] == 'native-preview-only'
        assert all((ROOT / f).is_file() for f in result['added']['migrationFiles'])
        assert not any(result['removed'].values())
        snapshots[path.stem] = result
    assert snapshots['account']['missingPrerequisites']['account.reorder'] == ['cart.create']
    assert 'account.orders' in snapshots['account']['added']['operations']
    assert 'account.reorder' not in snapshots['account']['added']['operations']
    assert 'account.reorder' in snapshots['purchase']['added']['operations']
    assert 'inventory' not in snapshots['purchase']['added']['modules']
    assert 'inventory' in snapshots['physical']['added']['modules']
    for desired, previous in itertools.product(files, repeat=2):
        data = run('--project-plan', desired, previous)
        assert data == run('--project-plan', desired, previous), 'non-deterministic plan'
        change = json.loads(data)
        expected = snapshots[desired.stem]
        assert change['lockSha256'] == expected['lockSha256']
        assert change['lock'] == expected['lock']
        for field in expected['added']:
            after = set(expected['added'][field])
            before = set(snapshots[previous.stem]['added'][field])
            assert change['added'][field] == sorted(after - before), field
            assert change['removed'][field] == sorted(before - after), field
    for args in ([], [SAMPLES / 'missing'], ['components.json'], files[:3]):
        assert not run('--project-plan', *args, expected=2), 'invalid plan produced output'
    print(f'PASS native host export, {len(files)**2} deterministic profile comparisons and four rejected requests')


if __name__ == '__main__':
    check()
