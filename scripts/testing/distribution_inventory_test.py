#!/usr/bin/env python3
"""Check that release evidence stays attached to the exact package bytes and reports gaps explicitly."""
import base64
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import distribution_inventory as inventory


class DistributionEvidence(unittest.TestCase):
    def test_only_checksum_matching_archive_supplies_license_metadata(self):
        with TemporaryDirectory() as folder:
            cache = Path(folder)
            registry = cache / 'sample'
            registry.mkdir()
            path = registry / 'test-1.0.0.crate'
            toml = b'[package]\nname="test"\nversion="1.0.0"\nlicense="MIT"\n'
            with tarfile.open(path, 'w:gz') as archive:
                entry = tarfile.TarInfo('test-1.0.0/Cargo.toml')
                entry.size = len(toml)
                archive.addfile(entry, io.BytesIO(toml))
            row = dict(name='test', version='1.0.0', checksum=inventory.sha(path.read_bytes()))
            self.assertEqual(inventory.archive_license(cache, row)['declaredLicense'], 'MIT')
            self.assertEqual(inventory.archive_license(None, row), {})
            path.write_bytes(b'changed')
            self.assertEqual(inventory.archive_license(cache, row), {})

    def test_npm_integrity_and_alternate_top_level_folder(self):
        with TemporaryDirectory() as folder:
            cache = Path(folder)
            stream = io.BytesIO()
            data = b'{"name":"@types/sample","version":"1.0.0","license":"MIT"}'
            with tarfile.open(fileobj=stream, mode='w:gz') as archive:
                entry = tarfile.TarInfo('sample/package.json')
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
            digest = hashlib.sha512(stream.getvalue())
            key = digest.hexdigest()
            path = cache / 'sha512' / key[:2] / key[2:4] / key[4:]
            path.parent.mkdir(parents=True)
            row = dict(name='@types/sample', version='1.0.0',
                       checksum='sha512-' + base64.b64encode(digest.digest()).decode())
            path.write_bytes(stream.getvalue())
            self.assertEqual(inventory.npm_archive(cache, row)['archiveLicense'], 'MIT')
            path.write_bytes(b'changed')
            self.assertEqual(inventory.npm_archive(cache, row), {})

    def test_pins_are_not_replaced_by_available_versions(self):
        cargo = b'[[package]]\nname="inside"\nversion="1"\n[[package]]\nname="outside"\nsource="registry"\nversion="2"\n'
        packages = list(inventory.dependencies('Cargo.lock', cargo))
        self.assertEqual([(p['name'], p['version']) for p in packages], [('outside', '2')])
        lock = {'packages': {'': {}, 'node_modules/a/node_modules/@scope/b': {'version': '1.0'}}}
        npm = list(inventory.dependencies('demo/package-lock.json', json.dumps(lock).encode()))
        self.assertEqual(npm[0]['name'], '@scope/b')
        self.assertIsNone(npm[0]['declaredLicense'])
        with self.assertRaises(ValueError):
            list(inventory.dependencies('requirements.txt', b'coverage>=7\n'))

    def test_snapshot_drift_is_an_error(self):
        row = dict(path='vendor', commit='a' * 40, repository='vendor', files={'LICENSE': inventory.sha(b'permission')})
        lock = {'components': {'sample': row}}
        tracked = {'vendor/LICENSE': inventory.observe('vendor/LICENSE', 'a', b'permission')}
        self.assertEqual(inventory.components(lock, tracked)[0]['files'], 1)
        self.assertIn('imported:sample', tracked['vendor/LICENSE']['tags'])
        tracked['vendor/LICENSE']['sha256'] = '0' * 64
        with self.assertRaises(ValueError):
            inventory.components(lock, tracked)

    def test_non_code_inputs_are_visible(self):
        for name, tag in [('film.mp4', 'media'), ('assets.zip', 'inspectPayload'),
                          ('fixtures/geography.json', 'vendorOrDataset')]:
            self.assertIn(tag, inventory.observe(name, 'a', b'')['tags'])
        self.assertEqual(inventory.inputs('compose.yaml', b'  image: example:3\n')[0]['reference'], 'example:3')


if __name__ == '__main__':
    unittest.main()
