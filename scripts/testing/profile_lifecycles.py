"""Exercise native obligations before and after a successor release, using a fresh minimal DB per selection."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import uuid

from module_isolation import ROOT, database, migrate, replica, request, sql

SCENARIOS = {
    'rental': ('loan',),
    'booking-capacity': ('slot',),
    'subscription': ('plan',),
    'digital-access': ('access',),
    'membership-access': ('plan', 'access'),
    'services': ('slot', 'access'),
    'combined-messdienst': ('slot', 'plan', 'loan'),
}
MERCHANT = '/api/merchant/commerce/'
BUYER = '/store-api/commerce/'


def issue(base, merchant, shop, entries):
    model = dict(id='custom-' + uuid.uuid4().hex[:8], version='1.0.0', entries=[])
    lines = []
    for key in entries:
        capability = 'inventory.reservations' if key == 'slot' else 'orders.fulfilment'
        model['entries'].append(dict(kind='capability', entryId=key, capability=capability, version='^1'))
        subject = dict(tenant=shop, source='app:training', resourceType='access', id=key, version='1')
        line = dict(entry=key, subject=subject, commitment=dict(kind='grant_access'),
                    charge=dict(kind='once'), grossMinor=0, taxRateBasisPoints=1900)
        if key == 'plan':
            line.update(charge=dict(kind='recurring', period='month', timing='advance'), grossMinor=119)
        if key in ('slot', 'loan'):
            line.update(term=dict(startEpochSecs=2100000000, endEpochSecs=2100003600),
                        commitment=dict(kind='reserve_window' if key == 'slot' else 'loan_and_return'))
            if key == 'slot':
                subject.update(source='inventory', resourceType='room')
                request(base, MERCHANT+'capacity/pools', dict(resourceKey=key, totalCapacity=1, unit='session'), merchant)
            else:
                subject.update(source='app:garage', resourceType='equipment')
        lines.append(line)
    spec = dict(rootId=model['id'], definitions=[model])
    lock = request(base, MERCHANT+'models/compile', spec, merchant)
    offer = dict(modelId=model['id'], modelVersion='1.0.0', compiledDigest=lock['digest'],
                 offerId='selection', offerVersion=1, currency='EUR', ttlSeconds=300, lines=lines)
    request(base, MERCHANT+'offers/publish', offer, merchant)
    buyer = {'x-tenant': shop, 'x-commerce-buyer-token': uuid.uuid4().hex}
    selection = dict(offerId='selection', offerVersion=1, quantity=1)
    quote = request(base, BUYER+'offers/quote', selection, buyer)
    assert quote['terms']['dueNowMinor'] == (119 if 'plan' in entries else 0)
    key = dict(quoteId=quote['quoteId'], idempotencyKey=uuid.uuid4().hex)
    receipt = request(base, BUYER+'quotes/accept', key, buyer)
    assert receipt['terms']['modelLock']['digest'] == lock['digest']
    assert len(receipt['records']) == len(entries) == len(receipt['obligations'])
    model['version'] = '2.0.0'
    model['entries'].append(dict(kind='capability', entryId='new', capability='orders.fulfilment', version='^1'))
    successor = request(base, MERCHANT+'models/compile', spec, merchant)
    assert successor['digest'] != lock['digest']
    assert request(base, BUYER+'offers?profileId='+model['id'], headers=buyer)['offers'] == []
    return buyer, key, receipt


def service(base, merchant, buyer, key, receipt, entries):
    def read_old():
        assert request(base, BUYER+'quotes/receipt', key, buyer) == receipt
        assert request(base, BUYER+'quotes/accept', key, buyer) == receipt
        agreement = request(base, MERCHANT+'agreements/'+receipt['agreementId'], headers=merchant)
        assert agreement['acceptance'] == receipt
    read_old()
    data = request(base, MERCHANT+'overview', headers=merchant)
    for record in receipt['records']:
        uid = record['id']
        if record['kind'] == 'rental':
            current = next(r for r in data['rentals'] if r['id'] == uid)
            assert current['orderId'] == receipt['orderId']
            for action in ('handover', 'return_clean', 'close'):
                change = dict(id=uid, action=action, revision=current['revision'])
                current = request(base, MERCHANT+'rentals/transition', change, merchant)['rental']
            assert current['state'] == 'closed'
        elif record['kind'] == 'capacity_allocation':
            allocations = request(base, MERCHANT+'capacity/slot', headers=merchant)['allocations']
            active = next(r for r in allocations if r['id'] == uid)
            assert active['orderId'] == receipt['orderId'] and active['state'] == 'committed'
            assert request(base, MERCHANT+'capacity/release', dict(id=uid), merchant)['released']
        else:
            assert record['kind'] == 'entitlement'
            current = next(r for r in data['entitlements'] if r['id'] == uid)
            assert current['orderId'] == receipt['orderId']
            if 'plan' in entries:
                assert current['state'] == 'pending'
                for outcome, state in [('paid', 'active'), ('declined', 'suspended')]:
                    directive = dict(entitlementId=uid, revision=current['revision'],
                                     subscriptionStatus='active', cycleOutcome=outcome)
                    current = request(base, MERCHANT+'entitlements/cycle', directive, merchant)['entitlement']
                    assert current['state'] == state
            else:
                assert current['state'] == 'active'
            revoke = dict(id=uid, action='revoke', revision=current['revision'])
            assert request(base, MERCHANT+'entitlements/transition', revoke, merchant)['state'] == 'revoked'
    read_old()


def run(binary, profile):
    entries = SCENARIOS[profile]
    with tempfile.TemporaryDirectory() as work, database() as url:
        lock = Path(work) / 'profile.lock.json'
        lock.write_bytes(subprocess.check_output([binary, '--profile-lock', ROOT / f'crates/host/profiles/{profile}.json']))
        assert not {'catalog', 'marketing', 'customers'} & set(json.loads(lock.read_text())['lock']['selected']['modules'])
        env = dict(os.environ, DATABASE_URL=url, SEED_DEMO='false', DB_POOL_MAX='4', DB_POOL_MIN='0',
                   RUST_LOG='error', APP_SERVICES='{}', ALLOW_PUBLIC_SIGNUP='true', MERCHANT_TOKEN=uuid.uuid4().hex)
        for k in ('VEYNDO_PROJECTS_FILE', 'DATABASE_RUNTIME_URL', 'QDRANT_URL'):
            env.pop(k, None)
        migrate(binary, lock, env)
        with replica(binary, lock, env, 'http') as base:
            shop = 'life-' + uuid.uuid4().hex[:12]
            user = request(base, '/api/auth/register', dict(workspaceId=shop, workspaceName='Lifecycle',
                           name='Operator', email='proof@example.test', password='Example-2030-only!'))
            merchant = {'x-tenant': shop, 'Authorization': 'Bearer ' + user['token']}
            buyer, key, receipt = issue(base, merchant, shop, entries)
        with replica(binary, lock, env, 'http') as base:
            service(base, merchant, buyer, key, receipt, entries)
            assert sql(url, "SET rac.system='on'; SELECT count(*) FROM business_model_agreements") == '1'
        print('PASS', profile, '+'.join(entries), 'v1 serviced after v2 and restart, replay still unique', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/veyndo')
    parser.add_argument('profiles', nargs='*')
    args = parser.parse_args()
    for profile in args.profiles or SCENARIOS:
        run(args.binary.resolve(), profile)
