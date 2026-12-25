#!/usr/bin/env python3
"""The Northflank staging template: every reference exists, and Northflank generates keys of the shape Core accepts."""
import json
from pathlib import Path
import re
import unittest

TEMPLATE = Path(__file__).resolve().parents[2] / 'deploy' / 'northflank' / 'staging.template.json'
SECRET = re.compile(r"\$\{fn\.randomSecret\((\d+), 'hex'\)\}")


def nodes(steps):
    for step in steps:
        yield step
        yield from nodes(step['spec'].get('steps', []))


class StagingTemplate(unittest.TestCase):
    def setUp(self):
        self.text = TEMPLATE.read_text()
        self.template = json.loads(self.text)
        self.nodes = list(nodes([self.template['spec']]))

    def test_references_exist(self):
        named = {node['ref'] for node in self.nodes if 'ref' in node}
        self.assertEqual(set(re.findall(r'refs\.(\w+)\.', self.text)) - named, set())

    def test_keys_are_generated_inside_a_secret_group(self):
        # Northflank evaluates the function inside a secret group, not in an argument override.
        self.assertNotIn('argumentOverrides', self.template)
        self.assertNotIn('args.', self.text)
        groups = [node['spec']['secrets']['variables'] for node in self.nodes if node['kind'] == 'SecretGroup']
        generated = {name: value for group in groups for name, value in group.items() if 'randomSecret' in value}
        self.assertEqual(len(generated), self.text.count('randomSecret'))
        for name, value in generated.items():
            self.assertGreaterEqual(int(SECRET.fullmatch(value)[1]), 24, name)

    def test_core_gets_keys_of_exactly_64_hexadecimal_characters(self):
        shared = next(node for node in self.nodes if node.get('ref') == 'shared')['spec']['secrets']['variables']
        for name in ('PLATFORM_SECRET_KEY', 'FACT_SIGNING_SEED'):
            self.assertEqual(int(SECRET.fullmatch(shared[name])[1]), 64, name)

    def test_every_job_names_the_image_it_runs(self):
        # Northflank drops an unknown field without a word: a job with the vcsData of a service has nothing to build.
        for job in (node['spec'] for node in self.nodes if node['kind'].endswith('Job')):
            self.assertNotIn('vcsData', job, job['name'])
            self.assertTrue({'vcs', 'internal', 'external'} & set(job['deployment']), job['name'])


if __name__ == '__main__':
    unittest.main()
