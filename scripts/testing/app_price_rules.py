"""Price rules an app brings, over real HTTP: measured before installation, registered for one shop, gone with the app."""
import copy
import uuid

from .app_approval import consent
from .app_reviews import held_by, reviewed
from .eis_contract_suite import DTC_BLUEPRINT, make_wit_component_wat

# Every tenth piece is free: total = unit price * (pieces - pieces / 10), tax on top. This tax leaves 64 bits before
# the largest admitted unit price is reached.
OVERFLOWING = make_wit_component_wat('(i64.mul (local.get $unit_minor) (i64.sub (local.get $qty) (i64.div_u (local.get $qty) (i64.const 10))))')
NET, RATE = '(local.get $net_minor)', '(i64.extend_i32_u (local.get $tax_bps))'
TAX = f'(i64.div_s (i64.mul {NET} {RATE}) (i64.const 10000))'
# The same tax from whole and remaining ten thousandths never does.
TENTH = OVERFLOWING.replace(TAX, f'(i64.add (i64.mul (i64.div_s {NET} (i64.const 10000)) {RATE}) (i64.div_s (i64.mul (i64.rem_s {NET} (i64.const 10000)) {RATE}) (i64.const 10000)))')
assert TENTH != OVERFLOWING
FIFTH = TENTH.replace('(i64.const 10))))', '(i64.const 5))))')
OFFER = {'offerId': 'offer-tenth', 'offerVersion': 1}


def words(text):
    return {locale: text for locale in ('en', 'de', 'fr', 'es')}


def example(name, quantity, total, tax=0, tax_bps=0):
    return {'id': name, 'label': words(name), 'input': {'selectionKey': 'mug', 'unitMinor': 500, 'quantity': quantity, 'taxBps': tax_bps, 'currency': 'EUR'},
            'expected': {'accepted': True, 'totalMinor': total, 'taxMinor': tax, 'reasonCode': 'ok'}}


def package(name):
    return {'id': name, 'version': '1.0.0', 'coreApi': '1', 'runtime': 'declarative', 'name': words('Tenth free'), 'permissions': ['commerce.prices'], 'entities': [], 'actions': [],
            'priceRules': [{'name': 'tenth_free', 'version': '1.0.0', 'label': words('Every tenth piece is free'), 'source': TENTH,
                            'examples': [example('nine', 9, 4500), example('ten', 10, 4500), example('taxed', 25, 13685, 2185, 1900)]}]}


