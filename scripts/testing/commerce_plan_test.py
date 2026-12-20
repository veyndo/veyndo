"""Reject skipped V3 phases, tampered gate SHA-256 digests, unwithdrawn V2 claims, and missing adversarial cases."""
from pathlib import Path
import copy
import hashlib
import importlib.util
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('plan', Path(__file__).resolve().parents[1] / 'commerce_plan.py')
plan = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plan)


class MasterplanV3Tests(unittest.TestCase):
    def setUp(self):
        self.phases = plan.read_plan()
        self.proof = 'docs/evidence/architecture-v2/README.md'
        self.sha = hashlib.sha256((plan.ROOT / self.proof).read_bytes()).hexdigest()
        self.commit = 'f78ede2ebb684327d9949e573c3cb7772628d2ba'
        self.record = dict(
            gain='fixture',
            implementation='src/project.rs',
            caller='src/bootstrap.rs',
            proof=self.proof,
        )
        self.gate_record = dict(
            self.record,
            commit=self.commit,
            postgresVersion='17.11',
            proofSha256=self.sha,
        )
        self.adv_record = dict(self.record, commit=self.commit)
        self.state = dict(
            version=3,
            baselineCommit=self.commit,
            v2HistoricalWithdrawn=True,
            gates={},
            current={},
            adversarial={},
            blocker=None,
        )

    def test_masterplan_parse_rejects_missing_phase(self):
        original = plan.PLAN
        self.addCleanup(setattr, plan, 'PLAN', original)
        with tempfile.TemporaryDirectory() as tmp:
            plan.PLAN = Path(tmp)
            text = (original / 'MASTERPLAN.md').read_text(encoding='utf-8')
            (plan.PLAN / 'MASTERPLAN.md').write_text(text.replace('Phase4', 'PhaseX'), encoding='utf-8')
            with self.assertRaises(ValueError):
                plan.read_plan()

    def test_phase_gate_order_and_adversarial_requirements(self):
        for phase_id in plan.ORDER:
            self.assertEqual(plan.validate(self.phases, self.state), phase_id)
            items = self.phases[phase_id]['items']
            self.state['current'] = dict.fromkeys(items, self.record)
            self.assertEqual(plan.validate(self.phases, self.state), phase_id)
            delivered = self.state['current']
            self.state['current'] = {}
            self.state['gates'][phase_id] = dict(
                gate=self.phases[phase_id]['gate'],
                delivered=delivered,
                integrated=self.gate_record,
                remaining=[],
            )
            if phase_id == 'Phase4':
                with self.assertRaisesRegex(ValueError, 'A1..A5'):
                    plan.validate(self.phases, self.state)
                self.state['adversarial'] = dict.fromkeys(plan.ADVERSARIAL, self.adv_record)
        self.assertIsNone(plan.validate(self.phases, self.state))

    def test_tampered_and_skipped_claims_fail_closed(self):
        skipped = copy.deepcopy(self.state)
        skipped['gates']['Phase1'] = dict(
            gate='G1',
            delivered=dict.fromkeys(self.phases['Phase1']['items'], self.record),
            integrated=self.gate_record,
            remaining=[],
        )
        with self.assertRaisesRegex(ValueError, 'No skipped'):
            plan.validate(self.phases, skipped)

        bad_sha = copy.deepcopy(self.state)
        bad_gate = dict(self.gate_record, proofSha256='0' * 64)
        bad_sha['gates']['Phase0'] = dict(
            gate='G0',
            delivered=dict.fromkeys(self.phases['Phase0']['items'], self.record),
            integrated=bad_gate,
            remaining=[],
        )
        with self.assertRaisesRegex(ValueError, 'proofSha256 mismatch'):
            plan.validate(self.phases, bad_sha)

        unwithdrawn = copy.deepcopy(self.state)
        unwithdrawn['v2HistoricalWithdrawn'] = False
        with self.assertRaisesRegex(ValueError, 'withdrawn'):
            plan.validate(self.phases, unwithdrawn)


if __name__ == '__main__':
    unittest.main()
