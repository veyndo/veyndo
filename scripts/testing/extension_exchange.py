#!/usr/bin/env python3
"""Exercise two synthetic publishers, a static registry and an independent reviewer via public binaries."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
SERVER = ROOT / 'target/debug/veyndo'
CLIENT = ROOT / 'sdks/cli/target/debug/veyndo'
EXAMPLE = ROOT / 'sdks/cli/examples/commerce/extension.json'


def run(*args, stdin=b'', status=0):
    result = subprocess.run(args, input=stdin, capture_output=True, timeout=30)
    if result.returncode != status:
        raise RuntimeError(f'{args} expected {status}, got {result.returncode}: {result.stderr[:500]!r}')
    return json.loads(result.stdout) if not status else None


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')
    return path


def read(path):
    return json.loads(path.read_bytes())


def exchange(root):
    # These deterministic signing keys are PUBLIC test vectors. Never trust them in a shop.
    request = read(EXAMPLE)
    modules = request.pop('modules')
    modules[0]['id'] = 'warehouse_dispatch'
    request['modules'] = []
    original = write(root / 'request.json', request)
    trust = {}
    packages = []
    for module in modules:
        publisher = module['id'].split('_')[0]
        source = write(root / f'{publisher}.json', module)
        meta = write(root / f'{publisher}.metadata.json', {
            'publisher': publisher, 'keyId': 'example', 'license': 'LicenseRef-Veyndo-SUL-1.0',
            'host': '>=0.1.0, <2', 'upgradeNotes': 'Public conformance vector. Never use these keys in a shop.'
        })
        key = hashlib.sha256(f'Veyndo public fixture {publisher}'.encode()).digest()
        signed = run(SERVER, '--commerce', 'sign', source, meta, stdin=base64.b64encode(key))
        trust.update(signed['publisherKeys'])
        packages.append(write(root / f'{publisher}.signed.json', signed))
    keys = write(root / 'test-keys.json', trust)
    cli = [CLIENT, 'commerce', 'mirror']
    snapshot = root / 'mirror.json'
    build = run(*cli, 'build', '--output', snapshot, '--keys', keys, *packages)
    search = run(*cli, 'search', snapshot, '--keys', keys)
    rows = search['sources']
    if (len(rows) != 2 or not search['provenanceChecked'] or search['admissionChecked']
            or 'publisherKeys' in snapshot.read_text() or build['published']):
        raise ValueError('Wrong mirror trust boundary')
    pins = {row['port']: row['pin'] for row in rows}
    selector = run(*cli, 'search', '-', '--keys', keys, '--port', 'logistics.dispatch',
                   '--publisher', 'warehouse', stdin=snapshot.read_bytes())
    if (len(selector['sources']) != 1 or selector['sources'][0]['consumes'] != modules[0]['consumes']
            or selector['sources'][0]['pin'] != pins['logistics.dispatch']):
        raise ValueError('Cannot discover the consumer or its required port')

    def pull(base, out, *digests, status=0, trusted=keys, catalogue=snapshot):
        return run(*cli, 'pull', catalogue, '--keys', trusted, '--request', base, '--output', out,
                   *(part for pin in digests for part in ('--pin', pin)), status=status)

    locked = root / 'locked.json'
    pull(original, locked, *pins.values())
    resolved = run(SERVER, '--commerce', 'resolve', locked, keys)
    write(root / 'review.json', resolved)
    if (not resolved['ready'] or resolved['installed'] or resolved['published']
            or resolved['lock']['order'] != ['collective_quality', 'warehouse_dispatch']
            or not all(row['origin']['kind'] == 'registry' for row in resolved['modules'])
            or read(locked)['checks'] != request['checks']):
        raise ValueError('Host did not reconstruct and test the requested dependency graph')

    with TemporaryDirectory() as tmp:
        folder = Path(tmp)
        copy, denied = folder / 'reverse.json', folder / 'denied.json'
        run(*cli, 'build', '--output', copy, '--keys', keys, *reversed(packages))
        if copy.read_bytes() != snapshot.read_bytes():
            raise ValueError('Mirror depends on filesystem order')
        run(*cli, 'build', '--output', denied, '--keys', keys, packages[0], packages[0], status=6)
        for publisher in trust:
            other = write(folder / 'revoked.json', {k: v for k, v in trust.items() if k != publisher})
            run(*cli, 'search', snapshot, '--keys', other, status=6)
            run(SERVER, '--commerce', 'resolve', locked, other, status=2)
        for name in ('source', 'metadata', 'manifestSignature', 'contractSignature', 'signature'):
            bad = read(snapshot)
            entry = bad['bundles'][0]
            if name == 'source':
                entry['source']['agentRead'] = not entry['source']['agentRead']
            elif name == 'metadata':
                entry['metadata']['license'] = 'changed'
            else:
                entry[name] = 'AAAA'
            run(*cli, 'search', '-', '--keys', keys, stdin=json.dumps(bad).encode(), status=6)
        pull(original, denied, '0' * 64, status=6)
        pull(original, denied, *pins.values(), *pins.values(), status=6)
        pull(original, locked, *pins.values(), status=6)
        sealed = write(folder / 'sealed.json', dict(request, ticket='sealed'))
        pull(sealed, denied, *pins.values(), status=6)
        changed = write(folder / 'changed.json', dict(request, modules=[dict(modules[0], title='Another')]))
        pull(changed, denied, *pins.values(), status=6)
        # Separate distribution channels, neither of which has the other publisher's sources.
        single = folder / 'one.json'
        second = folder / 'two.json'
        run(*cli, 'build', '--output', single, '--keys', keys, packages[0])
        run(*cli, 'build', '--output', second, '--keys', keys, packages[1])
        partial = folder / 'partial.json'
        pull(original, partial, pins['logistics.dispatch'], catalogue=single)
        # Only the consumer has been discovered so far. Restrict its test set to that port.
        doc = read(partial)
        doc['checks'] = [test for test in doc['checks'] if test['port'] == 'logistics.dispatch']
        missing = run(SERVER, '--commerce', 'resolve', write(folder / 'missing.json', doc), keys)
        if missing['ready'] or not missing['gaps']:
            raise ValueError('Missing signed dependency did not block the review')
        combined = folder / 'combined.json'
        pull(partial, combined, pins['supply.quality'], catalogue=second)
        replay = run(SERVER, '--commerce', 'resolve', combined, keys)
        if combined.read_bytes() != locked.read_bytes() or replay != resolved or denied.exists():
            raise ValueError('Independent sources changed the dependency graph or leaked a partial output')
    return {'snapshot': build['snapshot'], 'sources': pins, 'order': resolved['lock']['order'],
            'checks': len(request['checks']), 'readyForReview': resolved['ready'],
            'syntheticPublishers': True, 'installed': False, 'published': False}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--build', action='store_true', help='Build the two locked Rust workspaces first')
    parser.add_argument('--output', type=Path, help='New directory for public test vectors and the review')
    args = parser.parse_args()
    if args.build:
        for workspace in (ROOT, ROOT / 'sdks/cli'):
            subprocess.run(['cargo', 'build', '--locked', '--bin', 'veyndo'], cwd=workspace, check=True)
    with TemporaryDirectory() as temporary:
        destination = args.output or Path(temporary)
        if args.output:
            destination.mkdir(mode=0o700)
        print(json.dumps(exchange(destination), indent=2))
