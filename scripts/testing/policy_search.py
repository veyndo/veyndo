"""Choose a fixed price on training markets, then challenge it on separate paired markets."""
from copy import deepcopy
from datetime import date
import hashlib
import json
from .market_world import Market, bps, digest, replay


def source_id(source):
    raw = json.dumps(source, sort_keys=True, ensure_ascii=False, separators=(',', ':'))
    return hashlib.sha256(raw.encode()).hexdigest()


def calibrate(book, source, feedback, shop, include_simulated):
    """Apply observed availability and a bounded two week supply target. Missing demand stays unknown."""
    targets = dict.fromkeys(book['offers'], 14)
    if feedback is None:
        return targets
    if (not shop or feedback.get('shop') != shop or feedback.get('source') != source_id(source)
            or feedback.get('currency') != book['currency'] or feedback.get('written') is not False):
        raise ValueError('Observation belongs to another business or shop')
    period = (date.fromisoformat(feedback['toExclusive'])-date.fromisoformat(feedback['from'])).days
    if not 1 <= period <= 366:
        raise ValueError('Invalid observation horizon')
    totals = [t for t in feedback['shopTotals'] if t['period'] == 'current']
    if not include_simulated and any(t['simulated'] != 0 for t in totals):
        raise ValueError('Simulated checkouts require explicit test mode')
    pending = set(targets)
    for row in feedback['offers']:
        sku, stock, units = row['product'], row['stock'], row['reportedUnits']
        if (sku not in pending or type(stock) is not int or not 0 <= stock <= 10**9
                or row['minimum'] != book['offers'][sku]['unitCount']):
            raise ValueError('Missing, duplicate or changed offer')
        pending.remove(sku)
        book['offers'][sku]['units'] = stock
        if units is not None:
            if type(units) is not int or not 0 <= units <= 10**9 or len(totals) != 1 or totals[0]['orders'] < 1:
                raise ValueError('Missing or inconsistent sales window')
            denominator = period*row['minimum']
            targets[sku] = max(1, min(365, (14*units+denominator-1)//denominator))
    if pending:
        raise ValueError('Incomplete observation')
    return targets


def score(book, config, seed, tier, targets):
    market = Market(book, config, seed)
    obs = market.observe()
    while not obs['done']:
        left = obs['maximumLotsPerDay']
        offers = {}
        for sku, row in obs['offers'].items():
            current = (row['units'] + row['incomingUnits']) // row['unitCount']
            lots = min(left, max(0, targets[sku]-current))
            left -= lots
            offers[sku] = {'lots': lots, 'priceBps': tier}
        obs, delta = market.step({'offers':offers, 'inferenceMinor':0, 'latencyMs':0, 'interventions':0})
        if delta is None:
            raise ValueError('Ineligible policy')
    trace = market.trace()
    if replay(book, config, trace) != obs or not trace['eligible']:
        raise ValueError('Unverified outcome')
    return {'contributionMinor': obs['metrics']['contributionMinor'], 'orders': obs['metrics']['orders'],
            'stockouts':obs['metrics']['stockouts'], 'trace':digest(trace)}


def optimise(source, original, config, interval, feedback=None, shop=None, include_simulated=False):
    if len(config['seeds']) < 12:
        raise ValueError('At least four training and eight validation seeds required')
    book = deepcopy(original)
    targets = calibrate(book, source, feedback, shop, include_simulated)
    split = max(4, len(config['seeds'])//3)
    train, validate = config['seeds'][:split], config['seeds'][split:]
    tiers = sorted(config['tiersBps'], key=lambda t: abs(t-10000))
    training = {t: [score(book, config, s, t, targets) for s in train] for t in tiers}
    chosen = max(tiers, key=lambda t: sum(x['contributionMinor'] for x in training[t]))
    pairs, differences = [], []
    for seed in validate:
        control = score(book, config, seed, 10000, targets)
        challenger = score(book, config, seed, chosen, targets)
        differences.append(challenger['contributionMinor']-control['contributionMinor'])
        pairs.append({'seed':seed, 'control':control, 'candidate':challenger})
    bounds = interval(differences)
    selected = chosen if bounds and bounds[0] > 0 else 10000
    proposal = deepcopy(source)
    for offer in proposal['offers']:
        offer['priceMinor'] = bps(offer['priceMinor'], selected)
    report = {'format':'veyndo.policy.review/1', 'evidence':'syntheticMarket', 'published':False,
              'hypothesis':'One fixed tier selected on training seeds improves settled contribution over list price.',
              'source':source_id(source), 'designDigest':digest(config), 'catalogueDigest':digest(book),
              'observations':digest(feedback) if feedback else None, 'allowSimulated':include_simulated,
              'targetLots':targets, 'trainingSeeds':train, 'training':training, 'challengerBps':chosen,
              'validation':pairs, 'validation95Minor':bounds, 'proposedBps':selected,
              'candidate':source_id(proposal)}
    return report, proposal
