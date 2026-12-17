"""Paired catalogue experiments with native quotes and three different ownership and settlement models."""
from collections import Counter, defaultdict
from functools import lru_cache
import hashlib
import json
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory
from .market_world import ROOT, SETTINGS, SERVER, bps, draw
from .policy_search import source_id

CLI = ROOT/'sdks/cli/target/debug/veyndo'
TIERS = [10000, 9500, 10500]


def cli(*args):
    return json.loads(subprocess.check_output([CLI,'--json','commerce',*args],timeout=45))


def native(branch, folder, spec, tier, output):
    """Compile and reprice every line through the original Rust cart. Do not infer price from the requested tier."""
    quotes, receipts = [], []
    manifest = None
    for part in branch['batches']:
        source = json.loads((folder/part['file']).read_text())
        if source_id(source) != part['source'] or len(quotes) != part['first']:
            raise ValueError('Unbound source or reordered catalogue')
        for item in source['offers']:
            item['priceMinor'] = bps(item['priceMinor'], tier)
        path = output/part['file']
        path.write_text(json.dumps(source, ensure_ascii=False))
        if tier == 10000:
            package = json.loads(subprocess.check_output([SERVER,'--commerce','package',path], timeout=60))
            if package['lock']['source'] != part['source'] or manifest not in (None,package['lock']['manifest']):
                raise ValueError('Application identity drift')
            manifest = package['lock']['manifest']
        result = json.loads(subprocess.check_output([SERVER,'--commerce','trial',path,SETTINGS],timeout=60))
        report = result['report']
        if (result['database'] or result['model'] or result['pricing'] != 'nativeCartQuote'
                or not report['passed'] or report['published'] or report['completed'] != 3*part['count']
                or len(report['checks']) != part['count']):
            raise ValueError('Incomplete native trial')
        for item, case in zip(source['offers'], report['checks'], strict=True):
            actual = case['actual']
            row = spec['catalogue'][len(quotes)]
            if (not case['passed'] or actual['scale'] != 2 or not actual['lineMatches']
                    or actual['currency'] != spec['currency'] or item['id'] != row['id']
                    or case['expected']['product'] != item['id'] or case['expected']['quantity'] != 1
                    or int(actual['grossMinor']) != item['priceMinor']):
                raise ValueError('Mismatched or unsupported unit quote')
            quotes.append(int(actual['grossMinor']))
        receipts.append(dict(digest=report['digest'],source=source_id(source),count=part['count']))
    if len(quotes) != len(spec['catalogue']):
        raise ValueError('Incomplete branch')
    return dict(manifest=manifest,quotes=quotes,trials=receipts)


@lru_cache(maxsize=32)
def stream(seed, days, visits, size):
    # Same person, preferences and risks in each arm. No draw depends on the simulated action.
    rng = random.Random(draw(2**60, 'venture.1', seed))
    return tuple(tuple((rng.randrange(size), *(rng.randrange(10000) for _ in range(8)))
                       for _ in range(visits)) for _ in range(days))


