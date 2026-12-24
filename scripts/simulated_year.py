#!/usr/bin/env python3
"""A year of a rental business in private sandboxes, in its short form for the daily checks.

Another program computes from the list of arrivals whom the shop has to refuse, when every loan is due and what every month
costs; the run has to agree exactly. `simulated_year_full` asks the same of a whole year with 500 customers and 120 machines.
"""
import json
import time
from testing import year_run
from testing.year_run import Shop, answer_times, differences, stored, watched

START, DAYS, SEED = '2031-01-20', 30, 11
PEOPLE = {'customers': 10, 'bookingsPerCustomer': 3, 'leadDays': 4, 'bookedDays': 8, 'usagePerDay': 5, 'leavers': 20,
          'latePayers': 30, 'paymentDelay': 6, 'lateReturns': 30, 'returnDelay': 3}
USAGE = {'baseMinor': 500, 'includedUnits': 20, 'minorPerUnit': 150}
MANY, FEW = 6, 3
CLOCK = '/api/agent/scenario-clock'

shop = Shop()
shop.start()
try:
    shop.live = shop.person('owner')
    first = shop.variant('Variant A', MANY, USAGE)
    twin = shop.variant('Variant A again', MANY, USAGE)
    fewer = shop.variant('Variant B', FEW, USAGE)
    broken = shop.variant('Variant A broken off', MANY, USAGE)
    before = shop.rows('workshop')

    # A clock that can be set exists only in a private sandbox. The server says so, and the database says so to everybody.
    later = 1_924_992_000
    refused = shop.call(CLOCK, {'at': later}, shop.live, 409)
    assert 'private sandbox' in json.dumps(refused), refused
    for tenant in ('workshop', 'stage-00000000000000000000'):
        done = shop.psql(f"INSERT INTO sandbox_clocks(tenant,stands_at) VALUES('{tenant}',to_timestamp({later}))")
        assert done.returncode and 'Only a private sandbox has a clock that can be set' in done.stderr, done
    done = shop.psql(f"UPDATE sandbox_clocks SET tenant='workshop'")
    clerk = {**shop.person('clerk', 'viewer', json.dumps(['assistant.use', 'catalog.read', 'orders.read'])), 'x-tenant': first['x-tenant']}
    assert shop.send(CLOCK, {'at': later}, clerk)[0] == 403
    assert shop.sql('SELECT count(*) FROM sandbox_clocks') == '0'
    print('PASS the clock of the live shop cannot be set, neither by its owner nor in the database', flush=True)

    wish = shop.wish(first, START, DAYS, SEED, PEOPLE)
    for change, words in (({'startDate': '2020-01-01'}, 'or later'), ({'offer': 'offer:nothing@1.0.0'}, 'cannot be run')):
        refused = shop.call('/api/agent/scenario-years', {**wish, **change}, first, 409)
        assert words in json.dumps(refused), refused
    assert shop.send('/api/agent/scenario-years', wish, shop.live)[0] == 409
    assert shop.send('/api/agent/scenario-years', {**wish, 'days': 367}, first)[0] == 400

    # Three years are asked for at once; the installation works on one of them at a time.
    begun = time.monotonic()
    with watched(shop) as samples:
        years = {name: shop.begin(sandbox, {**wish, 'requestId': name}) for name, sandbox in (('year-a', first), ('year-again', twin), ('year-b', fewer))}
        assert shop.begin(first, {**wish, 'requestId': 'year-a'}) == 'year-a', 'The same request again is the same run'
        assert 'already used' in json.dumps(shop.call('/api/agent/scenario-years', {**wish, 'requestId': 'year-a', 'seed': 12}, first, 409))
        assert 'not over' in json.dumps(shop.call('/api/agent/scenario-years', {**wish, 'requestId': 'another'}, first, 409))
        assert 'not over' in json.dumps(shop.call(CLOCK, {'at': later}, first, 409)), 'A running year sets the clock itself'
        sandboxes = {'year-a': first, 'year-again': twin, 'year-b': fewer}
        reports = {year: shop.report(sandbox, year) for year, sandbox in sandboxes.items()}
    assert max(years for _, years in samples) == 1, 'Two years never work at the same time'
    spent = {year: (report['requests'], report['elapsedSeconds']) for year, report in reports.items()}
    print(f'three years: {spent} requests and seconds, {time.monotonic() - begun:.0f} s together, at most {max(busy for busy, _ in samples)} connections at work', flush=True)

    found = {year: shop.evidence(sandboxes[year], year) for year in sandboxes}
    for year, report in reports.items():
        wrong = differences(report, found[year])
        assert not wrong, (year, len(wrong), wrong[:5])
        assert report['resultDigest'] == year_run.rules.digest(report, found[year])
    counts = {figure['name']: figure['value'] for figure in reports['year-a']['figures']}
    assert all(counts[name] > 0 for name in ('refused', 'left', 'lateReturns', 'missing', 'latePayments', 'bills')), ('Every kind of case has to occur', counts)
    print('PASS refusals, due dates, late marks, bills and every figure are what the list of arrivals demands', counts, flush=True)
    for year, sandbox in sandboxes.items():
        counted, database = {figure['name']: figure['value'] for figure in reports[year]['figures']}, stored(shop, sandbox['x-tenant'])
        assert {name: database[name] for name in ('ordered', 'orderedMinor', 'bills', 'billedMinor', 'lateReturns')} == {name: counted[name] for name in ('ordered', 'orderedMinor', 'bills', 'billedMinor', 'lateReturns')}, (database, counted)
        assert database['paid'] == database['closed'] == counted['ordered'] and database['open'] == 0, database
    print('PASS the orders, bills and obligations in the database add up to the figures', flush=True)

    # Every figure opens exactly the records it was counted from.
    for figure in reports['year-b']['figures']:
        behind = shop.evidence(fewer, 'year-b', figure['name'])
        assert len(behind) == figure['bookings'], figure
        if figure['name'] == 'refused':
            assert all(one['refusal']['status'] == 409 and 'Insufficient capacity' in one['refusal']['detail'] for one in behind)
        if figure['name'] == 'lateReturns':
            assert all(any(duty['overdueAt'] for duty in one['obligations']) for one in behind)
        if figure['name'] == 'orderedMinor':
            assert sum(one['order']['totalMinor'] for one in behind) == figure['value']
            order = shop.call('/api/merchant/orders/' + behind[0]['order']['id'], headers=fewer)
            assert order['id'] == behind[0]['order']['id']
    print('PASS every figure opens its bookings, refusals and obligations', flush=True)

    a, again, b = (reports[year] for year in ('year-a', 'year-again', 'year-b'))
    assert a['variantDigest'] == again['variantDigest'] != b['variantDigest']
    assert a['resultDigest'] == again['resultDigest'] != b['resultDigest']
    compare = lambda other, year: shop.call(f"/api/agent/scenario-years/year-a/comparison?shop={other['x-tenant']}&year={year}", headers=first)
    same = compare(twin, 'year-again')
    assert same['sameVariant'] and same['samePeople'] and same['sameResult'] and same['changedBookings'] == same['assumptions'] == [], same
    assert all(figure['difference'] == 0 for figure in same['figures'])
    print('PASS the same people in two equal variants give the same result digest and no difference', flush=True)
    other = compare(fewer, 'year-b')
    assert not other['sameVariant'] and other['samePeople'] and not other['sameResult'], other
    expected = {year: year_run.rules.figures(year_run.rules.bookings([one['arrival'] for one in found[year]], reports[year]['offer']), reports[year]['offer'], reports[year]['calendar']) for year in ('year-a', 'year-b')}
    assert {figure['name']: figure['difference'] for figure in other['figures']} == {name: expected['year-b'][name][0] - value for name, (value, _) in expected['year-a'].items()}
    more = next(figure for figure in other['figures'] if figure['name'] == 'refused')
    assert more['right'] > more['left']
    print(f"PASS {FEW} instead of {MANY} machines refuse {more['right']} instead of {more['left']} customers, as computed", flush=True)

    # The server dies in the middle of a year. Another worker takes the run over once the lease is gone.
    year = shop.begin(broken, {**wish, 'requestId': 'year-broken'})
    for crash in range(2):
        until = time.monotonic() + 120
        while not shop.run(broken, year)['scenario']['progress'] or shop.run(broken, year)['scenario']['progress']['days'] < 8 + 12 * crash:
            assert time.monotonic() < until
        shop.kill()
        shop.sql("UPDATE tasks SET run_until=now()-interval '1 second' WHERE run_state='running'")
        shop.start()
    survived = shop.report(broken, year)
    assert survived['resultDigest'] == a['resultDigest'], differences(survived, shop.evidence(broken, year))[:5]
    assert shop.sql('SELECT count(*) FROM simulated_members') == '0' == shop.sql('SELECT count(*) FROM simulated_bookings WHERE work IS NOT NULL')
    print('PASS a year goes on after two crashes of the server and ends with the same result digest', flush=True)

    # A year can be stopped. What it recorded stays, and the sandbox is free for the next one.
    refused = shop.call('/api/agent/scenario-years', {**wish, 'requestId': 'too-early'}, broken, 409)
    assert 'or later' in json.dumps(refused), refused
    year = shop.begin(broken, {**wish, 'requestId': 'year-stopped', 'startDate': '2032-01-01'})
    until = time.monotonic() + 120
    while (shop.run(broken, year)['scenario']['progress'] or {'arrivals': 0})['arrivals'] < 3:
        assert time.monotonic() < until
    shop.call(f'/api/agent/scenarios/{year}/stop', {}, broken)
    assert shop.run(broken, year)['state'] == 'cancelled'
    kept = shop.evidence(broken, year)
    time.sleep(3)
    assert shop.evidence(broken, year) == kept and kept, 'A stopped year records nothing more'
    assert shop.sql('SELECT count(*) FROM simulated_members') == '0' == shop.sql('SELECT count(*) FROM simulated_bookings WHERE work IS NOT NULL')
    assert shop.send(f"/api/agent/scenario-years/year-a/comparison?shop={broken['x-tenant']}&year={year}", headers=first)[0] == 409
    print('PASS a stopped year keeps what it recorded and holds nothing', flush=True)

    # One deadline on the clock of the machine instead of the shop's: the hold of a cart. The year has to notice.
    shop.sql("""CREATE FUNCTION synthetic_deadline() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
        NEW.expires_at := now() + (NEW.expires_at - economic_now()); RETURN NEW; END $$;
        CREATE TRIGGER synthetic_deadline BEFORE INSERT ON capacity_allocations FOR EACH ROW EXECUTE FUNCTION synthetic_deadline()""")
    wrong = shop.over(broken, shop.begin(broken, {**wish, 'requestId': 'year-wrong', 'startDate': '2033-01-01'}), 600)
    assert wrong['state'] == 'failed' and 'has ended' in wrong['error']['detail'], (wrong['state'], wrong['error'])
    shop.sql('DROP TRIGGER synthetic_deadline ON capacity_allocations; DROP FUNCTION synthetic_deadline')
    print('PASS one deadline on the system time stops the year:', wrong['error']['detail'], flush=True)

    # The clock of a sandbox can be set by hand, only forward, and what is due by then is done.
    now = shop.call('/api/agent/scenario-years', headers=twin)['clock']
    assert shop.tool('merchant.scenario.clock.set', {'at': now + 86_400}, twin)['clock'] == now + 86_400
    assert 'forward' in json.dumps(shop.call(CLOCK, {'at': now}, twin, 409))
    done = shop.psql(f"UPDATE sandbox_clocks SET stands_at=stands_at-interval '1 day' WHERE tenant='{twin['x-tenant']}'")
    assert done.returncode and 'only goes forward' in done.stderr, done

    listed = shop.tool('merchant.scenario.year.plan', {}, first)['years']
    assert {(one['shop'], one['id']) for one in listed} == {(first['x-tenant'], 'year-a'), (twin['x-tenant'], 'year-again'), (fewer['x-tenant'], 'year-b'), (broken['x-tenant'], 'year-broken')}, listed
    stranger = {**shop.person('stranger'), 'x-tenant': first['x-tenant']}
    assert shop.call('/api/agent/scenario-years', headers=stranger)['years'] == []
    assert shop.send('/api/agent/scenario-years/year-a/evidence', headers=stranger)[0] == 404

    shop.left_alone(before)
    print('PASS the live shop is unchanged and no model was asked: 0 calls', flush=True)

    quiet = answer_times(shop, 6)
    year = shop.begin(broken, {**wish, 'requestId': 'year-beside', 'startDate': '2034-01-01'})
    while shop.run(broken, year)['state'] == 'queued':
        time.sleep(.1)
    beside = answer_times(shop, 6)
    assert shop.run(broken, year)['state'] in ('queued', 'running'), 'The year was over before the measurement was'
    shop.call(f'/api/agent/scenarios/{year}/stop', {}, broken)
    print(f'a visitor of the live shop waits {quiet} ms alone and {beside} ms beside a year', flush=True)
finally:
    shop.close()
