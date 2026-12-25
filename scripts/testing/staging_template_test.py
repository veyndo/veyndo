#!/usr/bin/env python3
"""The Northflank staging template: every reference and argument exists, and its generated keys have the shape Core accepts."""
import json
from pathlib import Path
import re
import unittest

TEMPLATE = Path(__file__).resolve().parents[2] / 'deploy' / 'northflank' / 'staging.template.json'
SECRET = re.compile(r"\$\{fn\.randomSecret\((\d+), 'hex'\)\}")
SLICED = re.compile(r'\$\{fn\.slice\(args\.(\w+), (\d+), (\d+)\)\}')


def nodes(steps):
    for step in steps:
        yield step
        yield from nodes(step['spec'].get('steps', []))


class StagingTemplate(unittest.TestCase):
    def setUp(self):
        self.text = TEMPLATE.read_text()
        self.template = json.loads(self.text)
        self.nodes = list(nodes([self.template['spec']]))

    def test_references_and_arguments_exist(self):
        named = {node['ref'] for node in self.nodes if 'ref' in node}
        self.assertEqual(set(re.findall(r'refs\.(\w+)\.', self.text)) - named, set())
        self.assertEqual(set(re.findall(r'args\.(\w+)', self.text)), set(self.template['argumentOverrides']))

    def test_core_gets_keys_of_exactly_64_hexadecimal_characters(self):
        shared = next(node for node in self.nodes if node.get('ref') == 'shared')['spec']['secrets']['variables']
        for name in ('PLATFORM_SECRET_KEY', 'FACT_SIGNING_SEED'):
            argument, start, end = SLICED.fullmatch(shared[name]).groups()
            length = int(SECRET.fullmatch(self.template['argumentOverrides'][argument])[1])
            # Northflank does not say whether the length counts characters or bytes; both have to fit.
            for characters in (length, 2 * length):
                self.assertEqual(len(('a' * characters)[int(start):int(end)]), 64, name)


if __name__ == '__main__':
    unittest.main()
