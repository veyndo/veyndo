#!/usr/bin/env python3
"""The start script generates owner-only keys once, completes an older key file and refuses a missing key; Docker is replaced by a recorder."""
import os
from pathlib import Path
import stat
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
KEYS = ('DB_PASSWORD', 'PLATFORM_SECRET_KEY', 'CONNECTOR_SECRET_KEY', 'CONNECTOR_GATEWAY_TOKEN', 'GLASS_QA_SIGNING_KEY')
DOCKER = '''#!/bin/sh
[ "$*" != info ] || exit "${DOCKER_STOPPED:-0}"
echo "$*" >> "$RECORD"
case "$*" in
  "volume inspect "*) exit "${VOLUME_MISSING:-1}";;
  *" up "*) exit "${UP_STATUS:-0}";;
  *" ps "*) printf 'commerce|running|healthy\\n%s' "$OTHER";;
  *" logs "*) echo 'The page verifier does not start: GLASS_QA_SIGNING_KEY is missing';;
esac
'''


class TryScript(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        (self.folder / 'docker').write_text(DOCKER)
        (self.folder / 'docker').chmod(0o700)
        self.keys = self.folder / 'state/try.env'

    def run_script(self, *arguments, **settings):
        env = {'PATH': f'{self.folder}:{os.environ["PATH"]}', 'RECORD': str(self.folder / 'record'),
               'TRY_ENV_FILE': str(self.keys), 'HOME': os.environ['HOME'], 'OTHER': 'page-verifier|exited|\n', **settings}
        return subprocess.run([ROOT / 'scripts/try.sh', *arguments], env=env, text=True, capture_output=True, umask=0o022)

    def values(self):
        return dict(line.split('=', 1) for line in self.keys.read_text().splitlines() if '=' in line and not line.startswith('#'))

    def test_a_first_start_generates_every_key_for_the_owner_only_and_keeps_them(self):
        done = self.run_script()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(stat.S_IMODE(self.keys.stat().st_mode), 0o600)
        first = self.values()
        self.assertEqual(set(first), set(KEYS))
        self.assertEqual(len(set(first.values())), len(KEYS))
        self.assertTrue(all(len(value) >= 44 for value in first.values()))
        self.assertFalse(any(value in done.stdout + done.stderr for value in first.values()))
        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual(self.values(), first)
        self.assertIn('up -d --wait', (self.folder / 'record').read_text())

    def test_an_older_file_is_completed_once_and_keeps_its_password(self):
        self.keys.parent.mkdir()
        self.keys.write_text('DB_PASSWORD=older\n')
        self.assertEqual(self.run_script().returncode, 0)
        self.assertEqual((self.values()['DB_PASSWORD'], len(self.values())), ('older', len(KEYS)))
        self.assertEqual(stat.S_IMODE(self.keys.stat().st_mode), 0o600)

    def test_a_missing_key_refuses_the_start_by_name(self):
        self.run_script()
        complete = self.keys.read_text()
        for key in KEYS:
            for replacement in ('', f'{key}=\n'):
                self.keys.write_text(''.join(replacement if line.startswith(f'{key}=') else line
                                             for line in complete.splitlines(keepends=True)))
                (self.folder / 'record').unlink(missing_ok=True)
                done = self.run_script()
                self.assertEqual(done.returncode, 1)
                self.assertIn(f'has no {key}', done.stderr)
                self.assertFalse((self.folder / 'record').exists(), 'nothing may start without the key')

    def test_data_without_its_keys_is_not_started_with_new_ones(self):
        done = self.run_script(VOLUME_MISSING='0')
        self.assertEqual(done.returncode, 1)
        self.assertIn('Restore that file', done.stderr)
        self.assertFalse(self.keys.exists())

    def test_without_docker_nothing_is_generated(self):
        """A stopped Docker cannot say whether data exists, so new keys could lock that data out."""
        done = self.run_script(DOCKER_STOPPED='1')
        self.assertEqual(done.returncode, 1)
        self.assertIn('Docker does not answer', done.stderr)
        self.assertFalse(self.keys.exists())

    def test_a_service_that_does_not_run_fails_the_start_and_is_named(self):
        done = self.run_script(UP_STATUS='1')
        self.assertEqual(done.returncode, 1)
        self.assertIn('- page-verifier is exited', done.stderr)
        self.assertIn('GLASS_QA_SIGNING_KEY is missing', done.stderr)
        self.assertNotIn('- commerce is', done.stderr)
        self.assertNotIn('Open http', done.stdout)

    def test_an_image_that_cannot_be_loaded_fails_the_start_with_a_way_out(self):
        done = self.run_script(UP_STATUS='1', OTHER='')
        self.assertEqual(done.returncode, 1)
        self.assertIn('build the images yourself', done.stderr)
        self.assertNotIn('Open http', done.stdout)


if __name__ == '__main__':
    unittest.main()
