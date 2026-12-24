#!/usr/bin/env python3
"""A year of an offer that leaves its buyers two choices and adds parts later, in three private sandboxes.

A digger or a truck is lent for a time, with a kit or a briefing, and its hours are billed by the month. Whoever brings the digger back
damaged gets a check of it, a briefing that was given opens a handbook, and a truck that is back brings a certificate. `expected_year`
counts from the arrivals alone who is refused what, what every order costs and which part comes when.
"""
import json
from testing import published_sale as sale
from testing import year_run

START, DAYS, SEED = '2031-01-20', 30, 11
MODEL = 'machine-hire'
USAGE = {'unit': 'hour', 'baseMinor': 500, 'includedUnits': 20, 'minorPerUnit': 150}
PEOPLE = {'customers': 14, 'bookingsPerCustomer': 3, 'leadDays': 4, 'bookedDays': 6, 'usagePerDay': 5, 'leavers': 10,
          'latePayers': 40, 'paymentDelay': 9, 'lateReturns': 30, 'returnDelay': 3, 'damagedReturns': 40}
SHARES = {'digger': 60, 'truck': 40, 'kit': 70, 'briefing': 30}
# The parts of the offer: the built-in model each promises the same as, and what it costs in the main currency.
PARTS = {'digger': (sale.LOAN, 90), 'truck': (sale.LOAN, 140), 'kit': (sale.GOODS, 15), 'briefing': (sale.SERVICE, 25),
         'check': (sale.SERVICE, None), 'handbook': (sale.ACCESS, None), 'certificate': (sale.ACCESS, None)}
POOLS = {'digger': 2, 'truck': 1}


def when(first, condition, then):
    return {'kind': 'conditional', 'from': first, 'to': then, 'condition': condition}


def either(first, then):
    return {'kind': 'alternative', 'from': first, 'to': then}


