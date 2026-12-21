"""Reject skipped V5 phases, missing anti-shortcut proof fields, test-only callers, tampered SHA-256 digests, unwithdrawn V2 claims, and missing V3/V4 archives."""
from pathlib import Path
import copy
import hashlib
import importlib.util
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('plan', Path(__file__).resolve().parents[1] / 'commerce_plan.py')
plan = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plan)


class MasterplanV5Tests(unittest.TestCase):
    def setUp(self):
        self.phases = plan.read_plan()
        self.proof = 'docs/evidence/architecture-v2/README.md'
        self.sha = hashlib.sha256((plan.ROOT / self.proof).read_bytes()).hexdigest()
        self.commit = 'e14448e1121f9339f1313e442ec26e2ecf0dbcde'
        self.record = dict(
            gain='fixture',
            existingOwner='src/project.rs',
            productionCaller='src/bootstrap.rs',
            implementation='src/project.rs',
            proof=self.proof,
            realVerification='cargo test -p veyndo --bin veyndo project::',
            negativeControl='rejects altered lock hash',
            honestScope='fixture only; no live PSP/LLM/E2B claims',
        )
        self.gate_record = dict(
            self.record,
            commit=self.commit,
            postgresVersion='17.11',
            proofSha256=self.sha,
        )
        self.state = dict(
            version=5,
            baselineCommit=self.commit,
            v2HistoricalWithdrawn=True,
            v3FrozenArchive='docs/evidence/architecture-v3/v3-progress.json',
            v4FrozenArchive='docs/evidence/architecture-v4/v4-progress.json',
            gates={},
            current={},
            blocker=None,
        )

    def test_masterplan_parse_rejects_missing_phase(self):
        original = plan.PLAN
        self.addCleanup(setattr, plan, 'PLAN', original)
        with tempfile.TemporaryDirectory() as tmp:
            plan.PLAN = Path(tmp)
            text = (original / 'MASTERPLAN.md').read_text(encoding='utf-8')
            (plan.PLAN / 'MASTERPLAN.md').write_text(text.replace('P6', 'PX'), encoding='utf-8')
            with self.assertRaises(ValueError):
                plan.read_plan()

    def test_phase_gate_order(self):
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
        self.assertIsNone(plan.validate(self.phases, self.state))

    def test_anti_shortcut_proof_fields_reject_half_baked_claims(self):
        missing_owner = copy.deepcopy(self.state)
        bad_rec = dict(self.record)
        bad_rec.pop('existingOwner')
        missing_owner['current']['P0_CI_CONTRACT_SYNC'] = bad_rec
        with self.assertRaisesRegex(ValueError, 'missing existingOwner'):
            plan.validate(self.phases, missing_owner)

        missing_neg = copy.deepcopy(self.state)
        bad_rec2 = dict(self.record, negativeControl='   ')
        missing_neg['current']['P0_CI_CONTRACT_SYNC'] = bad_rec2
        with self.assertRaisesRegex(ValueError, 'missing negativeControl'):
            plan.validate(self.phases, missing_neg)

        test_caller = copy.deepcopy(self.state)
        test_caller['current']['P0_CI_CONTRACT_SYNC'] = dict(
            self.record,
            productionCaller='frontend/tests/unit/headless-glass.test.tsx',
        )
        with self.assertRaisesRegex(ValueError, 'cannot be a test file'):
            plan.validate(self.phases, test_caller)

    def test_tampered_and_skipped_claims_fail_closed(self):
        skipped = copy.deepcopy(self.state)
        skipped['gates']['P1'] = dict(
            gate='V5_G1',
            delivered=dict.fromkeys(self.phases['P1']['items'], self.record),
            integrated=self.gate_record,
            remaining=[],
        )
        with self.assertRaisesRegex(ValueError, 'No skipped'):
            plan.validate(self.phases, skipped)

        bad_sha = copy.deepcopy(self.state)
        bad_gate = dict(self.gate_record, proofSha256='0' * 64)
        bad_sha['gates']['P0'] = dict(
            gate='V5_G0',
            delivered=dict.fromkeys(self.phases['P0']['items'], self.record),
            integrated=bad_gate,
            remaining=[],
        )
        with self.assertRaisesRegex(ValueError, 'proofSha256 mismatch'):
            plan.validate(self.phases, bad_sha)

        unwithdrawn = copy.deepcopy(self.state)
        unwithdrawn['v2HistoricalWithdrawn'] = False
        with self.assertRaisesRegex(ValueError, 'withdrawn'):
            plan.validate(self.phases, unwithdrawn)

        missing_v4 = copy.deepcopy(self.state)
        missing_v4['v4FrozenArchive'] = 'docs/evidence/architecture-v4/does-not-exist.json'
        with self.assertRaisesRegex(ValueError, 'Missing archive'):
            plan.validate(self.phases, missing_v4)


if __name__ == '__main__':
    unittest.main()
