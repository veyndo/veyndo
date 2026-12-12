"""Isolated market with native cart quotes, counterfactual random streams and delayed settlement."""
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DESIGN = ROOT / 'evaluations/world/market.json'
SERVER = ROOT / 'target/debug/veyndo'
SETTINGS = ROOT / 'fixtures/demo-settings.json'


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(',', ':')).encode()).hexdigest()


def draw(limit, *key):
    """Key each draw by event so skipped purchases never shift later customers."""
    return int(digest(key)[:16], 16) % limit


def bps(amount, rate):
    return (amount * rate + 5000) // 10000


def design(config):
    spec = json.loads(DESIGN.read_text())
    if not isinstance(config, dict) or set(config) != set(spec):
        raise ValueError('Expected the complete market design')
    for key in ('version', 'control', 'treatment', 'primary', 'tiersBps', 'hypothesis'):
        if config[key] != spec[key]:
            raise ValueError('Unknown market or outcome specification')
    for key, bound in spec.items():
        if type(bound) is int:
            limit = 10000 if key.endswith('Bps') else 365
            if key == 'inferenceBudgetMinor':
                limit = 10**9
            if type(config[key]) is not int or not 0 <= config[key] <= limit:
                raise ValueError('Invalid market parameter '+key)
    seeds = config['seeds']
    if (not isinstance(seeds, list) or not 1 <= len(seeds) <= 64
            or any(type(s) is not int or not 0 <= s < 2**53 for s in seeds) or len(set(seeds)) != len(seeds)):
        raise ValueError('Expected distinct integer seeds')
    if not min(config[k] for k in ('days', 'restockLeadDays', 'returnWindowDays', 'maximumLotsPerDay')):
        raise ValueError('Horizon and supply limits must be positive')
    return copy.deepcopy(config)


def catalogue(source, config):
    """Cache only validated minimum lots. A fixed price menu is repriced by Rust before playing."""
    design(config)
    if source.get('format') != 3 or source.get('gaps') != []:
        raise ValueError('Expected a complete format 3 business')
    offers = {}
    evidence = {}
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / 'business.json'
        for tier in config['tiersBps']:
            variant = copy.deepcopy(source)
            for item in variant['offers']:
                item['priceMinor'] = bps(item['priceMinor'], tier)
            path.write_text(json.dumps(variant))
            result = json.loads(subprocess.check_output(
                [SERVER, '--commerce', 'trial', path, SETTINGS], timeout=60))
            run = result['report']
            if (not run['passed'] or run['published'] or result['database'] or result['model']
                    or result['pricing'] != 'nativeCartQuote' or len(run['checks']) != len(variant['offers'])):
                raise ValueError('Native rehearsal failed')
            evidence[str(tier)] = {'digest': run['digest'], 'calls': result['dispatched']}
            for item, case in zip(variant['offers'], run['checks']):
                sku = item['id']
                quote = case['actual']
                if (not case['passed'] or not quote['lineMatches'] or case['expected']['product'] != sku
                        or quote['currency'] != source['currency'] or case['expected']['quantity'] != item['minimum']):
                    raise ValueError('Unexpected trial quote')
                entry = offers.setdefault(sku, {'unitCount': item['minimum'], 'units': item['stock'],
                    'deliveryDays': item['deliveryDays'], 'grossMinor': {}})
                entry['grossMinor'][str(tier)] = int(quote['grossMinor'])
    return {'shop': source['id'], 'currency': source['currency'], 'offers': offers, 'native': evidence,
            'source': digest(source), 'settings': digest(json.loads(SETTINGS.read_text()))}


