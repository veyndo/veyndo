"""Negative controls for CI evidence provenance, freshness and raw output."""
import json
import subprocess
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

    def test_recheck_pinned_report_against_live_build_and_project(self):
        meta = dict(commit='b' * 40, environment='isolated', projectDigest='c' * 64)
        with tempfile.TemporaryDirectory() as temp, patch.object(ci, 'clean_head', return_value=meta['commit']):
            root = Path(temp)
            for name in ci.SUITES:
                ci.record(root, name, [sys.executable, '-c', f'print("PASS {name}")'], meta)
            manifest = ci.collect(root, meta)
            (root / 'manifest.json').write_bytes(manifest)
            pin = ci.sha(manifest)
            args = (Path('veyndo'), 'https://staging.example.test', 'isolated')
            active = dict(status='Verified', reasons=[], commit=meta['commit'], projectDigest=meta['projectDigest'],
                          recovery=dict(openObligations=31, canSwitchVersionSafely=False))
            with patch.object(ci.subprocess, 'run') as cli:
                with self.assertRaises(ValueError):
                    ci.verify(root, meta, '0' * 64, *args)
                cli.assert_not_called()
                cli.return_value.stdout = json.dumps({'release': active})
                report = ci.verify(root, meta, pin, *args)
                self.assertEqual(report['manifestSha256'], pin)
                self.assertEqual(report['openObligations'], 31)
                self.assertIs(report['canSwitchVersionSafely'], False)

                def replace_manifest(*args, **kwargs):
                    (root / 'manifest.json').write_bytes(manifest + b' ')
                    return cli.return_value

                cli.side_effect = replace_manifest
                with self.assertRaisesRegex(ValueError, 'changed'):
                    ci.verify(root, meta, pin, *args)
                cli.side_effect = None
                (root / 'manifest.json').write_bytes(manifest)
                self.assertEqual(cli.call_args.args[0][-4:],
                                 ['--expect-commit', meta['commit'], '--expect-project', meta['projectDigest']])
                for change in (dict(status='Unverified'), dict(reasons=['expired']), dict(recovery=None),
                               dict(recovery=dict(openObligations=31, canSwitchVersionSafely=True)),
                               dict(recovery=dict(openObligations=False, canSwitchVersionSafely=True)),
                               dict(commit='a' * 40), dict(projectDigest='a' * 64)):
                    cli.return_value.stdout = json.dumps({'release': {**active, **change}})
                    with self.assertRaises(ValueError):
                        ci.verify(root, meta, pin, *args)
                cli.side_effect = subprocess.CalledProcessError(10, ['veyndo'])
                with self.assertRaises(subprocess.CalledProcessError):
                    ci.verify(root, meta, pin, *args)
                cli.reset_mock()
                receipt = root / 'checkout.json'
                before = receipt.read_text()
                for bad in (before.replace('"exitCode": 0', '"exitCode": false'),
                            '{"exitCode": 1,' + before[1:], '{"other": 1,' + before[1:]):
                    receipt.write_text(bad)
                    with self.assertRaises(ValueError):
                        ci.collect(root, meta)
                receipt.write_text(before)
                (root / 'checkout.log').write_text('PASS replacement')
                with self.assertRaises(ValueError):
                    ci.verify(root, meta, pin, *args)
                cli.assert_not_called()

    def test_reject_incomplete_jobs(self):
        for log in (b'', b'PASS ', b'SKIP one\nPASS two', b'FAIL',
                    b'PASS one\n  SKIP two', b'PASS one\n\x1b[31mFAIL two\x1b[0m'):
            with self.assertRaises(ValueError):
                ci.counts(log)


if __name__ == '__main__':
    unittest.main()
