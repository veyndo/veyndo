"""Verify every local provider subset against the standard compiler, including missing-code controls."""
import hashlib
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from host_process import ROOT, run


def external_provider(cwd):
    """Compile and run a previously unknown provider without modifying the checkout or host."""
    crate = cwd / 'independent'
    (crate / 'src').mkdir(parents=True)
    (crate / 'Cargo.toml').write_text(f"""[package]
name = "independent-provider"
version = "1.0.0"
edition = "2024"
[package.metadata.veyndo]
provider = "laboratory"
[dependencies]
veyndo-host = {{path = {json.dumps(str(ROOT / 'crates/host'))}}}
serde_json = "1"
""")
    source = crate / 'src/lib.rs'
    source.write_text('''//! Independent typed unit conversion.
use veyndo_host::{Catalog, Check, registry::{Registry, ModuleRelease, Context}};
use serde_json::json;
pub fn register(catalog: &mut Catalog, registry: &mut Registry) -> Check<()> {
    let source = include_bytes!("lib.rs");
    let release = serde_json::from_value(json!({
        "publisher":"lab", "provider":"laboratory", "artifactDigest":ModuleRelease::artifact_digest(source),
        "capability":{"id":"lab.length", "version":"1.0.2", "description":"Normalize a length",
        "units":["m","km"], "inputSchema":{"type":"integer"},"outputSchema":{"type":"integer"}}
    })).unwrap();
    registry.register_release(catalog, release, source, || Ok(()), |ctx: &Context, value:i64| {
        Ok(if ctx.unit == Some("km") { value * 1000 } else { value })
    })
}
''')
    spec = cwd / 'independent.json'
    rows = [{'id': 'lab.length', 'version': '^1', 'instance': {'name': name, 'unit': unit}}
            for name, unit in [('outer', 'km'), ('inner', 'm')]]
    spec.write_text(json.dumps({'format': 1, 'capabilities': rows}))
    out = cwd / 'installed'
    subprocess.run([sys.executable, ROOT / 'scripts/build_project.py', '--trusted-provider', crate, spec, out],
                   check=True)
    binary, lock = out / 'veyndo', out / 'project.lock.json'
    frozen = json.loads(lock.read_text())
    artifact = json.loads((out / 'artifact.json').read_text())
    assert artifact['binarySha256'] == hashlib.sha256(binary.read_bytes()).hexdigest()
    assert artifact['lockSha256'] == frozen['lockSha256']
    assert frozen['lock']['selected']['modules'] == ['laboratory']
    assert {p['sourceHash'] for p in frozen['lock']['providers'].values()} == {hashlib.sha256(source.read_bytes()).hexdigest()}
    spec.write_text(json.dumps({'format': 1, 'capabilities': rows[::-1]}))
    assert run(cwd, binary, '--project-lock', spec) == lock.read_text()
    assert [t['name'] for t in json.loads(run(cwd, binary, '--project-tools', lock))] == [
        'inner.lab.length', 'outer.lab.length']
    for name, expected in [('inner', 7), ('outer', 7000)]:
        assert json.loads(run(cwd, binary, '--project-run', lock, name + '.lab.length', stdin='7')) == expected
    run(cwd, binary, '--project-run', lock, 'lab.length', stdin='7', error='no installed')
    run(cwd, binary, '--project-run', lock, 'pricing.quantity', stdin='7', error='no installed')
    frozen['lock']['providers']['inner']['sourceHash'] = '0' * 64
    canonical = json.dumps(frozen['lock'], sort_keys=True, separators=(',', ':')).encode()
    frozen['lockSha256'] = hashlib.sha256(canonical).hexdigest()
    lock.write_text(json.dumps(frozen))
    run(cwd, binary, '--project-run', lock, 'inner.lab.length', stdin='7', error='disagrees')
    print('PASS independent Rust adapter, 2 installed units, reduced build, artifact identity and forged lock denial')


def check():
    cases = {
        'geography.validate_region': ({'country': 'US', 'region': 'US-CA'}, {'valid': True}),
        'pricing.allocate': ({'totalsMinor': [100, 200], 'discountMinor': 30}, {'totalsMinor': [90, 180]}),
        'pricing.quantity': ({'unitMinor': 1190, 'quantity': 3, 'scale': 2, 'taxBps': 1900},
                             {'totalMinor': 3570, 'taxMinor': 570, 'scale': 2}),
    }
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        external_provider(cwd)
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
