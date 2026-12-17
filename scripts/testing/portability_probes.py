"""Reproduce declaration probes from exact upstream blobs. No PHP execution or downloaded packages."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
# Local paths relative to Shopware's plugin, plugins/woocommerce, and app/code/Magento/GiftMessage.
SOURCES = {
    'shopware': {'composer.json': 'a0bc2fddce15f11f8489e7d96461215648c8a26e',
                 'src/Resources/config/config.xml': '83cc364166697933ad4142fdb5db433e825b3615'},
    'woocommerce': {'woocommerce.php': '4fbcba9ac3e9a26629a39ad2aef60774fd79566b',
                    'includes/admin/settings/class-wc-settings-products.php': 'b05862997fc69d861c6435608a2305eb3ce1ef53'},
    'magento': {'registration.php': '2771a3170a7cd4acccc918301cf5e4b36fa77047',
                'etc/module.xml': '8a895de13e215c1730841bd44ac8e0a15f4ceefa',
                'etc/adminhtml/system.xml': 'bea5a14b5c1f5b43c498cb6ad162fad8ff7dd72c'},
}
# Independently stated normalized field types. A selection stored as arbitrary text is a difference.
FIELDS = {'shopware': {'allow_unencrypted_webhook_traffi': (False, 1)},
          'woocommerce': {'woocommerce_manage_stock': (True, 'invalid'),
                          'woocommerce_weight_unit': ('kg', 'unknown_unit')},
          'magento': {'allow_order': (True, 'invalid'), 'allow_items': (False, 1)}}


def cases(platform, tree):
    tests = []
    for key, (valid, invalid) in FIELDS[platform].items():
        for accepted, value in [(True, valid), (False, invalid)]:
            expected = {'accepted': accepted}
            if accepted:
                expected['visible'] = {key: value}
            tests.append({'id': f'{key}.{accepted}', 'node': 'config.card:card', 'target': 'settings.'+key,
                          'input': {key: value}, 'expected': expected})
    return {'format': 'veyndo.comparison/1', 'sourceTree': tree, 'permissions': [], 'cases': tests}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('checkout', type=Path)
    parser.add_argument('platform', choices=SOURCES)
    parser.add_argument('upstream', type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as name:
        work = Path(name)
        package = work / args.platform
        for path, sha in SOURCES[args.platform].items():
            data = (args.upstream / path).read_bytes()
            if hashlib.sha1(f'blob {len(data)}\0'.encode() + data).hexdigest() != sha:
                raise ValueError(f'Upstream file differs from the recorded revision: {path}')
            destination = package / path
            destination.parent.mkdir(exist_ok=True, parents=True)
            destination.write_bytes(data)
        out = work / 'generated'
        subprocess.run([sys.executable, ROOT/'scripts/portability.py', args.checkout, package, out],
                       check=True, stdout=subprocess.DEVNULL, timeout=60)
        origin = json.loads((out/'origin.json').read_text())
        origin['scope'] = 'settingsProjection'
        (out/'origin.json').write_text(json.dumps(origin))
        (out/'cases.json').write_text(json.dumps(cases(args.platform, origin['tree'])))
        report = json.loads(subprocess.check_output([ROOT/'target/debug/veyndo', '--commerce', 'compare',
                            *[out/(key+'.json') for key in ('origin','plan','manifest','cases')]], timeout=30))
        print(json.dumps(report, sort_keys=True))
        if not report['casesMatch'] or report['unresolved']:
            raise SystemExit(10)


if __name__ == '__main__':
    main()
