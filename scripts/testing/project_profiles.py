"""Check the real offline host against the published native catalog and sample project changes."""
import itertools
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


def check():
    catalog = json.loads((ROOT / 'src/project/catalog.json').read_text())
    assert json.loads(run('--module-contracts')) == catalog, 'compiled module export drift'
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
