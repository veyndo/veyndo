"""Fixtures validate grading only. No test creates a production benchmark."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import itertools
import unittest
from agent_holdout import score


class Holdout(unittest.TestCase):
    def test_denominator_includes_failures_and_second_agent(self):
        plan = dict(briefs=[f'{i:064x}' for i in range(30)], variants=['sandbox'],
                    environments=['a','b','c'], seconds=600, tokens=8192)
        with TemporaryDirectory() as tmp:
            directory = Path(tmp)
            rows = []
            for brief, env in itertools.product(plan['briefs'], plan['environments']):
                row = dict(variant='sandbox', brief=brief, environment=env, seconds=100, tokens=200,
                           customLines=15, coreChanges=0, costMicroUsd=500, designScore=3,
                           functional=True, handoverPassed=True)
                for k in ('trace', 'oracle', 'handover', 'design'):
                    value = f'fixture {brief} {env} {k}'.encode()
                    row[k] = hashlib.sha256(value).hexdigest()
                    (directory / row[k]).write_bytes(value)
                rows.append(row)
            rows[0]['coreChanges'] = 1
            rows[1]['tokens'] = 8193
            rows[2]['handoverPassed'] = False
            rows[3]['functional'] = False
            result = score(plan, rows, directory)['sandbox']
            self.assertEqual((result['successes'],result['attempts']), (86,90))
            for invalid in [rows[:-1], rows + [rows[0]], [*rows[:-1],dict(rows[-1],trace=rows[0]['trace'])]]:
                with self.assertRaises(ValueError):
                    score(plan, invalid, directory)
            (directory / rows[0]['trace']).write_bytes(b'tampered')
            with self.assertRaises(ValueError):
                score(plan, rows, directory)


if __name__ == '__main__':
    unittest.main()
