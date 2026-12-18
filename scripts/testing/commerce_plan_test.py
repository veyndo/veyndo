"""Reject skipped proofs, duplicate work, cross-proof credit and incomplete surface coverage."""
from pathlib import Path
import copy
import importlib.util
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('plan', Path(__file__).resolve().parents[1] / 'commerce_plan.py')
plan = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plan)


class ProofTests(unittest.TestCase):
    def setUp(self):
        self.proofs, self.tasks = plan.read_plan()
        self.state = dict(current={}, reviews={}, blocker=None, coverage={})
        self.record = dict(gain='fixture', implementation='src/project.rs', caller='src/bootstrap.rs',
                           proof='docs/evidence/modular-commerce-a01.md')

    def test_architecture_progress_requires_a_separate_review(self):
        packages = {f'P{i:02}': dict(work=[], remaining='open') for i in range(11)}
        state = dict(architectureV2=packages)
        self.assertEqual(len(plan.master(state)[1]), 11)
        packages['P00'].update(work=[self.record], remaining='')
        with self.assertRaisesRegex(ValueError, 'independent review'):
            plan.master(state)
        packages['P00']['review'] = self.record
        with self.assertRaisesRegex(ValueError, 'separate review'):
            plan.master(state)
        report = dict(self.record, proof='docs/evidence/modular-commerce-p01.md')
        packages['P00']['review'] = report
        packages['P02'].update(work=[self.record], remaining='', review=report)
        with self.assertRaisesRegex(ValueError, 'cannot precede'):
            plan.master(state)

    def test_partition(self):
        root = plan.PLAN
        self.addCleanup(setattr, plan, 'PLAN', root)
        with tempfile.TemporaryDirectory() as tmp:
            plan.PLAN = Path(tmp)
            document = (root / 'README.md').read_text()
            for replacement in ('', 'N01 N01', 'N99'):
                (plan.PLAN / 'README.md').write_text(document.replace(' N01 ', f' {replacement} ', 1))
                with self.assertRaises(ValueError):
                    plan.read_plan()

    def test_review_order_and_coverage(self):
        for proof in plan.ORDER:
            self.assertEqual(plan.validate(self.proofs, self.state), proof)
            items = self.proofs[proof][1]
            self.state['current'] = dict.fromkeys(items, self.record)
            self.assertEqual(plan.validate(self.proofs, self.state), proof)
            records = self.state['current']
            self.state['current'] = {}
            self.state['reviews'][proof] = dict(delivered=records, integrated=self.record, remaining=[])
            if proof == 'P1.1a':
                with self.assertRaisesRegex(ValueError, '18'):
                    plan.validate(self.proofs, self.state)
                self.state['coverage'] = {f'{p}.{c}': dict(self.record, trace=f'{p}.{c}')
                                          for p in plan.CORE_PROFILES for c in plan.CHANNELS}
            if proof == 'P1.2':
                with self.assertRaisesRegex(ValueError, '36'):
                    plan.validate(self.proofs, self.state)
                self.state['coverage'] = {f'{p}.{c}': dict(self.record, trace=f'{p}.{c}')
                                          for p in plan.PROFILES for c in plan.CHANNELS}
            broken = copy.deepcopy(self.state)
            del broken['reviews'][proof]['delivered'][items[0]]
            with self.assertRaisesRegex(ValueError, 'complete scope'):
                plan.validate(self.proofs, broken)
        self.assertIsNone(plan.validate(self.proofs, self.state))

    def test_invalid_claims(self):
        for change in (dict(current={'A04': self.record}), dict(reviews={'P1.2': {}}),
                       dict(coverage={'D02.admin': self.record}), dict(current={'N01': {}})):
            with self.assertRaises(ValueError):
                plan.validate(self.proofs, {**self.state, **change})


if __name__ == '__main__':
    unittest.main()
