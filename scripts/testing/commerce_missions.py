#!/usr/bin/env python3
"""Exercise the mission worker with deterministic decision fixtures and native product pricing."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
EXAMPLES = ROOT / 'sdks/cli/examples'
SAMPLES = EXAMPLES / 'missions'


def read(name):
    return json.loads((SAMPLES / (name + '.json')).read_bytes())


def execute(mission, business, selected=None, denied=False):
    with TemporaryDirectory() as temp:
        path = Path(temp) / 'request.json'
        path.write_text(json.dumps(mission))
        args = [ROOT / 'target/debug/veyndo', '--commerce', 'mission', path,
                EXAMPLES / 'business' / f'{business}.json', ROOT / 'fixtures/demo-settings.json']
        if selected is not None:
            decisions = Path(temp) / 'decisions.json'
            decisions.write_text(json.dumps(selected))
            args.append(decisions)
        result = subprocess.run(args, cwd=ROOT, timeout=30, capture_output=True)
    if denied:
        if result.returncode != 2 or result.stdout:
            raise AssertionError('Malformed mission did not fail before reporting success')
        return
    if result.returncode:
        raise RuntimeError(result.stderr[:200])
    return json.loads(result.stdout)


class CommerceMissions(unittest.TestCase):
    def test_delegate_replay_and_caps(self):
        mission = read('sourcing')
        decisions = read('choices')
        observed = execute(mission, 'trade_roast', decisions)
        self.assertEqual(observed, execute(mission, 'trade_roast', decisions))
        self.assertTrue(observed['report']['passed'])
        self.assertEqual((observed['dispatched'], observed['decisionFixtures'], observed['restarts']), (9, 2, 11))
        self.assertFalse(observed['model'] or observed['database'] or observed['deadlineChecked'])
        self.assertNotIn('token', json.dumps(observed))
        steps = observed['report']['tasks']
        self.assertEqual([row['passed'] for row in steps], [False, True, True])
        self.assertEqual([row['attempts'][0]['evidence']['totalMinor'] for row in steps], ['34740', '12540', '12540'])
        self.assertFalse(observed['report']['published'] or observed['report']['purchased'])

    def test_cheap_first_choice_suppresses_child_and_its_decision(self):
        mission = read('sourcing')
        decisions = {'initial': {'choice': 'espresso'}}
        report = execute(mission, 'trade_roast', decisions)['report']
        self.assertTrue(report['passed'])
        self.assertEqual(report['tasks'][1]['state'], 'skipped')
        self.assertEqual((report['completed'], report['decisions']), (6, 1))
        # A skipped child is neither a success nor a failed outcome to delegate from.
        mission['tasks'][2]['when'] = {'alternative': False}
        report = execute(mission, 'trade_roast', decisions)['report']
        self.assertFalse(report['passed'])
        self.assertEqual(report['tasks'][2]['state'], 'skipped')
        self.assertEqual(report['unmet'], [['reorder']])

    def test_untrusted_models_cannot_add_steps_grants_or_claim_success(self):
        for result in ({'choice': 'payment'}, {'choice': 'mix', 'passed': True},
                       {'choice': 'mix', 'permissions': ['orders.write']}, {}):
            execute(read('sourcing'), 'trade_roast', dict(read('choices'), initial=result), denied=True)
        for key in ('maxCalls', 'maxDecisions'):
            mission = read('sourcing')
            mission['agents'][0][key] -= 1
            execute(mission, 'trade_roast', read('choices'), denied=True)
        execute(read('sourcing'), 'trade_roast', denied=True)

    def test_first_passing_and_negative_objective(self):
        furniture = read('furnishing')
        run = execute(furniture, 'studio_oak')['report']
        self.assertTrue(run['passed'])
        self.assertEqual([t['agent'] for t in run['tasks']], ['large', 'compact'])
        self.assertEqual([t['passed'] for t in run['tasks']], [False, True])
        rental = read('rental')
        refused = execute(rental, 'camera_exchange')['report']
        self.assertFalse(refused['passed'])
        self.assertEqual(refused['unmet'], [['pair']])
        option = rental['tasks'][0]['options'][0]
        cheap = deepcopy(option)
        cheap['id'] = 'one'
        cheap['action']['items'][0]['quantity'] = 1
        rental['tasks'][0]['options'].append(cheap)
        rental['agents'][0]['maxCalls'] = 6
        accepted = execute(rental, 'camera_exchange')['report']
        self.assertEqual(len(accepted['tasks'][0]['attempts']), 2)
        self.assertTrue(accepted['passed'])
        self.assertNotEqual(refused['digest'], accepted['digest'])
        cheap['action']['currency'] = 'USD'
        self.assertFalse(execute(rental, 'camera_exchange')['report']['passed'])


if __name__ == '__main__':
    unittest.main()
