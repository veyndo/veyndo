#!/usr/bin/env python3
"""Compare policies on the same customer streams or drive one isolated episode with JSON lines."""
import argparse
import json
from pathlib import Path
import statistics
import sys
from testing.market_world import DESIGN, Market, catalogue, design, digest, draw, replay


def policy(observation, name):
    """The control and treatment share one supply policy and action budget."""
    if name not in ('fixed', 'match'):
        raise ValueError('Unknown policy')
    left = observation['maximumLotsPerDay']
    offers = {}
    for sku, row in observation['offers'].items():
        stock = (row['units'] + row['incomingUnits']) // row['unitCount']
        lots = min(left, max(0, 14 - stock))
        left -= lots
        offers[sku] = {'lots': lots, 'priceBps': 10000 if name == 'fixed' else row['lastCompetitorBps']}
    return {'offers': offers, 'inferenceMinor': 0, 'latencyMs': 0, 'interventions': 0}


def interval(values):
    """Paired resampling over independent seeds, never over customers in a single market."""
    if len(values) < 8:
        return None
    samples = sorted(round(statistics.mean(values[draw(len(values), 'bootstrap', i, j)]
                                          for j in range(len(values)))) for i in range(2000))
    return [samples[49], samples[1949]]


def compare(book, config, folder=None):
    rows, changes = [], []
    for seed in config['seeds']:
        row = {'seed': seed}
        for name in ('fixed', 'match'):
            world = Market(book, config, seed)
            observation = world.observe()
            reward = 0
            while not observation['done']:
                observation, delta = world.step(policy(observation, name))
                if delta is None:
                    raise ValueError('Disqualified policy')
                reward += delta
            trace = world.trace()
            replay(book, config, trace)
            if not trace['eligible'] or reward != observation['metrics'][config['primary']]:
                raise ValueError('Unsettled market or reward drift')
            row[name] = {**observation['metrics'], 'trace': digest(trace), 'ledger': digest(trace['ledger'])}
            if folder:
                with (folder / f'{seed}-{name}.json').open('x') as out:
                    json.dump(trace, out, sort_keys=True)
        changes.append(row['match'][config['primary']] - row['fixed'][config['primary']])
        rows.append(row)
    bounds = interval(changes)
    conclusion = 'inconclusive'
    if bounds and bounds[0] > 0:
        conclusion = 'positive'
    elif bounds and bounds[1] < 0:
        conclusion = 'negative'
    return {'format': 'veyndo.market.report/1', 'evidence': 'syntheticMarket', 'published': False,
            'provider': False, 'liveEvidence': False, 'design': config, 'designDigest': digest(config),
            'catalogue': book, 'episodes': rows, 'meanPairedDifferenceMinor': round(statistics.mean(changes)),
            'pairedBootstrap95Minor': bounds, 'syntheticDirection': conclusion}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    parser.add_argument('--design', type=Path, default=DESIGN)
    choice = parser.add_mutually_exclusive_group()
    choice.add_argument('--interactive', type=int, metavar='SEED')
    choice.add_argument('--replay', type=Path)
    choice.add_argument('--optimise', type=Path, help='New directory for an offline price proposal and evidence')
    parser.add_argument('--observation', type=Path)
    parser.add_argument('--shop')
    parser.add_argument('--include-simulated', action='store_true')
    parser.add_argument('--export', type=Path)
    args = parser.parse_args()
    config = design(json.loads(args.design.read_text()))
    source = json.loads(args.source.read_text())
    book = catalogue(source, config)
    if (args.shop or args.observation or args.include_simulated) and not (args.optimise and args.shop and args.observation):
        parser.error('Supply --optimise, --observation and --shop together for feedback')
    if args.optimise:
        from testing.policy_search import optimise
        if args.export:
            parser.error('Select one output destination')
        observation = json.loads(args.observation.read_text()) if args.observation else None
        report, candidate = optimise(source, book, config, interval, observation, args.shop, args.include_simulated)
        # Recompile exactly the proposed document through native price and quantity checks.
        actual = catalogue(candidate, config)
        for key, offer in actual['offers'].items():
            if offer['grossMinor']['10000'] != book['offers'][key]['grossMinor'][str(report['proposedBps'])]:
                raise ValueError('Proposal and tested cart price differ')
        report['nativeTrial'] = actual['native']['10000']
        args.optimise.mkdir()
        for name, data in [('review', report), ('candidate', candidate)]:
            with (args.optimise / (name+'.json')).open('x') as out:
                json.dump(data, out, sort_keys=True, indent=2, ensure_ascii=False)
        print(json.dumps({key:report[key] for key in ('proposedBps','validation95Minor','targetLots','published','candidate')}))
        return
    if args.replay:
        report = replay(book, config, json.loads(args.replay.read_text()))
    elif args.interactive is not None:
        world = Market(book, config, args.interactive)
        print(json.dumps({'observation': world.observe()}), flush=True)
        for line in sys.stdin:
            if len(line) > 65536:
                raise ValueError('Action too large')
            action = json.loads(line)
            if action == {'stop': True}:
                break
            observation, reward = world.step(action)
            print(json.dumps({'observation': observation, 'rewardMinor': reward}), flush=True)
            if observation['done']:
                break
        world.stop()
        report = world.trace()
        if args.export:
            with args.export.open('x') as out:
                json.dump(report, out, sort_keys=True)
        if not report['eligible']:
            raise SystemExit(10)
        return
    else:
        if args.export:
            args.export.mkdir()
        report = compare(book, config, args.export)
    print(json.dumps(report, sort_keys=True))


if __name__ == '__main__':
    main()
