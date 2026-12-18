"""Negative controls for CI evidence provenance, freshness and raw output."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import release_evidence as ci


class Evidence(unittest.TestCase):
    def test_only_complete_distinct_reports(self):
        meta = dict(commit='b' * 40, environment='isolated', projectDigest='c' * 64)
        with tempfile.TemporaryDirectory() as temp, patch.object(ci, 'clean_head', return_value=meta['commit']):
            root = Path(temp)
            with self.assertRaises(FileNotFoundError):
                ci.collect(root, meta)
            for name in ci.SUITES:
                ci.record(root, name, [sys.executable, '-c', f'print("PASS {name}")'], meta)
            self.assertEqual(len(json.loads(ci.collect(root, meta))), len(ci.SUITES))
            with self.assertRaises(ValueError):
                ci.collect(root, dict(meta, environment='another'))
            (root / 'providers.log').write_text('PASS replacement')
            with self.assertRaises(ValueError):
                ci.collect(root, meta)

    def test_reject_incomplete_jobs(self):
        for log in (b'', b'PASS ', b'SKIP one\nPASS two', b'FAIL'):
            with self.assertRaises(ValueError):
                ci.counts(log)


if __name__ == '__main__':
    unittest.main()
