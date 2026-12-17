#!/usr/bin/env python3
"""Read external packages through a trusted TRANSCEND checkout. Execute only the native offline checker."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def convert(checkout, package, fixture):
    # The explicitly selected compiler is trusted code. Package paths never join sys.path.
    sys.path.insert(0, str(checkout.resolve(strict=True)))
    from zx import platforms, source, surfaces, veyndo
    from zx.decompile import decompile
    from zx.ir import tree_digest

    if Path(veyndo.__file__).resolve().parent != checkout.resolve() / 'zx':
        raise ValueError('Unexpected TRANSCEND installation')
    if fixture:
        files = {path: value.encode() for path, value in json.loads(package.read_text()).items()}
        name = package.stem
    else:
        name, files, _ = source.load(str(package))
    platform = platforms.detect(files)
    if not platform:
        raise ValueError('Unknown source package')
    origin = {'platform': platform.key, 'tree': tree_digest(files), 'synthetic': fixture}
    if platform.key in ('woocommerce', 'magento2'):
        # Only the neutral settings projection can travel without the original compatibility host.
        model = platform.surfaces(files)
        config = surfaces.shopware_config_xml(model)
        if not config:
            raise ValueError('No portable settings. A separate compatibility host is required')
        app = 'WooProjection' if platform.key == 'woocommerce' else 'MagentoProjection'
        app += origin['tree'][:10]
        files = {'manifest.xml': surfaces.app_manifest(app, app, 'Imported settings').encode(),
                 'Resources/config/config.xml': config.encode()}
        origin['scope'] = 'settingsProjection'
    else:
        origin['scope'] = 'packageGraph'
    graph = decompile(files, name)
    manifest, steps = veyndo.convert(graph)
    plan = {'app': manifest['id'], 'summary': veyndo.summarise(steps),
            'ruleViolations': veyndo.validate(manifest), 'steps': steps}
    return {'origin': origin, 'plan': plan, 'manifest': manifest}


def write(path, document):
    with path.open('x') as out:
        json.dump(document, out, sort_keys=True, indent=2)
        out.write('\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path)
    parser.add_argument('source', type=Path)
    parser.add_argument('destination', type=Path)
    parser.add_argument('--fixture', action='store_true', help='read an inert JSON map of source files')
    parser.add_argument('--cases', type=Path, help='independent observations in the native conformance format')
    args = parser.parse_args()
    bundle = convert(args.checkout, args.source, args.fixture)
    folder = args.destination
    folder.mkdir()
    for key in ('origin', 'plan', 'manifest'):
        write(folder / (key + '.json'), bundle[key])
    if not args.cases:
        print(json.dumps({'origin': bundle['origin'], 'summary': bundle['plan']['summary'], 'tested': False}))
        return
    cases = json.loads(args.cases.read_text())
    write(folder / 'cases.json', cases)
    args = [ROOT / 'target/debug/veyndo', '--commerce', 'compare',
            *[folder / (key+'.json') for key in ('origin', 'plan', 'manifest', 'cases')]]
    report = json.loads(subprocess.check_output(args, timeout=30))
    report['compilerSha256'] = hashlib.sha256(Path(sys.modules['zx.veyndo'].__file__).read_bytes()).hexdigest()
    write(folder / 'comparison.json', report)
    print(json.dumps(report))
    if not report['casesMatch'] or report['unresolved']:
        raise SystemExit(10)


if __name__ == '__main__':
    main()