def verify(call, owner):
    """`call(path, body, headers, expected, method)` sends one request, `owner(name)` opens a shop and returns its headers."""
    shop, other = owner('rules'), owner('norules')
    m = package('tenth_' + uuid.uuid4().hex[:8])
    rule = f"app.{m['id']}.tenth_free"

    def rules(headers):
        listed = call('/api/merchant/commerce/eis/evaluators', None, headers)['evaluators']
        return {(e['portId'], e['version']): e['status'] for e in listed if e['portId'].startswith('app.')}

    def install(manifest, expected=200):
        return call('/api/apps', consent({'manifest': manifest}), shop, expected)

    wrong = copy.deepcopy(m)
    wrong['priceRules'][0]['examples'][1]['expected']['totalMinor'] = 5000
    bench = call('/api/developer/examples', {'manifest': wrong}, shop)
    case = next(c for c in bench['examples'] if c['id'].endswith('ten'))
    assert bench['passed'] is False and case['kind'] == 'price' and (case['expected']['totalMinor'], case['observed']['totalMinor']) == (5000, 4500), bench
    refused = install(wrong, 400)['errors'][0]
    assert refused['pointer'] == '/priceRules/0/examples/1/expected' and not rules(shop), refused
    without = {**copy.deepcopy(m), 'permissions': []}
    assert 'commerce.prices' in install(without, 400)['errors'][0]['detail']
    print('PASS a price rule whose example gives another total is measured, named and never registered')

    setup = {'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
             'mandates': [{'id': 'm-op', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}],
             'blueprints': [DTC_BLUEPRINT],
             'offers': [{'id': 'offer-tenth', 'modelLockId': f"{DTC_BLUEPRINT['modelId']}@{DTC_BLUEPRINT['version']}", 'offerVersion': 1,
                         'parameters': {'unitMinor': 500}, 'active': True}]}
    for headers in (shop, other):
        call('/api/merchant/commerce/eis/setup', setup, headers)

    def quote(headers, version='1.0.0', expected=200):
        value = {'selectionKey': 'mug', 'unitMinor': 500, 'quantity': 10, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR', 'timeEpochSecs': 1700000000}
        out = call('/api/merchant/commerce/eis/execute', {'verb': 'request_quote', 'args': {**OFFER, 'valuationPortId': f'{rule}@{version}', 'valuationInput': value}},
                   {**headers, 'Idempotency-Key': uuid.uuid4().hex}, expected)
        return out['result']['quote']['totalMinor'] if expected == 200 else out['errors'][0]['detail']

    # The name of an app's rule is taken before and after the app is there: nobody registers other code under it.
    foreign = {'portId': rule, 'version': '1.0.0', 'sourceWat': FIFTH, 'unitSchema': {}}

    def taken():
        for path, body in (('evaluators', foreign), ('setup', {'evaluators': [foreign]})):
            refused = call('/api/merchant/commerce/eis/' + path, body, shop, 409)['errors'][0]['detail']
            assert 'belong to installed apps' in refused, refused

    taken()
    assert rules(shop) == {}, rules(shop)
    install(m)
    taken()
    assert rules(shop) == {(rule, '1.0.0'): 'active'} and rules(other) == {}, (rules(shop), rules(other))
    assert quote(shop) == 4500
    assert quote(other, expected=400).endswith('is not registered')
    print('PASS an installed price rule answers a kernel quote of its shop and is unknown in another shop, and its name cannot be registered by hand')

    def switch(active):
        installed = next(p for p in call('/api/apps', None, shop)['packages'] if p['id'] == m['id'])
        call('/api/apps/' + m['id'], {'active': active, 'revision': installed['revision']}, shop, method='PUT')

    switch(False)
    assert rules(shop) == {(rule, '1.0.0'): 'retired'}
    assert quote(shop, expected=400).endswith('is not registered')
    switch(True)
    assert rules(shop) == {(rule, '1.0.0'): 'active'} and quote(shop) == 4500
    print('PASS switching the app off retires its rule for new quotes, switching it on offers it again')

    changed = copy.deepcopy(m)
    changed['version'] = '1.1.0'
    changed['priceRules'][0].update(source=FIFTH, examples=[example('ten', 10, 4000)])
    assert 'new version' in install(changed, 409)['errors'][0]['detail']
    assert quote(shop) == 4500
    changed['priceRules'][0]['version'] = '1.1.0'
    install(changed)
    assert rules(shop) == {(rule, '1.0.0'): 'retired', (rule, '1.1.0'): 'active'}
    assert quote(shop, '1.1.0') == 4000 and quote(shop, expected=400).endswith('is not registered')
    print('PASS a changed rule needs a new version; the update retires the old one and prices with the new one')

    # A private environment prices with the draft while the live shop keeps its rule.
    stage = call('/api/environments', {'name': 'Price rule stage'}, shop)['id']
    draft = copy.deepcopy(changed)
    draft['version'] = '1.2.0'
    draft['priceRules'][0].update(version='1.2.0', source=TENTH, examples=[example('ten', 10, 4500)])

    def saved(manifest):
        return call('/api/developer/import', {'environment': stage, 'prompt': 'Every tenth again', 'summary': m['name'], 'manifest': manifest}, shop)

    # Its examples pass, but the economics review also asks for amounts nobody wrote down.
    limited = copy.deepcopy(draft)
    limited['version'] = '1.1.9'
    limited['priceRules'][0].update(version='1.1.9', source=OVERFLOWING)
    assert set(held_by(call.base, shop, saved(limited), 'economics')) == {'decision_refused'}, 'A tax that overflows has to stop the release'
    build = saved(draft)
    call(f"/api/developer/builds/{build['id']}/stage", {'approve': True, 'digest': build['digest']}, shop)
    inside = rules({**shop, 'x-tenant': stage})
    assert inside.get((rule, '1.2.0')) == 'active' and (rule, '1.2.0') not in rules(shop), inside
    change = next(c for c in call(f'/api/environments/{stage}/diff', None, shop)['changes'] if c['key'] == 'app:' + m['id'])
    release = {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}
    call(f'/api/environments/{stage}/release', release, shop, 409)
    overview = reviewed(call.base, shop, build)
    economics = next(r for r in overview['reviews'] if r['role'] == 'economics')
    evidence = economics['review']['evidence']
    assert economics['state'] == 'passed' and evidence['lookedFor']['priceRules'] == 1 and evidence['decisions'] > 100, evidence
    call(f'/api/environments/{stage}/release', release, shop)
    assert rules(shop)[(rule, '1.2.0')] == 'active' and rules(shop)[(rule, '1.1.0')] == 'retired', rules(shop)
    assert quote(shop, '1.2.0') == 4500 and rules(other) == {}
    print('PASS a price rule reaches the live shop with the reviewed release of its app and stays in the private environment before that')