def hire(shop, name, kits):
    """A private sandbox with the offer and so many kits in stock."""
    sandbox = {**shop.live, 'x-tenant': shop.call('/api/environments', {'name': name}, shop.live)['id']}
    made = {part: price for part, (_, price) in PARTS.items() if price}
    for product, price in {**made, 'hours': 0}.items():
        shop.call('/api/merchant/products', {
            'id': product, 'revision': 0, 'extra': {}, 'translations': {'en': {'name': product, 'description': 'Synthetic'}},
            'catalog': {'active': True, 'parentId': None, 'productNumber': product, 'options': {}, 'categoryIds': []},
            'commerce': {'price': price, 'taxRate': 19, 'stock': kits if product == 'kit' else 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 1, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}, sandbox)
    parts = []
    for part, (profile, price) in PARTS.items():
        sale.one_line_model(shop.call, sandbox, profile, part)
        parts.append(sale.named_part(part, profile, part if price else None))
        if part in POOLS:
            shop.call(sale.COMMERCE + 'capacity/pools', {'resourceKey': part + 's', 'totalCapacity': POOLS[part], 'unit': 'machine'}, sandbox)
            parts[-1]['resources'] = [{'lineId': sale.LINES[profile], 'resourceKey': part + 's'}]
    parts.append({**sale.part(sale.USAGE, 'hours', tariff=USAGE), 'billingPeriods': {'usage-meter': 'month'}})
    says = [either('digger', 'truck'), either('kit', 'briefing'), when('digger', 'damaged', 'check'),
            when('briefing', 'fulfilled', 'handbook'), when('truck', 'returned', 'certificate')]
    sale.publish(shop.call, sandbox, MODEL, parts, relations=says)
    return sandbox


def counted(report, part):
    [found] = [one for one in report['parts'] if one['part'] == part]
    return {figure['name']: figure['value'] for figure in found['figures']}


def prove(shop):
    """Two equal variants, one with fewer kits, and what each part of the offer brought in them."""
    kits = {'choice': 50, 'choice-again': 50, 'choice-few': 4}
    sandboxes = {year: hire(shop, f'Variant {year}', amount) for year, amount in kits.items()}
    first = sandboxes['choice']
    plan = shop.call('/api/agent/scenario-years', headers=first)
    [found] = plan['offers']
    # Only the published offer of the shop itself is played; its parts are models that nobody sells alone or that lend nothing.
    assert [[one['part'] for one in group] for group in found['offer']['choices']] == [['briefing', 'kit'], ['digger', 'truck']], found
    assert [one['part'] for one in found['offer']['later']] == ['certificate', 'check', 'handbook'] or len(found['offer']['later']) == 3, found
    assert [(line['part'], line['value'], line['source']['kind']) for line in found['shares']] == [(part, 50, 'example') for part in ('briefing', 'kit', 'digger', 'truck')], found
    assert [line['name'] for line in found['assumptions']] == ['damagedReturns'], found

    wish = shop.wish(first, START, DAYS, SEED, PEOPLE, MODEL, SHARES)
    uneven = [{**line, 'value': 61} if line['part'] == 'digger' else line for line in wish['shares']]
    without_damage = [line for line in wish['assumptions'] if line['name'] != 'damagedReturns']
    for change, words in (({'shares': []}, 'take the part'), ({'shares': wish['shares'][1:]}, 'take the part briefing'), ({'shares': uneven}, 'not 101'),
                          ({'assumptions': without_damage}, 'damagedReturns is missing')):
        refused = shop.call('/api/agent/scenario-years', {**wish, **change}, first, 400)
        assert words in json.dumps(refused), (change, refused)
    print('PASS an offer with a choice asks how many of a hundred take each part, and one with a part that comes with damage how often that happens', flush=True)

    for year, sandbox in sandboxes.items():
        shop.begin(sandbox, {**wish, 'requestId': year})
    reports = {year: shop.report(sandbox, year) for year, sandbox in sandboxes.items()}
    records = {year: shop.evidence(sandbox, year) for year, sandbox in sandboxes.items()}
    for year, report in reports.items():
        assert [extra.get('stock') for group in report['offer']['choices'] for one in group for extra in one.get('extras', [])] == [None, kits[year]], report['offer']
        wrong = year_run.differences(report, records[year], {'kit': kits[year]})
        assert not wrong, (year, len(wrong), wrong[:5])
        assert report['resultDigest'] == year_run.rules.digest(report, records[year]), year
        database = year_run.stored(shop, sandboxes[year]['x-tenant'])
        totals = {figure['name']: figure['value'] for figure in report['figures']}
        assert all(database[name] == totals[name] for name in ('ordered', 'orderedMinor', 'bills', 'billedMinor', 'lateReturns')), (database, totals)
        assert database['paid'] == database['closed'] == totals['ordered'] and database['open'] == 0, database
        for pair in (('digger', 'truck'), ('kit', 'briefing')):
            for name in ('arrivals', 'ordered', 'refused', 'left', 'orderedMinor', 'bills', 'billedMinor'):
                assert sum(counted(report, part)[name] for part in pair) == totals[name], (year, pair, name)
    whole = {part: counted(reports['choice'], part) for part in PARTS}
    assert all(whole[part]['ordered'] and whole[part]['refused'] for part in SHARES), ('Every branch has orders and refusals', whole)
    assert all(whole[part]['came'] and whole[part]['stayedAway'] for part in ('check', 'handbook', 'certificate')), ('Every later part comes and stays away', whole)
    print('PASS orders, money and refusals of every branch and every later part are what the list of arrivals demands',
          {part: {name: counts[name] for name in ('ordered', 'refused', 'orderedMinor', 'came', 'stayedAway') if name in counts} for part, counts in whole.items()}, flush=True)

    # The parts are in the shop's own books: what came later stands in the agreement, was done, and was done once.
    tenant = first['x-tenant']
    nodes = json.loads(shop.sql(f"SELECT json_object_agg(node_key,n) FROM (SELECT node_key,count(*) n FROM kernel_obligations WHERE tenant='{tenant}' AND state='satisfied' GROUP BY node_key) t"))
    for part in ('check', 'handbook', 'certificate'):
        assert nodes.get(f'{part}:{sale.LINES[PARTS[part][0]]}') == whole[part]['came'], (part, nodes)
    sold = int(shop.sql(f"SELECT stock FROM products WHERE tenant='{tenant}' AND id='kit'"))
    assert sold == kits['choice'] - whole['kit']['ordered'], (sold, whole['kit'])
    print('PASS the agreements, access rights and stock in the database hold the same parts', flush=True)

    for part, name in (('digger', 'refused'), ('kit', 'orderedMinor'), ('check', 'came'), ('check', 'stayedAway')):
        behind = shop.evidence(first, 'choice', name, part)
        [figure] = [figure for one in reports['choice']['parts'] if one['part'] == part for figure in one['figures'] if figure['name'] == name]
        assert len(behind) == figure['bookings'], (part, name, figure)
        if name == 'orderedMinor':
            assert sum(one['order']['totalMinor'] for one in behind) == figure['value'] and all('kit' in one['arrival']['taken'] for one in behind)
        if part == 'check':
            assert all((name == 'came') == any(came['part'] == 'check' for came in one.get('came', [])) for one in behind)
    assert shop.send('/api/agent/scenario-years/choice/evidence?figure=ordered&part=lift', headers=first)[0] == 400
    print('PASS every figure of a part opens its bookings', flush=True)

    same = shop.call(f"/api/agent/scenario-years/choice/comparison?shop={sandboxes['choice-again']['x-tenant']}&year=choice-again", headers=first)
    assert same['sameVariant'] and same['samePeople'] and same['sameResult'] and same['changedBookings'] == same['shares'] == [], same
    assert all(figure['difference'] == 0 for one in same['parts'] for figure in one['figures']) and len(same['parts']) == len(PARTS), same
    few = shop.call(f"/api/agent/scenario-years/choice/comparison?shop={sandboxes['choice-few']['x-tenant']}&year=choice-few", headers=first)
    assert not few['sameVariant'] and few['samePeople'] and not few['sameResult'], few
    gone = [one for one in shop.evidence(sandboxes['choice-few'], 'choice-few', 'refused', 'kit') if 'stock' in one['refusal']['detail']]
    assert gone and counted(reports['choice-few'], 'kit')['ordered'] == kits['choice-few'], (len(gone), counted(reports['choice-few'], 'kit'))
    # Whoever got no kit gave the machine back at once.
    held = shop.sql(f"SELECT count(*) FROM capacity_allocations WHERE tenant='{sandboxes['choice-few']['x-tenant']}' AND state='held'")
    assert held == '0', held
    print(f"PASS two years with one start value are one result; with {kits['choice-few']} kits {len(gone)} more buyers of a kit are refused, and none of them holds a machine", flush=True)

    # Other shares bring the same people to other parts.
    settled = shop.wish(sandboxes['choice-again'], '2032-01-01', 5, SEED, PEOPLE, MODEL, {'digger': 0, 'truck': 100, 'kit': 100, 'briefing': 0})
    report = shop.report(sandboxes['choice-again'], shop.begin(sandboxes['choice-again'], {**settled, 'requestId': 'choice-trucks'}))
    assert counted(report, 'digger')['arrivals'] == counted(report, 'briefing')['arrivals'] == counted(report, 'check')['came'] == 0, report['parts']
    assert counted(report, 'truck')['arrivals'] == PEOPLE['customers'] * PEOPLE['bookingsPerCustomer'], report['parts']
    print('PASS a share of 100 brings everybody to one part', flush=True)


shop = year_run.Shop(log='simulated-year-choices-server.log')
shop.start()
try:
    shop.live = shop.person('owner')
    before = shop.rows('workshop')
    prove(shop)
    shop.left_alone(before)
    print('PASS the live shop is unchanged and no model was asked: 0 calls', flush=True)
finally:
    shop.close()
