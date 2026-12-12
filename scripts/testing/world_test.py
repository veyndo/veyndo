#!/usr/bin/env python3
"""Rebuild business catalogues, replay whole markets and independently balance every ledger."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from testing.market_world import DESIGN, ROOT, Market, catalogue, design, replay  # noqa: E402
from world import compare, policy  # noqa: E402


class Worlds(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.spec = design(json.loads(DESIGN.read_text()))
        cls.books = [catalogue(json.loads(path.read_text()), cls.spec)
                     for path in sorted((ROOT / 'sdks/cli/examples/business').glob('*.json'))]

    def test_supply_payment_and_final_balances(self):
        for book in self.books:
            for horizon in (1, 30, 90, 365):
                spec = {**self.spec, 'days': horizon}
                world = Market(book, spec, spec['seeds'][0])
                reward = 0
                for _ in range(horizon):
                    obs, delta = world.step(policy(world.observe(), 'match'))
                    reward += delta
                trace = world.trace()
                self.assertEqual(replay(book, spec, trace), obs)
                self.assertEqual(obs['metrics']['orders'], obs['metrics']['returned'] + obs['metrics']['settled'])
                self.assertEqual(reward, sum(row['amountMinor'] for row in trace['ledger']))
                self.assertEqual(reward, obs['metrics']['contributionMinor'])
                stock = {sku: row['units'] for sku, row in book['offers'].items()}
                for row in trace['ledger']:
                    stock[row['sku']] += row['units']
                    self.assertGreaterEqual(stock[row['sku']], 0)
                self.assertEqual(stock, world.stock)
                self.assertFalse(world.queue)
                self.assertFalse(any(world.pending.values()))
                with self.assertRaises(ValueError):
                    world.step({})
                trace['result']['metrics']['orders'] += 1
                with self.assertRaises(ValueError):
                    replay(book, spec, trace)
                self.assertEqual(world.reset(world.seed)['day'], 0)

    def test_cancel_guardrails_and_replay(self):
        model = Market(self.books[0], self.spec, self.spec['seeds'][0])
        for key, value in (('inferenceMinor', 1), ('live', True), ('interventions', -1), ('offers', {})):
            observation = model.reset(model.seed)
            self.assertNotIn('seed', observation)
            action = policy(observation, 'fixed')
            action[key] = value
            obs, delta = model.step(action)
            self.assertIsNone(delta)
            self.assertEqual(obs['reason'], 'policyViolation')
            self.assertFalse(model.trace()['eligible'])
            self.assertEqual(model.ledger, [])
        model.reset(model.seed)
        model.stop()
        with self.assertRaises(ValueError):
            model.step({})
        self.assertFalse(model.trace()['eligible'])

    def test_all_failed_payments_or_returns(self):
        for parameter in ('paymentFailureBps', 'returnBps'):
            spec = {**self.spec, 'paymentFailureBps': 0, parameter: 10000}
            model = Market(self.books[0], spec, spec['seeds'][0])
            while not model.stopped:
                model.step(policy(model.observe(), 'fixed'))
            self.assertEqual(model.metrics['settled'], 0)
            self.assertGreater(model.metrics['paymentFailures'] + model.metrics['returned'], 0)
            self.assertLessEqual(model.metrics['contributionMinor'], 0)

    def test_stock_shocks_are_reproducible_and_paired(self):
        spec = {**self.spec, 'stockShockBps': 7500}
        book = self.books[-1]
        model = Market(book, spec, spec['seeds'][0])
        starts = set()
        for seed in spec['seeds']:
            model.reset(seed)
            starts.add(tuple(model.stock.values()))
            self.assertEqual(model.stock, Market(book, spec, seed).stock)
            for sku, units in model.stock.items():
                item = book['offers'][sku]
                self.assertEqual((item['units']-units) % item['unitCount'], 0)
                self.assertGreaterEqual(4*units, item['units'])
        self.assertGreater(len(starts), 1)

    def test_comparison_and_insufficient_evidence(self):
        spec = {**self.spec, 'days': 30, 'seeds': self.spec['seeds'][:2]}
        report = compare(self.books[0], spec)
        self.assertEqual(report, compare(deepcopy(self.books[0]), spec))
        self.assertEqual(report['syntheticDirection'], 'inconclusive')
        self.assertIsNone(report['pairedBootstrap95Minor'])
        self.assertFalse(report['liveEvidence'])
        with self.assertRaises(ValueError):
            design({**spec, 'seeds': [4, 4]})


if __name__ == '__main__':
    unittest.main()
