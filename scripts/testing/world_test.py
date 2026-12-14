#!/usr/bin/env python3
"""Rebuild business catalogues, replay whole markets and independently balance every ledger."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from testing.market_world import DESIGN, ROOT, Market, catalogue, design, replay  # noqa: E402
from testing.policy_search import optimise, source_id  # noqa: E402
from world import compare, policy, interval  # noqa: E402


class Worlds(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.spec = design(json.loads(DESIGN.read_text()))
        cls.books = [catalogue(json.loads(path.read_text()), cls.spec)
                     for path in sorted((ROOT / 'sdks/cli/examples/business').glob('*.json'))]

    def test_policy_holdout_feedback_and_cross_shop_refusal(self):
        source = json.loads((ROOT/'sdks/cli/examples/business/camera_exchange.json').read_text())
        spec = {**self.spec, 'days': 7}
        book = catalogue(source, spec)
        observation = {'shop':'example', 'currency':'EUR', 'source':source_id(source), 'written':False,
            'from':'2026-01-01', 'toExclusive':'2026-01-15', 'shopTotals':[{'period':'current','orders':1,'simulated':1}],
            'offers':[{'product':'body_f3', 'stock':1, 'minimum':1, 'reportedUnits':3}]}
        with self.assertRaises(ValueError):
            optimise(source, book, spec, interval, observation, 'example')
        for change in ({'shop':'other'}, {'source':'altered'}, {'offers':[]}, {'currency':'USD'},
                       {'offers':observation['offers']*2}, {'from':'2026-01-15'}):
            with self.assertRaises(ValueError):
                optimise(source, book, spec, interval, {**observation, **change}, 'example', True)
        report, candidate = optimise(source, book, spec, interval, observation, 'example', True)
        self.assertEqual(report['targetLots'], {'body_f3':3})
        self.assertFalse(set(report['trainingSeeds']) & {r['seed'] for r in report['validation']})
        self.assertEqual(len(report['validation']), 8)
        self.assertEqual(report['candidate'], source_id(candidate))
        self.assertEqual(candidate['offers'][0]['stock'], source['offers'][0]['stock'])
        self.assertFalse(report['published'])
        uncertain, unchanged = optimise(source, book, dict(spec, paymentFailureBps=10000), interval)
        self.assertEqual(uncertain['validation95Minor'], [0,0])
        self.assertEqual(unchanged, source)

    def test_recorded_drafts_and_controlled_price_search(self):
        folder = ROOT / 'evaluations/pilot'
        lamp = json.loads((folder/'berglicht.json').read_text())
        self.assertEqual(catalogue(lamp, self.spec)['offers']['desk_lamp']['grossMinor']['10000'], 3900)
        source = json.loads((folder/'radlicht.json').read_text())
        book = catalogue(source, self.spec)
        self.assertEqual(book['offers']['city_bag']['grossMinor']['10000'], 5900)
        outcome, proposed = optimise(source, book, self.spec, interval)
        self.assertGreater(outcome['validation95Minor'][0], 0)
        self.assertEqual(proposed['offers'][0]['priceMinor'], 5605)
        feedback = json.loads((folder/'observed.json').read_text())
        report, candidate = optimise(source, book, self.spec, interval, feedback, 'pilot-shop', True)
        self.assertEqual(report['targetLots'], {'city_bag':1})
        self.assertEqual(report['validation95Minor'], [0, 0])
        self.assertEqual(candidate, source)

    def test_venture_accounting_and_counterfactual(self):
        from testing.venture_catalogue import fixture
        from testing.venture_world import scenario
        spec=fixture()
        for model in spec['models']:
            key=model['source']['id']
            prices=[p['terms'][key]['priceMinor'] for p in spec['catalogue']]
            sample=scenario(spec,model,prices,11)
            self.assertEqual(sample,scenario(spec,model,prices,11))
            m=sample['metrics']
            self.assertEqual(len(sample['daily']),90)
            self.assertEqual(m['contribution'],sample['daily'][-1])
            self.assertEqual(m['income']-sum(m.get(k,0) for k in ('goods','wear','damage','service','capital')),
                             m['contribution'])
            self.assertGreater(m['orders'],0)
            if key=='resale':
                self.assertGreater(m['seller'],m['income'])
                self.assertNotIn('goods',m)
            if key=='lease':
                self.assertGreater(m['renewals'],0)
                self.assertGreater(m['wear'],0)
            stop=dict(spec,design=dict(spec['design'],defaultBps=10000))
            self.assertEqual(scenario(stop,model,prices,11)['daily'],[0]*90)

    def test_first_class_workflow_and_feedback_binding(self):
        from testing.venture_catalogue import fixture
        from testing.venture_world import advance,run
        from tempfile import TemporaryDirectory
        spec=fixture()
        spec['catalogue']=spec['catalogue'][:3]
        spec['design'].update(days=4,visits=10)
        with TemporaryDirectory() as tmp:
            result=run(spec,Path(tmp)/'first',interval)
        self.assertEqual(len(result['branches']),3)
        self.assertFalse(result['published'])
        self.assertEqual(len({b['native']['10000']['manifest'] for b in result['branches']}),3)
        fresh=advance(spec,result)
        self.assertFalse(set(result['usedSeeds'])&set(fresh['design']['training']+fresh['design']['validation']))
        with self.assertRaises(ValueError):
            advance(dict(spec,goal='Different goal'),result)
        edited=deepcopy(result)
        branch=edited['branches'][0]
        branch['native'][str(branch['tier'])]['quotes'][0]+=1
        with self.assertRaises(ValueError):
            advance(spec,edited)
        result['published']=True
        with self.assertRaises(ValueError):
            advance(spec,result)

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
