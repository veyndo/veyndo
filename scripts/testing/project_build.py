"""Verify every local provider subset against the standard compiler, including missing-code controls."""
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from host_process import ROOT, run


def check():
    cases = {
        'geography.validate_region': ({'country': 'US', 'region': 'US-CA'}, {'valid': True}),
        'pricing.allocate': ({'totalsMinor': [100, 200], 'discountMinor': 30}, {'totalsMinor': [90, 180]}),
        'pricing.quantity': ({'unitMinor': 1190, 'quantity': 3, 'scale': 2, 'taxBps': 1900},
                             {'totalMinor': 3570, 'taxMinor': 570, 'scale': 2}),
    }
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        spec = cwd / 'veyndo.json'
        def build(folder):
            subprocess.run([sys.executable, ROOT / 'scripts/build_project.py', spec, folder], check=True)

        for index, flags in enumerate(itertools.product([False, True], repeat=len(cases))):
            selected = list(itertools.compress(cases, flags))
            spec.write_text(json.dumps({'format': 1, 'capabilities': [
                {'id': name, 'version': '^1'} for name in selected]}))
            folder = cwd / str(index)
            build(folder)
            binary, lock = folder / 'veyndo', folder / 'project.lock.json'
            assert sorted(json.loads(run(cwd, binary, '--project-catalog'))) == selected
            assert run(cwd, binary, '--project-lock', spec) == lock.read_text()
            for name, (payload, expected) in cases.items():
                if name in selected:
                    actual = run(cwd, binary, '--project-run', lock, name, stdin=json.dumps(payload))
                    assert json.loads(actual) == expected
                else:
                    run(cwd, binary, 'add', name, error='unknown capability')
            print('PASS', selected, binary.stat().st_size, 'bytes')
        for index in range(2 ** len(cases) - 1):
            run(cwd, cwd / str(index) / 'veyndo', '--project-check', lock, error='unknown capability')
        graph = subprocess.check_output(['cargo', 'tree', '--locked', '-p', 'veyndo-modules',
                                         '--no-default-features', '--edges', 'normal'], cwd=ROOT, text=True)
        assert not any(name in graph for name in ('veyndo-pricing', 'veyndo-kernel', 'veyndo-geography', 'sqlx'))
        region_graph = subprocess.check_output(['cargo', 'tree', '--locked', '-p', 'veyndo-modules',
            '--no-default-features', '--features', 'geography.validate_region', '--edges', 'normal'], cwd=ROOT, text=True)
        assert 'veyndo-geography' in region_graph
        assert not any(name in region_graph for name in ('veyndo-pricing', 'veyndo-kernel', 'veyndo-core', 'veyndo-shop', 'veyndo-shipping', 'sqlx'))
        print('PASS omitted providers unavailable, full lock refused by reduced builds, empty graph')


if __name__ == '__main__':
    check()