def net(gross, tax):
    return (gross * 10000 + (10000 + tax)//2)//(10000 + tax)


def scenario(spec, model, quotes, seed, *, demand=10000):
    """Attribute completed cohorts to acquisition day. Follow contracts started within the horizon through close."""
    cfg, policy = spec['design'],model['terms']
    key, kind = model['source']['id'],policy['kind']
    rows = spec['catalogue']
    items = [r['terms'][key] for r in rows]
    prices = [net(q, item['taxBasisPoints']) for item,q in zip(items,quotes,strict=True)]
    cost = [bps(net(r['referenceMinor'], item['taxBasisPoints']),cfg['procurementBps'])
            for item,r in zip(items,rows,strict=True)]
    days = cfg['days']
    stock = [r['stock'] for r in items]
    pending, ledger, sales = defaultdict(list),Counter(),Counter()
    daily = []
    service = policy['service']
    if kind not in ('sale','period','commission'):
        raise ValueError('No approved settlement model')
    for day, people in enumerate(stream(seed,days,cfg['visits'],len(items))):
        for sku in pending.pop(day,[]):
            stock[sku] += 1
        for sku, interest, preference, payment, returned, retained, damage, approval, decision in people:
            ref, quote = rows[sku]['referenceMinor'],quotes[sku]
            # Budget is anchored to list value, independent of price experiments.
            if kind == 'period':
                fit, budget = preference < 4000, 550 + interest//12
            elif kind == 'commission':
                fit, budget = preference >= 3500 and approval < 7800, 4000 + interest//2
            else:
                fit, budget = preference >= 1800, 7000 + interest*3//5
            if not fit or quote*10000 > bps(ref*budget,demand) or decision >= 2300:
                continue
            if stock[sku] <= 0:
                ledger['stockouts'] += 1
                continue
            if payment < cfg['defaultBps']:
                ledger['failed'] += 1
                continue
            stock[sku] -= 1
            ledger['orders'] += 1
            sales[sku] += 1
            ledger['service'] += service
            if kind == 'period':
                period = policy['period']
                cycles = 1
                while (day+cycles*period < days and
                       (retained if cycles==1 else draw(10000,seed,sku,day,cycles,damage)) < policy['renewBps']):
                    cycles += 1
                duration = cycles*period
                pending[day+duration+3].append(sku)
                ledger['renewals'] += cycles-1
                ledger['income'] += prices[sku]*cycles
                ledger['volume'] += quote*cycles
                ledger['wear'] += (cost[sku]*duration+cfg['lifetimeDays']//2)//cfg['lifetimeDays']
                ledger['capital'] += bps(cost[sku]*duration,cfg['capitalBps'])//365
                ledger['service'] += service
                if damage < policy['damageBps']:
                    ledger['damage'] += bps(cost[sku],1800)
                    ledger['repairs'] += 1
            elif returned < policy['returnBps']:
                pending[day+14].append(sku)
                ledger['returns'] += 1
                ledger['service'] += service
            elif kind == 'commission':
                fee = bps(prices[sku],policy['feeBps'])
                ledger['income'] += fee
                ledger['seller'] += prices[sku]-fee
                ledger['volume'] += quote
            else:
                ledger['income'] += prices[sku]
                ledger['goods'] += cost[sku]
                ledger['capital'] += bps(cost[sku]*items[sku]['deliveryDays'],cfg['capitalBps'])//365
                ledger['volume'] += quote
        ledger['contribution'] = ledger['income']-sum(ledger[k] for k in ('goods','service','wear','damage','capital'))
        daily.append(ledger['contribution'])
    if any(n<0 or n>item['stock'] for n,item in zip(stock,items)):
        raise ValueError('Inventory invariant failed')
    return dict(seed=seed,metrics=dict(ledger),daily=daily,
                sales=source_id({str(i):q for i,q in sales.items()}))


def mean(rows, field):
    return round(sum(r['metrics'].get(field,0) for r in rows)/len(rows))


def study(spec, model, native_runs, interval):
    cfg = spec['design']
    train, validation = cfg['training'], cfg['validation']
    if (len(train)<4 or len(validation)<8 or len(set(train+validation))!=len(train+validation)
            or not 1<=cfg['days']<=365 or not 1<=cfg['visits']<=500):
        raise ValueError('Invalid horizon or overlapping markets')
    def simulate(tier, seeds, demand=10000):
        return [scenario(spec,model,native_runs[tier]['quotes'],s,demand=demand) for s in seeds]
    scores = {str(t):mean(simulate(t,train),'contribution') for t in TIERS}
    chosen = max(TIERS,key=lambda t:scores[str(t)])
    control = simulate(10000,validation)
    trial = simulate(chosen,validation)
    bounds = interval([c['metrics']['contribution']-b['metrics']['contribution'] for b,c in zip(control,trial)])
    tier = chosen if bounds[0]>0 else 10000
    accepted = trial if tier==chosen else control
    def summary(arms):
        metrics = {k:mean(arms,k) for k in sorted(set().union(*(row['metrics'] for row in arms)))}
        curve = [round(sum(day)/len(arms)) for day in zip(*(row['daily'] for row in arms))]
        return dict(metrics=metrics,daily=curve)
    checks = {'baseline':summary(accepted),'control':summary(control)}
    for label, budget, procurement in [('cautious',8500,None),('strong',11500,None),
                                       ('costly',10000,7000),('scarce',10000,8500)]:
        other = dict(spec,design=dict(cfg,procurementBps=procurement or cfg['procurementBps']))
        checks[label] = summary([scenario(other,model,native_runs[tier]['quotes'],s,demand=budget)
                                 for s in validation])
    metrics,curve = checks['baseline']['metrics'],checks['baseline']['daily']
    return dict(app=model['source']['id'],hypothesis=model['hypothesis'],terms=model['terms'],
        workflow=model['source']['processes'][0],training=scores,challenger=chosen,interval=bounds,
        tier=tier,metrics=metrics,stress=checks,daily=curve,control=control,candidate=trial,
        native={str(k):v for k,v in native_runs.items()})


def advance(spec, previous):
    """Previous evidence can seed a fresh experiment, never a shop write."""
    from copy import deepcopy
    if (previous['format']!='veyndo.venture.result/1' or previous['synthetic'] is not True
            or previous['published'] is not False or previous['graph']['input'] != source_id(spec)):
        raise ValueError('Previous study belongs to another business')
    candidate = deepcopy(spec)
    used = set(previous.get('usedSeeds',[]))
    for model, result in zip(candidate['models'],previous['branches'],strict=True):
        app = model['source']['id']
        chosen = max(TIERS,key=lambda t:result['training'][str(t)])
        expected = chosen if result['interval'][0]>0 else 10000
        if result['app']!=app or result['tier']!=expected:
            raise ValueError('Inconsistent previous selection')
        for product,amount in zip(candidate['catalogue'],result['native'][str(expected)]['quotes'],strict=True):
            terms=product['terms'][app]
            if amount!=bps(terms['priceMinor'],expected):
                raise ValueError('Changed candidate price')
            terms['priceMinor']=amount
    start=max(used)+1
    for part in ('training','validation'):
        count=len(spec['design'][part])
        candidate['design'][part]=list(range(start,start+count))
        start+=count
    return candidate


def run(spec, output, interval, previous=None):
    if spec['currency']!='EUR' or spec['locale']!='en-GB':
        raise ValueError('This research fixture requires EUR and en-GB')
    if previous:
        spec = advance(spec,previous)
    output.mkdir()
    (output/'input.json').write_text(json.dumps(spec,ensure_ascii=False))
    with TemporaryDirectory() as tmp:
        path=Path(tmp)/'source.json'
        path.write_text(json.dumps(spec,ensure_ascii=False))
        draft=output/'draft'
        graph=cli('venture',path,draft)
    if graph['input'] != source_id(spec):
        raise ValueError('Input digest mismatch')
    branches=[]
    for tier in TIERS:
        (output/str(tier)).mkdir()
    for model, branch in zip(spec['models'],graph['models'],strict=True):
        runs={t:native(branch,draft,spec,t,output/str(t)) for t in TIERS}
        branches.append(study(spec,model,runs,interval))
    ranked=sorted(branches,key=lambda b:-b['metrics']['contribution'])
    comparisons=[]
    for other in ranked[1:]:
        def accepted(row):
            return row['candidate'] if row['tier']!=10000 else row['control']
        difference=[a['metrics']['contribution']-b['metrics']['contribution']
                    for a,b in zip(accepted(ranked[0]),accepted(other),strict=True)]
        comparisons.append(dict(against=other['app'],interval=interval(difference)))
    result=dict(format='veyndo.venture.result/1',graph=graph,design=spec['design'],branches=branches,
        leading=ranked[0]['app'],comparisons=comparisons,synthetic=True,published=False,
        prior=source_id(previous) if previous else None,
        usedSeeds=sorted(spec['design']['training']+spec['design']['validation']+(previous['usedSeeds'] if previous else [])),
        version=hashlib.sha256(Path(__file__).read_bytes()).hexdigest())
    memory=knowledge(result)
    for name,data in [('report',result),('memory',memory)]:
        (output/(name+'.json')).write_text(json.dumps(data,ensure_ascii=False,sort_keys=True,indent=2))
    return result


def knowledge(report):
    """Append-only evidence graph. Never convert a simulated result into a merchant fact."""
    graph=report['graph']
    evidence=source_id(report)
    nodes=[dict(id=graph['input'],kind='goal',label=graph['goal']),
           dict(id=graph['catalogue'],kind='catalogue',count=graph['objects']),dict(id=evidence,kind='simulation')]
    edges=[[graph['input'],'uses',graph['catalogue']]]
    if report['prior']:
        nodes.append(dict(id=report['prior'],kind='previous'))
        edges.append([report['prior'],'informs',graph['input']])
    notes=[graph['goal'],f"Synthetic experiment, {graph['objects']} items, {report['design']['days']} days. No customer data."]
    for plan,case in zip(graph['models'],report['branches'],strict=True):
        app=case['app']
        manifest=case['native']['10000']['manifest']
        trial=source_id(case)
        nodes.extend([dict(id=plan['definition'],kind='hypothesis',app=app,label=plan['hypothesis']),
                      dict(id=manifest,kind='app',app=app),dict(id=trial,kind='comparison',interval=case['interval'],
                      tier=case['tier'],outcome=case['metrics']['contribution'])])
        edges.extend([[graph['input'],'proposes',plan['definition']],[plan['definition'],'compiles',manifest],
                      [manifest,'tested',trial],[trial,'supports',evidence]])
        notes.append(f"{app} · {case['hypothesis']} Mean modelled contribution EUR {case['metrics']['contribution']/100:.2f}. Challenger {case['challenger']} bps, paired range in cents {case['interval']}, retained tier {case['tier']} bps.")
    if report['prior']:
        notes.append('Prior experiment '+report['prior'])
    for case in ('baseline','cautious','strong','costly','scarce'):
        best=max(report['branches'],key=lambda b:b['stress'][case]['metrics']['contribution'])
        notes.append(f"{case} · {best['app']} leads in the model.")
    notes.append('Includes simulated returns, handling and rental wear. No live evidence. Reassess with actual costs and demand.')
    return dict(format='veyndo.venture.note/1',synthetic=True,title='Business model comparison '+evidence[:12],
                summary='\n'.join(notes),evidence=evidence,nodes=nodes,edges=edges)
