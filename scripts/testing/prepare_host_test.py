#!/usr/bin/env python3
"""The host configuration carries every key of a complete installation, stays private, is never overwritten and resolves in deploy/compose.yaml."""
import base64
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts/prepare_host.py'
KEYS = ('PLATFORM_SECRET_KEY', 'GLASS_QA_SIGNING_KEY', 'CONNECTOR_GATEWAY_TOKEN', 'CONNECTOR_SECRET_KEY')
NEW = ('--domain', 'commerce.example.test', '--admin-email', 'operator@example.test')


class PrepareHost(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.output = Path(folder.name) / 'private/host.conf'

    def run_script(self, *arguments):
        return subprocess.run([sys.executable, SCRIPT, *arguments, '--output', self.output], text=True, capture_output=True)

    def values(self):
        return dict(line.split('=', 1) for line in self.output.read_text().splitlines() if '=' in line and not line.startswith('#'))

    def test_new_configuration_is_private_complete_and_never_printed(self):
        done = self.run_script(*NEW)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(stat.S_IMODE(self.output.stat().st_mode), 0o600)
        values = self.values()
        self.assertTrue(all(len(values[key]) >= 44 for key in KEYS))
        self.assertEqual(len(base64.urlsafe_b64decode(values['CONNECTOR_SECRET_KEY'])), 32)
        int(values['PLATFORM_SECRET_KEY'], 16)
        self.assertFalse(any(values[key] in done.stdout for key in (*KEYS, 'PLATFORM_ADMIN_PASSWORD')))
        self.assertIn('Refusing to overwrite', self.run_script(*NEW).stderr)
        self.assertEqual(self.values(), values)

    def test_an_earlier_file_gets_only_the_missing_keys(self):
        self.output.parent.mkdir()
        self.output.write_text('DB_PASSWORD=older\nPLATFORM_SECRET_KEY=kept')
        done = self.run_script('--add-missing-keys')
        self.assertEqual(done.returncode, 0, done.stderr)
        values = self.values()
        self.assertEqual((values['DB_PASSWORD'], values['PLATFORM_SECRET_KEY']), ('older', 'kept'))
        self.assertTrue(all(values[key] for key in KEYS))
        self.assertEqual(stat.S_IMODE(self.output.stat().st_mode), 0o600)
        self.assertIn('already has every', self.run_script('--add-missing-keys').stdout)
        self.assertEqual(self.values(), values)

    def test_a_lost_key_is_not_replaced(self):
        self.output.parent.mkdir()
        self.output.write_text('CONNECTOR_SECRET_KEY=\n')
        done = self.run_script('--add-missing-keys')
        self.assertNotEqual(done.returncode, 0)
        self.assertIn('CONNECTOR_SECRET_KEY without a value', done.stderr)

    @unittest.skipUnless(shutil.which('docker'), 'Docker Compose resolves the file')
    def test_compose_refuses_a_missing_key_and_starts_the_complete_system(self):
        self.run_script(*NEW)
        command = ['docker', 'compose', '--env-file', self.output, '-f', ROOT / 'deploy/compose.yaml', 'config', '--format', 'json']
        env = {'PATH': os.environ['PATH'], 'HOME': os.environ['HOME']}
        services = json.loads(subprocess.check_output(command, env=env))['services']
        for name in ('commerce', 'connectors', 'page-builder', 'page-verifier'):
            self.assertIn(name, services)
        commerce = services['commerce']['environment']
        self.assertEqual(json.loads(commerce['APP_SERVICES']), {})
        self.assertEqual(services['page-builder']['network_mode'], 'none')
        self.assertNotIn('GLASS_QA_SIGNING_KEY', services['page-builder']['environment'])
        self.assertEqual(list(services['page-verifier']['networks']), ['pages'])
        for left, right, key in (('commerce', 'connectors', 'CONNECTOR_GATEWAY_TOKEN'), ('commerce', 'page-verifier', 'GLASS_QA_SIGNING_KEY')):
            self.assertEqual(services[left]['environment'][key], services[right]['environment'][key])
        complete = self.output.read_text()
        for key in KEYS:
            self.output.write_text('\n'.join(line for line in complete.splitlines() if not line.startswith(f'{key}=')))
            refused = subprocess.run(command, env=env, capture_output=True, text=True)
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn(key, refused.stderr)


if __name__ == '__main__':
    unittest.main()