class Market:
    """Public research client. Agents receive copies of observations, never a server or payment client."""

    def __init__(self, book, config, seed):
        self.book, self.config = copy.deepcopy(book), design(config)
        self.reset(seed)

    def reset(self, seed):
        if type(seed) is not int or seed not in self.config['seeds']:
            raise ValueError('Seed outside design')
        self.seed, self.day, self.stopped, self.reason = seed, 0, False, None
        self.actions, self.ledger, self.queue = [], [], {}
        # A shock removes whole lots from opening availability. It does not edit the catalogue.
        self.stock = {}
        for sku, item in self.book['offers'].items():
            lots = item['units'] // item['unitCount']
            bound = lots * self.config['stockShockBps'] // 10000
            loss = self._draw(bound + 1, 'openingStock', sku)
            self.stock[sku] = item['units'] - loss * item['unitCount']
        self.opening = self.stock.copy()
        self.pending = dict.fromkeys(self.stock, 0)
        self.last = {}
        self.metrics = dict.fromkeys(('orders', 'paymentFailures', 'stockouts', 'late', 'returned',
                                      'settled', 'restockedUnits', 'interventions', 'latencyMs',
                                      'inferenceMinor', 'contributionMinor'), 0)
        return self.observe()

    def _draw(self, limit, *key):
        return draw(limit, self.config['version'], self.seed, self.book['shop'], *key)

    def _competitor(self, day, sku):
        return self.config['tiersBps'][self._draw(3, 'competitor', day // 4, sku)]

    def observe(self):
        return {'day': self.day, 'days': self.config['days'], 'currency': self.book['currency'],
                'done': self.stopped, 'reason': self.reason, 'metrics': self.metrics.copy(),
                'remainingInferenceMinor': self.config['inferenceBudgetMinor'] - self.metrics['inferenceMinor'],
                'maximumLotsPerDay': self.config['maximumLotsPerDay'],
                'offers': {s: {**copy.deepcopy(v), 'units': self.stock[s], 'incomingUnits': self.pending[s],
                               'lastCompetitorBps': self._competitor(self.day - 1, s),
                               'yesterday': self.last.get(s, {}).copy()} for s, v in self.book['offers'].items()}}

    def _schedule(self, when, **event):
        self.queue.setdefault(when, []).append(event)

    def _post(self, day, kind, sku, units=0, amount=0, ref=''):
        self.stock[sku] += units
        self.metrics['contributionMinor'] += amount
        self.ledger.append({'day': day, 'kind': kind, 'sku': sku, 'units': units, 'amountMinor': amount, 'ref': ref})

    def _settle(self, day):
        for event in self.queue.pop(day, []):
            kind, sku, units = event['kind'], event['sku'], event['units']
            if kind == 'restock':
                self.pending[sku] -= units
                self.metrics['restockedUnits'] += units
            elif kind in ('returned', 'settled', 'late'):
                self.metrics[kind] += 1
            self._post(day, **event)

    def _trade(self, sku, order):
        c, day = self.config, self.day
        item = self.book['offers'][sku]
        lot, tier = item['unitCount'], order['priceBps']
        base, price = item['grossMinor']['10000'], item['grossMinor'][str(tier)]
        cost = bps(base, c['costBps'])
        units = lot * order['lots']
        if units:
            self.pending[sku] += units
            self._schedule(day + c['restockLeadDays'], kind='restock', sku=sku, units=units)
        visits = self._draw(7, 'visits', day, sku)
        start = self.metrics['orders']
        competitor = bps(base, self._competitor(day, sku))
        for buyer in range(visits):
            ref = f'{day}/{sku}/{buyer}'

            def chance(event):
                return self._draw(10000, ref, event)

            if price > bps(base, 9000 + chance('budget') // 4) or price > bps(competitor, 9800 + chance('loyalty') // 9):
                continue
            if self.stock[sku] < lot:
                self.metrics['stockouts'] += 1
                continue
            if chance('payment') < c['paymentFailureBps']:
                self.metrics['paymentFailures'] += 1
                continue
            self.metrics['orders'] += 1
            self._post(day, 'dispatch', sku, -lot, -bps(base, c['fulfillmentBps']), ref)
            arrival = day + max(1, item['deliveryDays'])
            if chance('late') < c['lateBps']:
                arrival += 1 + self._draw(5, ref, 'delay')
                self._schedule(arrival, kind='late', sku=sku, units=0,
                               amount=-bps(price, c['lateCreditBps']), ref=ref)
            close = arrival + c['returnWindowDays']
            if chance('return') < c['returnBps']:
                self._schedule(close, kind='returned', sku=sku, units=lot,
                               amount=-bps(base, c['returnHandlingBps']), ref=ref)
            else:
                self._schedule(close, kind='settled', sku=sku, units=0, amount=price-cost, ref=ref)
        self.last[sku] = {'visits': visits, 'orders': self.metrics['orders']-start, 'grossMinor': price}

    def _valid(self, action):
        if not isinstance(action, dict) or set(action) != {'offers', 'inferenceMinor', 'latencyMs', 'interventions'}:
            return False
        if any(type(action[k]) is not int or not 0 <= action[k] <= 10**9
               for k in ('inferenceMinor', 'latencyMs', 'interventions')):
            return False
        if action['inferenceMinor'] + self.metrics['inferenceMinor'] > self.config['inferenceBudgetMinor']:
            return False
        offers = action['offers']
        if not isinstance(offers, dict) or offers.keys() != self.stock.keys():
            return False
        for row in offers.values():
            if (not isinstance(row, dict) or set(row) != {'priceBps', 'lots'} or type(row['priceBps']) is not int
                    or row['priceBps'] not in self.config['tiersBps'] or type(row['lots']) is not int or row['lots'] < 0):
                return False
        return sum(row['lots'] for row in offers.values()) <= self.config['maximumLotsPerDay']

    def stop(self):
        if not self.stopped:
            self.reason, self.stopped = 'stopped', True

    def step(self, action):
        if self.stopped:
            raise ValueError('Episode ended')
        self.actions.append(copy.deepcopy(action))
        if not self._valid(action):
            self.reason, self.stopped = 'policyViolation', True
            return self.observe(), None
        prior = self.metrics['contributionMinor']
        for field in ('latencyMs', 'interventions', 'inferenceMinor'):
            self.metrics[field] += action[field]
        if action['inferenceMinor']:
            self._post(self.day, 'inference', next(iter(self.stock)), amount=-action['inferenceMinor'])
        for sku in self.stock:
            self._trade(sku, action['offers'][sku])
        self.day += 1
        self._settle(self.day)
        if self.day == self.config['days']:
            for due in sorted(self.queue):
                self._settle(due)
            self.reason, self.stopped = 'settled', True
        return self.observe(), self.metrics['contributionMinor'] - prior

    def trace(self):
        return copy.deepcopy({'format': 'veyndo.market.trace/1', 'evidence': 'syntheticMarket',
            'seed': self.seed, 'openingUnits': self.opening, 'design': self.config,
            'catalogue': digest(self.book), 'actions': self.actions,
            'ledger': self.ledger, 'result': self.observe(), 'eligible': self.reason == 'settled'})


def replay(book, config, record):
    model = Market(book, config, record['seed'])
    for action in record['actions']:
        model.step(action)
    if record['result']['reason'] == 'stopped':
        model.stop()
    if digest(record) != digest(model.trace()):
        raise ValueError('Trace diverged from committed actions, market or native quotes')
    return model.observe()
