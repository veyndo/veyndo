#!/usr/bin/env python3
"""The page verifier with its builder in one container: the builder gets an empty network and no key, and nothing runs without it."""
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
KEY = 'synthetic-key-of-this-test-0123456789'
# Records how the builder would be started and stands for a kernel that refuses.
UNSHARE = '''#!/bin/sh
echo "$*" > "$RECORD"
env | grep -c SIGNING >> "$RECORD"
echo 'unshare: unshare failed: Operation not permitted' >&2
exit 1
'''


class OneContainer(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def run_both(self, **settings):
        node = shutil.which('node')
        env = {'PATH': str(self.folder), 'RECORD': str(self.folder / 'record'), 'GLASS_BUILD_SOCKET': str(self.folder / 'build.sock'),
               'GLASS_QA_BASE': 'http://127.0.0.1:9', 'GLASS_QA_SIGNING_KEY': KEY, 'HOME': os.environ['HOME'], **settings}
        # Linux finds /bin/sh by the first line of the recorder; the PATH holds nothing but the recorder and its two tools.
        for tool in ('env', 'grep'):
            if not (self.folder / tool).exists():
                (self.folder / tool).symlink_to(shutil.which(tool))
        return subprocess.run([node, ROOT / 'scripts/glass/verifier.mjs', '--both'], env=env, text=True, capture_output=True, timeout=60)

    def recorder(self):
        (self.folder / 'unshare').write_text(UNSHARE)
        (self.folder / 'unshare').chmod(0o700)

    def test_a_refusing_kernel_ends_everything_and_the_builder_never_sees_the_key(self):
        self.recorder()
        ended = self.run_both()
        self.assertEqual(ended.returncode, 1)
        self.assertIn('this host lets no program give up its network', ended.stderr)
        self.assertNotIn(KEY, ended.stdout + ended.stderr)
        command, keys = (self.folder / 'record').read_text().splitlines()
        self.assertIn('--user --map-current-user --net -- ', command)
        self.assertTrue(command.endswith('verifier.mjs --build'), command)
        self.assertEqual(keys, '0')

    def test_a_missing_program_is_named(self):
        ended = self.run_both()
        self.assertEqual(ended.returncode, 1)
        self.assertIn('unshare cannot be started (ENOENT)', ended.stderr)

    def test_the_key_is_checked_before_a_builder_starts(self):
        self.recorder()
        ended = self.run_both(GLASS_QA_SIGNING_KEY='short')
        self.assertEqual(ended.returncode, 1)
        self.assertIn('GLASS_QA_SIGNING_KEY is missing or shorter', ended.stderr)
        self.assertFalse((self.folder / 'record').exists())


if __name__ == '__main__':
    unittest.main()
