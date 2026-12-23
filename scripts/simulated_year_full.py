#!/usr/bin/env python3
"""A whole year of a rental business on a release build: 365 days, 500 customers, 120 machines, two variants.

It runs on request only, because it takes many minutes. Build first with `cargo build --release --locked --bins`. The rules a
year has to agree with are computed from its list of arrivals by `testing/expected_year.py`, which shares no code with the shop.
"""
import json
import os
import time
from testing import year_run
from testing.runtime import ROOT, stale_binary
from testing.year_run import Shop, answer_times, differences, stored, watched

START, DAYS, SEED = '2031-01-01', 365, 2031
PEOPLE = {'customers': 500, 'bookingsPerCustomer': 3}
USAGE = {'baseMinor': 500, 'includedUnits': 100, 'minorPerUnit': 150}
MANY, FEW = 120, 60
HOURS = 5 * 3_600
SUMS = ('ordered', 'orderedMinor', 'bills', 'billedMinor', 'lateReturns')

binary = ROOT / 'target/release/veyndo'
newer = stale_binary(binary)
if newer is not None:
    raise SystemExit(f'target/release/veyndo is missing or older than {newer}; run cargo build --release --locked --bins first')

shop = Shop(binary=binary, log='simulated-year-full-server.log')
shop.start()
try:
    shop.live = shop.person('owner')
    sandboxes = {'year-a': shop.variant('Variant A', MANY, USAGE), 'year-again': shop.variant('Variant A again', MANY, USAGE),
                 'year-b': shop.variant('Variant B', FEW, USAGE)}
    before = shop.rows('workshop')
    quiet = answer_times(shop, 20)
    reports, found, beside = {}, {}, []
    for year, sandbox in sandboxes.items():
        begun = time.monotonic()
        with watched(shop) as samples:
            shop.begin(sandbox, {**shop.wish(sandbox, START, DAYS, SEED, PEOPLE), 'requestId': year})
            while shop.run(sandbox, year)['state'] in ('queued', 'running'):
                beside.append(answer_times(shop, 20))
                time.sleep(20)
                assert time.monotonic() - begun < HOURS
        report = reports[year] = shop.report(sandbox, year)
        busy = sorted(count for count, _ in samples)
        print(f"{year}: {time.monotonic() - begun:.0f} s, {report['requests']} requests in {report['elapsedSeconds']} s of work, "
              f"connections at work: median {busy[len(busy) // 2]}, at most {busy[-1]}; load of the machine {os.getloadavg()[0]:.0f}", flush=True)
        found[year] = shop.evidence(sandbox, year)
        assert len({one['arrival']['customer'] for one in found[year]}) == PEOPLE['customers'] and len(found[year]) == 1_500
        wrong = differences(report, found[year])
        assert not wrong, (year, len(wrong), wrong[:5])
        assert report['resultDigest'] == year_run.rules.digest(report, found[year])
        counted, database = {figure['name']: figure['value'] for figure in report['figures']}, stored(shop, sandbox['x-tenant'])
        assert {name: database[name] for name in SUMS} == {name: counted[name] for name in SUMS}, (database, counted)
        assert database['paid'] == database['closed'] == counted['ordered'] and database['open'] == 0, database
        assert all(counted[name] > 0 for name in ('refused', 'left', 'lateReturns', 'latePayments', 'bills')), counted
        print('PASS refusals, due dates, late marks, bills and figures are what the list of arrivals demands', counted, flush=True)

    a, again, b = (reports[year] for year in ('year-a', 'year-again', 'year-b'))
    assert a['variantDigest'] == again['variantDigest'] != b['variantDigest']
    assert a['resultDigest'] == again['resultDigest'] != b['resultDigest']
    compare = lambda other: shop.call(f"/api/agent/scenario-years/year-a/comparison?shop={sandboxes[other]['x-tenant']}&year={other}", headers=sandboxes['year-a'])
    same, other = compare('year-again'), compare('year-b')
    assert same['sameVariant'] and same['samePeople'] and same['sameResult'] and same['changedBookings'] == [], same
    assert all(figure['difference'] == 0 for figure in same['figures'])
    print('PASS the same start value twice gives the same result digest, and equal variants show no difference', a['resultDigest'], flush=True)
    assert not other['sameVariant'] and other['samePeople'] and not other['sameResult'], other
    refused = next(figure for figure in other['figures'] if figure['name'] == 'refused')
    expected = {year: sum(outcome == 'refused' for outcome in year_run.rules.outcomes([one['arrival'] for one in found[year]], machines).values())
                for year, machines in (('year-a', MANY), ('year-b', FEW))}
    assert (refused['left'], refused['right']) == (expected['year-a'], expected['year-b']) and refused['right'] > refused['left']
    print(f"PASS {FEW} instead of {MANY} machines refuse {refused['right']} instead of {refused['left']} customers, as computed", flush=True)

    # The visitors of the measurement opened carts of their own.
    shop.left_alone(before, {'carts'})
    print('PASS the live shop is unchanged and no model was asked: 0 calls', flush=True)
    middle = sorted(beside, key=lambda one: one['median'])[len(beside) // 2]
    worst = max(beside, key=lambda one: one['p95'])
    print(f'a visitor of the live shop waits {quiet} ms alone; beside a year {middle} ms in the middle one of {len(beside)} samples and {worst} ms in the slowest', flush=True)
    assert middle['median'] < 3 * quiet['median'] + 25, 'A year slows the live shop down'
    print(json.dumps({'digests': {year: report['resultDigest'] for year, report in reports.items()}}), flush=True)
finally:
    shop.close()
