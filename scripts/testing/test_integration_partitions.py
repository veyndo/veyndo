"""Prove complete, disjoint outer-suite admission before parallel CI can pass."""
import copy
import json
from pathlib import Path
import unittest

from integration_partitions import MANUAL, partition, scheduled


class IntegrationPartitions(unittest.TestCase):
    def setUp(self):
        self.registry = json.loads(Path(__file__).with_name('suites.json').read_text())

    def test_every_registered_suite_runs_once_without_removing_nested_security_checks(self):
        actual = [suite for name in ('core', 'signed', 'pooler')
                  for suites in partition(self.registry, name).values() for suite in suites]
        expected = [suite for suites in scheduled(self.registry).values() for suite in suites]
        self.assertCountEqual(actual, expected)
        self.assertEqual(len(actual), len(set(actual)))
        self.assertEqual(partition(self.registry, 'signed')['providers'], ['signed_runtime'])
        self.assertEqual(partition(self.registry, 'pooler')['providers'],
                         ['signed_pooler', 'transaction_pooler'])
        self.assertIn('production_foundations', partition(self.registry, 'core')['providers'])

    def test_kernel_and_glass_gates_run_nightly_beside_the_pooler_and_cannot_be_dropped(self):
        gates = ['testing/eis_contract_suite', 'testing/model_algebra', 'testing/kernel_invariants',
                 'testing/recovery_and_release', 'testing/glass_browser_suite',
                 'testing/app_hook_programs', 'testing/app_release_reviews', 'testing/vendor_free_install',
                 'testing/glass_proposal_suite']
        self.assertEqual(partition(self.registry, 'pooler')['tooling'], gates)
        for gate in gates:
            self.assertTrue((Path(__file__).resolve().parents[1] / f'{gate}.py').is_file(), gate)
            tooling = [suite for suite in self.registry['tooling'] if suite != gate]
            with self.subTest(gate=gate), self.assertRaisesRegex(ValueError, gate):
                partition({**self.registry, 'tooling': tooling}, 'pooler')

    def test_manual_suites_are_registered_and_real_but_never_scheduled(self):
        manual = self.registry[MANUAL]
        self.assertEqual(manual, ['unknown_models', 'simulated_year_full'])
        for suite in manual:
            self.assertTrue((Path(__file__).resolve().parents[1] / f'{suite}.py').is_file(), suite)
            for name in ('core', 'signed', 'pooler'):
                parts = partition(self.registry, name)
                self.assertNotIn(MANUAL, parts)
                self.assertNotIn(suite, [s for suites in parts.values() for s in suites])
        # Each has a short relative that runs every night.
        for daily in ('unknown_models_check', 'simulated_year'):
            self.assertIn(daily, partition(self.registry, 'core')['providers'])
        with self.assertRaises(ValueError):
            partition({**self.registry, MANUAL: ['integration']}, 'core')

    def test_new_registered_suites_are_automatically_required_in_core(self):
        self.registry['providers'].append('new_provider')
        self.assertIn('new_provider', partition(self.registry, 'core')['providers'])

    def test_duplicate_missing_special_suite_unknown_partition_and_bad_registry_reject(self):
        for changed in (
            {**self.registry, 'http': self.registry['http'] + ['signed_runtime']},
            {**self.registry, 'providers': [s for s in self.registry['providers'] if s != 'signed_runtime']},
            {**self.registry, 'unknown': ['extra']},
            {**self.registry, 'http': ['../../unsafe']},
        ):
            with self.subTest(registry=changed), self.assertRaises(ValueError):
                partition(changed, 'core')
        with self.assertRaises(ValueError):
            partition(copy.deepcopy(self.registry), 'fast')


if __name__ == '__main__':
    unittest.main()
