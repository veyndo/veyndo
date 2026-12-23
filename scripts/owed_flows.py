#!/usr/bin/env python3
"""What agreements owe, in models, rules and flows over HTTP: the relations of a composed model order its obligations, flows react to them and are refused where a person is, and a flow names shop-specific values as inputs; synthetic data only."""
import copy
import json
from pathlib import Path
import time
import uuid

import agreed_terms as base
from agreed_terms import READING, SUFFIX, check, request, sql
from testing.app_approval import consent
from testing.late_service import late_service
from testing.model_plans import bundle_digest, model_digest
from testing.published_sale import ACCESS, COMMERCE, GOODS, LOAN, SERVICE, cart_lines, part
from testing.usage_agreement import bind, publish_tariff

LANGUAGES = ('en', 'de', 'es', 'fr')
AUTOMATION = '/api/automation/'
EXPORT, IMPORT = (COMMERCE + 'handover/' + way for way in ('export', 'import'))
CONTACTS = Path(__file__).parents[1] / 'extensions/apps/assistant-examples/integration.json'


def named(text):
    return {language: text for language in LANGUAGES}


def compose(shop, model, parts, relations, expected=200, **more):
    return request(COMMERCE + 'models/compile', {
        'rootId': model, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': relations, **more}, shop.auth, expected)


def publish(shop, model, parts, relations):
    preview = compose(shop, model, parts, relations, previewOnly=True)
    compose(shop, model, parts, relations, reviewedDigest=preview['reviewedDigest'])
    return {'id': f'offer:{model}@1.0.0', 'modelId': model, 'offerPlan': preview['offerPlan'], 'parts': parts}


def course_with_goods(shop):
    """Parts that send goods and give access, each at the price of a product."""
    return [part(GOODS, shop.product(25.0)), part(ACCESS, shop.product(40.0))]


def items(shop, sold):
    """The cart lines that buy a published composition without a time."""
    return cart_lines(request, shop.public, shop.tenant, sold)


def owed(shop, order):
    answer = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)
    return {node['nodeKey']: node['state'] for node in answer['obligations']}


def move(shop, order, kind, state, expected=200, **more):
    revision = request(f'/api/merchant/orders/{order}', headers=shop.auth)['revision']
    return request(f'/api/merchant/orders/{order}/transition', {
        'kind': kind, 'state': state, 'revision': revision, 'requestKey': str(uuid.uuid4()), **more}, shop.auth, expected)


def withdraw(shop, order, *articles, expected=200):
    """A buyer withdraws the order, or one piece of each of these articles, and the shop accepts it."""
    cart = request('/store-api/checkout/cart', {}, shop.public)
    asked = request('/store-api/legal/requests', {
        'kind': 'withdrawal', 'name': 'Terms Buyer', 'email': f'buyer-{SUFFIX}@example.test', 'reference': 'as claimed', 'message': 'I withdraw',
        'requestKey': uuid.uuid4().hex}, {**shop.public, 'sw-context-token': cart['token']})
    part = {'positions': [{'id': article, 'quantity': 1} for article in articles]} if articles else {}
    return request(f"/api/merchant/legal/requests/{asked['id']}", {
        'revision': 1, 'state': 'completed', 'note': 'Checked', 'orderReference': order, **part}, shop.auth, expected, method='PUT')


def relations(shop):
    """A part that starts after another waits for it in every order, and the reviewed digest covers that."""
    parts = course_with_goods(shop)
    first = {'kind': 'depends_on', 'from': 'physical-goods', 'to': 'digital-access'}
    plain = compose(shop, 'school', parts, [], previewOnly=True)
    ordered = compose(shop, 'school', parts, [first], previewOnly=True)
    assert plain['digest'] != ordered['digest'] and plain['reviewedDigest'] != ordered['reviewedDigest']
    compose(shop, 'school', parts, [first], 409, reviewedDigest=plain['reviewedDigest'])
    for refused in ([first, {**first, 'from': 'digital-access', 'to': 'physical-goods'}], [{**first, 'to': 'rental'}],
                    [{**first, 'kind': 'shared_resource', 'resourceKey': 'device'}], [{**first, 'offsetSecs': 60}]):
        compose(shop, 'school', parts, refused, 400, previewOnly=True)
    school, bundle = publish(shop, 'school', parts, [first]), publish(shop, 'bundle', parts, [])
    check('The reviewed digest covers the relations of a model; a circle, an unknown part, a relation the parts cannot keep and a field of another kind are refused')

    at_once = shop.buy(items(shop, bundle), 'bundle')['id']
    assert owed(shop, at_once) == {'physical-goods:goods-delivery': 'ready', 'digital-access:digital-unlock': 'satisfied'}
    order = shop.buy(items(shop, school), 'school')['id']
    assert owed(shop, order) == {'physical-goods:goods-delivery': 'ready', 'digital-access:digital-unlock': 'pending'}
    assert right_of(shop, at_once)['state'] == 'active'
    right = right_of(shop, order)
    asked = {'id': right['id'], 'action': 'activate', 'revision': right['revision']}
    refused = request(COMMERCE + 'entitlements/transition', asked, shop.auth, 409)
    assert right['state'] == 'pending' and 'waits for an earlier one' in json.dumps(refused), refused
    move(shop, order, 'payment', 'paid')
    move(shop, order, 'delivery', 'shipped')
    assert owed(shop, order)['digital-access:digital-unlock'] == 'pending' and right_of(shop, order) == right
    move(shop, order, 'delivery', 'delivered')
    assert set(owed(shop, order).values()) == {'satisfied'} and right_of(shop, order)['state'] == 'active'
    check('An order of the model waits as the relation says: access starts by itself once the paid goods are delivered, and at once without a relation')

    order = shop.buy(items(shop, school), 'unpaid', paymentMethodId='bank-transfer')['id']
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    assert owed(shop, order)['digital-access:digital-unlock'] == 'ready' and right_of(shop, order)['state'] == 'pending'
    move(shop, order, 'payment', 'paid')
    assert set(owed(shop, order).values()) == {'satisfied'} and right_of(shop, order)['state'] == 'active'
    check('Goods that arrive before the payment give no access; the payment does')
    in_a_row(shop, parts[1])
    within_another(shop, parts)


PARALLEL, STARTS_AFTER = 'parallel', 'depends_on'
# What each other kind of relation has to state beside its two parts.
DETAILS = {'conditional': {'condition': 'fulfilled'}, 'shared_resource': {'resourceKey': 'device'}, 'shared_settlement': {'settlementGroup': 'invoice'},
           'compensates_with': {'compensationPolicy': 'terminate'}, 'temporal_coupling': {'offsetSecs': 900, 'temporalAnchor': 'after_completion'}}


def between(kind, first, then):
    return {'kind': kind, 'from': first, 'to': then, **DETAILS.get(kind, {})}


def judged(shop, relations, expected=200, parts=None):
    """What the shop says about relations before anybody publishes them, between its models or between the parts of a composition."""
    names = sorted({name for relation in relations for name in (relation['from'], relation['to'])})
    asked = {'graph': {'instances': names, 'relations': relations}, **({'composeProfiles': parts} if parts else {})}
    return request(COMMERCE + 'models/relations/validate', asked, shop.auth, expected)


def told(refused):
    return refused['errors'][0]['detail']


def judgement(shop):
    """The shop says about every kind of relation what publishing does with it, and every way to publish refuses two parts that are to start on their own and after one another."""
    parts = [*course_with_goods(shop), part('membership-access', shop.product(15.0))]
    carried = {}
    for kind in (STARTS_AFTER, PARALLEL, 'alternative', *DETAILS):
        relation = between(kind, GOODS, ACCESS)
        answer, model = judged(shop, [relation], parts=parts), 'kind-' + kind.replace('_', '-')
        [said] = answer['relations']
        carried[kind] = said['carriedOut']
        preview = compose(shop, model, parts, [relation], 200 if said['carriedOut'] else 400, previewOnly=True)
        assert answer['valid'] and answer['publishable'] == said['carriedOut'] == (answer['schedule']['waves'] != [] and 'reviewedDigest' in preview), (answer, preview)
        if said['carriedOut']:
            compose(shop, model, parts, [relation], reviewedDigest=preview['reviewedDigest'])
        else:
            reasons = [one['reason'] for one in answer['reasons']]
            assert told(preview) == '; '.join(reasons) and said['reason'] == reasons[0] and said['code'], (preview, said)
    known = {row['kind']: row['carriedOut'] for row in judged(shop, [])['kinds']}
    assert carried[STARTS_AFTER] and carried[PARALLEL] and len(carried) == len(known) and all(known[kind] for kind in carried if carried[kind]), (carried, known)
    check('What the shop says about each of the eight kinds of relation is what publishing does with it')

    MEMBER = 'membership-access'
    apart = [([between(PARALLEL, *stated), between(STARTS_AFTER, *waits)], stated, waits)
             for stated in ((GOODS, ACCESS), (ACCESS, GOODS)) for waits in ((GOODS, ACCESS), (ACCESS, GOODS))]
    way = (GOODS, MEMBER, ACCESS)
    apart.append(([between(STARTS_AFTER, GOODS, MEMBER), between(STARTS_AFTER, MEMBER, ACCESS), between(PARALLEL, ACCESS, GOODS)], (ACCESS, GOODS), way))
    for relations, stated, path in apart:
        sentence = f'contradictory relations on ({stated[0]}, {stated[1]}): parallel conflicts with the dependency {" -> ".join(path)}'
        for order in (relations, relations[::-1]):
            for asked in ({'previewOnly': True}, {'reviewedDigest': '0' * 64}, {}):
                assert told(compose(shop, 'apart', parts, order, 400, **asked)) == sentence
            assert told(judged(shop, order, 400)) == sentence
    # Two parts that follow the same one start together.
    beside = [between(STARTS_AFTER, GOODS, ACCESS), between(STARTS_AFTER, GOODS, MEMBER), between(PARALLEL, ACCESS, MEMBER)]
    assert judged(shop, beside)['publishable'] and publish(shop, 'beside', parts, beside)
    check('Parts that start on their own never wait for each other, not even over a third part: preview, publication and the check name both parts and the way')


def stored_relations(shop, model, relations):
    """States other relations in a model that is published already, as a release that did not compare them would have."""
    row = f"tenant='{shop.tenant}' AND model_id='{model}' AND version='1.0.0'"
    definition = json.loads(sql(f'SELECT definition FROM business_model_definitions WHERE {row}'))
    definition['values']['relations'] = relations
    named, stated = model_digest([definition], model, '1.0.0'), json.dumps(relations)
    lock = f"tenant='{shop.tenant}' AND id='{model}@1.0.0'"
    sql(f"""BEGIN; SET LOCAL session_replication_role=replica;
        UPDATE business_model_definitions SET compiled_digest='{named}', definition=$d${json.dumps(definition)}$d$ WHERE {row};
        UPDATE kernel_model_locks SET digest='{named}', canonical_json=jsonb_set(jsonb_set(canonical_json,'{{definition,parameters,relations}}','{stated}'),'{{digest}}','"{named}"')
            WHERE {lock};
        UPDATE kernel_offers SET digest='{named}', parameters=jsonb_set(parameters,'{{relations}}','{stated}') WHERE tenant='{shop.tenant}' AND model_lock_id='{model}@1.0.0';
        COMMIT;""")
    return definition


def kept_contradiction(shop):
    """A model whose relations exclude each other stays readable where it is published, and nobody can publish it again."""
    parts = course_with_goods(shop)
    waits = between(STARTS_AFTER, GOODS, ACCESS)
    sold = publish(shop, 'kept', parts, [waits])
    publish(shop, 'clean', parts, [waits])
    before = shop.buy(items(shop, sold), 'kept-before')['id']
    agreed = shop.projection(before)['agreement']
    both = [between(PARALLEL, GOODS, ACCESS), waits]
    definition = stored_relations(shop, 'kept', both)
    sentence = f'parallel conflicts with the dependency {GOODS} -> {ACCESS}'

    listed = {row['id']: row for row in request('/store-api/commerce/models', headers=shop.public)['models']}
    assert listed['kept']['version'] == '1.0.0', listed.keys()
    assert shop.projection(before)['agreement'] == agreed
    waiting = {'physical-goods:goods-delivery': 'ready', 'digital-access:digital-unlock': 'pending'}
    assert owed(shop, before) == waiting and owed(shop, shop.buy(items(shop, sold), 'kept-after')['id']) == waiting
    named = {'id': 'kept', 'version': '1.0.0'}
    for active in (lambda rows: [*rows, named], lambda rows: [row for row in rows if row != named]):
        settings = request('/api/merchant/commerce', headers=shop.auth)
        settings['data']['activeBusinessModels'] = active(settings['data'].get('activeBusinessModels', []))
        request('/api/merchant/commerce', settings, shop.auth, method='PUT')
        stored = request('/api/merchant/commerce', headers=shop.auth)['data'].get('activeBusinessModels', [])
        assert stored == settings['data']['activeBusinessModels'], stored
    check('A model that already holds the contradiction is listed, sold and activated as it was, and its agreements keep what they agreed')

    asked = lambda model: {'profileId': model, 'operatorApproved': True}
    refused = told(request(EXPORT, asked('kept'), shop.auth, 409))
    assert sentence in refused and 'under a new version' in refused, refused
    bundle = request(EXPORT, asked('clean'), shop.auth)
    assert bundle['omittedDefinitions'] == ['kept@1.0.0'], bundle['omittedDefinitions']
    for version in ('=1.0.0', '=1.1.0'):
        assert sentence in told(compose(shop, 'kept', parts, both, 400, versionReq=version, previewOnly=True))
    # A bundle that carries it is refused as a whole, also when it hands over another model and this one could only be stored
    # for later, because the shop lacks what it needs.
    other, absent = base.Shop('receives'), {'kind': 'capability', 'entryId': 'absent', 'version': '^1.0.0', 'capability': 'synthetic.absent'}

    def carrying(relations, *needs):
        added = {**definition, 'entries': [*definition['entries'], *needs], 'values': {**definition['values'], 'relations': relations}}
        full = {**bundle, 'definitions': [*bundle['definitions'], added],
                'modelDigests': {**bundle['modelDigests'], 'kept@1.0.0': model_digest([added], 'kept', '1.0.0')}}
        return {**full, 'digest': bundle_digest(full)}

    for needs in ((), (absent,)):
        assert sentence in told(request(IMPORT, carrying(both, *needs), other.auth, 400)), needs
    assert sql(f"SELECT count(*) FROM business_model_definitions WHERE tenant='{other.tenant}'") == '0'
    assert request(IMPORT, carrying([waits], absent), other.auth)['importedDefinitions'] == len(bundle['definitions']) + 1
    check('It is left out of what the shop hands over, and preview, a new version and an import refuse it')


def withdrawn(shop):
    """What a buyer keeps of an order after a withdrawal does not wait for what the buyer gave back."""
    parts = course_with_goods(shop)
    goods, course = parts[0]['products']['goods-delivery'], parts[1]['products']['digital-unlock']
    after = [{'kind': 'depends_on', 'from': GOODS, 'to': ACCESS}]
    seminar = publish(shop, 'seminar', parts, after)
    read = lambda order: request(f'/api/merchant/orders/{order}', headers=shop.auth)
    parcels = lambda order: [parcel['state'] for parcel in read(order)['deliveries']]
    done = lambda order: move(shop, order, 'order', 'in_progress') and move(shop, order, 'order', 'completed')['state']

    # The goods stay in the shop. The parcel still lists the access, and nothing waits for it.
    order = shop.buy(items(shop, seminar), 'kept-goods', paymentMethodId='bank-transfer')['id']
    withdraw(shop, order, goods)
    assert owed(shop, order) == {'physical-goods:goods-delivery': 'satisfied', 'digital-access:digital-unlock': 'ready'}, owed(shop, order)
    assert right_of(shop, order)['state'] == 'pending' and parcels(order) == ['open', 'withdrawn'], parcels(order)
    move(shop, order, 'payment', 'paid')
    assert set(owed(shop, order).values()) == {'satisfied'} and right_of(shop, order)['state'] == 'active'
    assert done(order) == 'completed'
    check('Access that waits for goods starts with the payment once the goods were withdrawn, and the order completes')

    # The goods left: only they come back, and their parcel is over although it lists the access.
    order = shop.buy(items(shop, seminar), 'goods-back', paymentMethodId='bank-transfer')['id']
    move(shop, order, 'payment', 'paid')
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    withdraw(shop, order, goods)
    move(shop, order, 'return', 'received', returnId=read(order)['returns'][0]['id'])
    assert parcels(order) == ['returned'], parcels(order)
    withdraw(shop, order)
    entry = read(order)['returns'][1]
    assert (entry['whole'], entry['state'], entry['coming']) == (True, 'received', []) and [row['id'] for row in entry['positions']] == [course], entry
    order = shop.buy(items(shop, seminar), 'all-back', paymentMethodId='bank-transfer')['id']
    move(shop, order, 'delivery', 'shipped')
    withdraw(shop, order)
    [entry] = read(order)['returns']
    assert [row['id'] for row in entry['coming']] == [goods], entry
    check('Only goods come back to the shop; access that was in the same parcel does not')

    # What is left of the order costs nothing, so there is no payment to wait for.
    gift = [parts[0], part(ACCESS, shop.product(0.0))]
    order = shop.buy(items(shop, publish(shop, 'gift', gift, after)), 'gift', paymentMethodId='bank-transfer')['id']
    withdraw(shop, order, goods)
    assert set(owed(shop, order).values()) == {'satisfied'} and right_of(shop, order)['state'] == 'active', owed(shop, order)
    assert shop.projection(order)['ledgerAccounts'] and done(order) == 'completed'
    check('Free access starts when the goods it came with are withdrawn before anybody paid them')

    order = shop.buy(items(shop, publish(shop, 'lesson', parts[1:], [])), 'lesson', paymentMethodId='bank-transfer')['id']
    move(shop, order, 'payment', 'paid')
    assert done(order) == 'completed' and parcels(order) == ['open'], parcels(order)
    check('An order that only gives access completes without a parcel')


def over(shop):
    """The lists of the shop offer no step that an order that is over refuses."""
    request(COMMERCE + 'capacity/pools', {'resourceKey': 'tent', 'totalCapacity': 3, 'unit': 'slot'}, shop.auth)
    listed = lambda kind, order: request(f'{COMMERCE}records/{kind}?order={order}', headers=shop.auth)['elements'][0]
    steps = lambda kind, order: [action['id'] for action in listed(kind, order)['actions']]
    sku = shop.product(30.0)

    def lend(label):
        order = shop.buy([{'referencedId': sku, 'quantity': 1}], label, paymentMethodId='bank-transfer')['id']
        move(shop, order, 'payment', 'paid')
        request(COMMERCE + 'rentals', {'orderId': order, 'resourceKey': 'tent', 'depositMinor': 0}, shop.auth)
        request(COMMERCE + 'entitlements', {'orderId': order, 'subjectId': 'camp', 'holderId': order, 'paid': True}, shop.auth)
        assert steps('rentals', order) == ['handover'] and steps('entitlements', order) == ['redeem', 'renew', 'suspend', 'revoke']
        return order

    running, cancelled, given_back = (lend(label) for label in ('running', 'cancelled', 'given-back'))
    move(shop, cancelled, 'payment', 'refunded', amountMinor=request(f'/api/merchant/orders/{cancelled}', headers=shop.auth)['totalMinor'])
    move(shop, cancelled, 'order', 'cancelled')
    withdraw(shop, given_back)
    for order in (cancelled, given_back):
        rental = listed('rentals', order)
        assert rental['state'] == 'reserved' and rental['actions'] == [], rental
        asked = {'id': rental['id'], 'action': 'handover', 'revision': rental['revision']}
        assert 'terminalOrder' in json.dumps(request(COMMERCE + 'rentals/transition', asked, shop.auth, 409))
    right = listed('entitlements', cancelled)
    assert right['state'] == 'revoked' and steps('entitlements', cancelled) == [], right
    for action in ('redeem', 'renew'):
        request(COMMERCE + 'entitlements/transition', {'id': right['id'], 'action': action, 'revision': right['revision']}, shop.auth, 409)
    assert steps('rentals', running) == ['handover']
    check('The lists offer no handover for an order that was cancelled or withdrawn, and its access has ended')


def deposits(shop, order):
    """What the books of the shop say about the deposits of an order."""
    return json.loads(sql(f"""SELECT jsonb_object_agg(kind,balance) FROM (SELECT c.account_kind AS kind,sum(e.debit_minor-e.credit_minor) AS balance
        FROM kernel_ledger_entries e JOIN kernel_ledger_accounts c ON c.tenant=e.tenant AND c.id=e.account_id
        WHERE e.tenant='{shop.tenant}' AND c.id LIKE 'acct:deposit_%:{order}:%' GROUP BY c.account_kind) books"""))


def lent_out(shop):
    """An order of a composed model ends only after what it lent is back."""
    request(COMMERCE + 'capacity/pools', {'resourceKey': 'canoe', 'totalCapacity': 2, 'unit': 'slot'}, shop.auth)
    trip = publish(shop, 'trip', [part(GOODS, shop.product(25.0)), part(LOAN, shop.product(30.0), 'canoe')], [])
    window = (int(time.time()) + 86400, int(time.time()) + 2 * 86400)
    booked = lambda buyer: cart_lines(request, buyer, shop.tenant, trip, window)
    rental = lambda order: request(f'{COMMERCE}records/rentals?order={order}', headers=shop.auth)['elements'][0]
    step = lambda order, action: request(COMMERCE + 'rentals/transition', {'id': rental(order)['id'], 'action': action, 'revision': rental(order)['revision']}, shop.auth)
    for label, end in (('trip-cancelled', lambda order, expected: move(shop, order, 'order', 'cancelled', expected)),
                       ('trip-withdrawn', lambda order, expected: withdraw(shop, order, expected=expected))):
        order = shop.buy(booked, label, paymentMethodId='bank-transfer')['id']
        step(order, 'handover')
        before = owed(shop, order)
        assert 'returnFirst' in json.dumps(end(order, 409)) and owed(shop, order) == before, before
        assert before['rental:asset-loan'] == 'ready' and rental(order)['state'] == 'handed_over'
        step(order, 'return_clean')
        end(order, 200)
        assert set(owed(shop, order).values()) == {'cancelled'} and request(f'/api/merchant/orders/{order}', headers=shop.auth)['state'] == 'cancelled'
    check('An order of a composed model is neither cancelled nor withdrawn while the buyer has what it lent')
    goods = [{'referencedId': shop.product(25.0), 'quantity': 1}]
    for label, end in (('deposit-cancelled', lambda order: move(shop, order, 'order', 'cancelled')), ('deposit-withdrawn', lambda order: withdraw(shop, order))):
        order = shop.buy(goods, label, paymentMethodId='bank-transfer')['id']
        request(COMMERCE + 'rentals', {'orderId': order, 'resourceKey': 'canoe', 'depositMinor': 5000}, shop.auth)
        assert deposits(shop, order) == {'deposit_held': 5000, 'deposit_owed': -5000}
        end(order)
        assert deposits(shop, order) == {'deposit_held': 0, 'deposit_owed': 0}, deposits(shop, order)
    check('The deposit of a rental that never left is given back with the end of its order')


def right_of(shop, order, subject=''):
    """The access right of an order, or the one of several whose subject names the part."""
    listed = request(f'{COMMERCE}records/entitlements?order={order}', headers=shop.auth)['elements']
    [found] = [row for row in listed if subject in row['subjectId']]
    return found


def in_a_row(shop, access):
    """Access follows access that follows a service the merchant confirms: one confirmation starts both."""
    member = part('membership-access', shop.product(15.0))
    parts = [part(SERVICE, shop.product(60.0)), access, member]
    after = [{'kind': 'depends_on', 'from': SERVICE, 'to': ACCESS}, {'kind': 'depends_on', 'from': ACCESS, 'to': 'membership-access'}]
    sold = publish(shop, 'club', parts, after)
    order = shop.buy(items(shop, sold), 'club')['id']
    states = owed(shop, order)
    waiting = [node for node, state in states.items() if state == 'pending']
    assert len(waiting) == 2 and states['services:service-milestone'] == 'ready', states
    agreement = shop.projection(order)['agreement']['id']
    listed = request(f'{COMMERCE}records/agreements?order={order}', headers=shop.auth)['elements'][0]
    request(COMMERCE + 'agreements/settle', {'agreementId': agreement, 'obligation': 'services:service-milestone', 'revision': listed['revision']}, shop.auth)
    assert set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    rights = request(f'{COMMERCE}records/entitlements?order={order}', headers=shop.auth)['elements']
    assert [row['state'] for row in rights] == ['active', 'active'], rights
    check('Confirming a service starts the access after it and the access after that one')


def within_another(shop, parts):
    """The order a composition states holds as well where it is a part of another composition."""
    lines = {f"{one['id']}:{line}": product for one in parts for line, product in one['products'].items()}
    evening = [{'id': 'school', 'version': '1.0.0', 'products': lines}, part(SERVICE, shop.product(60.0))]
    order = shop.buy(items(shop, publish(shop, 'evening', evening, [])), 'evening')['id']
    assert owed(shop, order) == {'school:physical-goods:goods-delivery': 'ready', 'school:digital-access:digital-unlock': 'pending',
                                 'services:service-milestone': 'ready'}, owed(shop, order)
    check('A composition keeps its own order where it is a part of another one')


def step(node, action, config, following=None):
    return {'kind': 'action', 'id': node, 'action': action, 'config': config, 'next': following}


def flow(event, condition, *steps):
    return {'name': named(event), 'active': True, 'event': event, 'condition': condition, 'action': 'pipeline', 'instruction': named(event),
            'locale': 'en-GB', 'pipeline': {'entry': steps[0]['id'], 'nodes': list(steps)}}


def save(shop, kind, name, data, revision=0, expected=200):
    return request(f'{AUTOMATION}{kind}/{name}', {'revision': revision, 'data': data}, shop.auth, expected, method='PUT')


def jobs(shop, name):
    return [job for job in request(AUTOMATION + 'executions', headers=shop.auth)['jobs'] if job['flow'] == name]


def until(what, probe, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        found = probe()
        if found:
            return found
        time.sleep(.1)
    raise AssertionError(what)


def ended(shop, name, count=1):
    """The jobs of a flow once so many of them have ended."""
    def done():
        found = [job for job in jobs(shop, name) if job['state'] in ('completed', 'failed')]
        return found if len(found) >= count else None
    return until(f'{count} ended jobs of {name}', done)


def asked(field, operator, value):
    return {'type': 'contextField', 'field': field, 'operator': operator, 'value': value}


def touch(shop, sku):
    """An event without an order: somebody changes a product."""
    product = request(f'/api/merchant/products/{sku}', headers=shop.auth)
    request(f'/api/merchant/products/{sku}', product, shop.auth, method='PUT')


def open_steps(shop):
    """Flows start with what an agreement owes, ask about it, and cannot fulfil or skip it."""
    goods = shop.product(25.0)
    order = shop.buy([{'referencedId': goods, 'quantity': 1}], 'open-steps')['id']
    move(shop, order, 'order', 'in_progress')
    until('delivered events', lambda: sql(f"SELECT count(*) FROM outbox WHERE tenant='{shop.tenant}' AND delivered_at IS NULL") == '0')
    shipping = 'veyndo:obligation:shipment'
    known = {node['nodeKey']: node['type'] for node in request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['obligations']}
    assert known['ship_parcel'] == shipping, known
    waits = asked('obligation.openSteps', 'contains', shipping)
    save(shop, 'flows', 'mark_waiting', flow('obligation.satisfied', waits, step('tag', 'action.add.order.tag', {'tags': ['goods-waiting']})))
    save(shop, 'flows', 'complete_anyway', flow('obligation.satisfied', waits, step('done', 'action.set.order.state', {'kind': 'order', 'state': 'completed'})))
    save(shop, 'flows', 'complete_when_done', flow('obligation.satisfied', asked('obligation.openSteps', 'empty', ''),
         step('done', 'action.set.order.state', {'kind': 'order', 'state': 'completed'})))
    move(shop, order, 'payment', 'paid')
    refused = ended(shop, 'complete_anyway')
    assert [job['state'] for job in refused] == ['failed'] and 'ship_parcel' in refused[0]['error'] and 'attest_delivery' in refused[0]['error'], refused
    assert [job['state'] for job in ended(shop, 'mark_waiting')] == ['completed'] and not jobs(shop, 'complete_when_done')
    assert request(f'/api/merchant/orders/{order}', headers=shop.auth)['state'] == 'in_progress'
    left = owed(shop, order)
    assert (left['capture_payment'], left['ship_parcel'], left['attest_delivery']) == ('satisfied', 'ready', 'pending'), left
    frozen = json.loads(sql(f"SELECT definition->'ruleContext'->'ruleFacts'->'agreement' FROM flow_jobs WHERE tenant='{shop.tenant}' AND flow='mark_waiting'"))
    assert shipping in frozen['openSteps'], frozen
    check('A flow that starts with a fulfilled obligation asks what is still open; one that completes the order anyway fails with the open steps and changes none of them')

    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    until('the order completes', lambda: request(f'/api/merchant/orders/{order}', headers=shop.auth)['state'] == 'completed')
    assert set(owed(shop, order).values()) == {'satisfied'}
    # The facts of the first run are those of its event, whatever has happened since.
    assert frozen == json.loads(sql(f"SELECT definition->'ruleContext'->'ruleFacts'->'agreement' FROM flow_jobs WHERE tenant='{shop.tenant}' AND flow='mark_waiting' ORDER BY event_id LIMIT 1"))
    check('A flow completes the order once nothing is open, and the facts of an earlier run stay those of its event')

    more = asked('obligation.openCount', '>', 0)
    stop = {'kind': 'stop', 'id': 'stop'}
    save(shop, 'flows', 'without_agreement', flow('product.updated', {'type': 'notContainer', 'child': more}, stop))
    save(shop, 'flows', 'knows_there_is_none', flow('product.updated', asked('agreement.exists', '=', False), stop))
    touch(shop, goods)
    missing = ended(shop, 'without_agreement')[0]
    assert missing['state'] == 'failed' and missing['error'] == 'Missing fact obligation.openCount: there is no agreement', missing
    known = ended(shop, 'knows_there_is_none')[0]
    assert known['state'] == 'completed', known
    save(shop, 'rules', 'still_open', {'name': named('Still open'), 'active': True, 'condition': more})
    coupon = {'name': named('Coupon'), 'active': True, 'code': 'OPEN', 'kind': 'percentage', 'amount': 10, 'rule': {'type': 'ruleReference', 'ruleId': 'still_open'},
              'exclusive': False, 'priority': 0, 'maxUses': None, 'start': None, 'end': None}
    assert 'known after an order only' in json.dumps(save(shop, 'promotions', 'too_early', coupon, expected=400))
    check('Without an agreement a question about it is a missing fact, also under NOT, and a promotion cannot ask it')


def every(*conditions):
    return {'type': 'andContainer', 'children': list(conditions)}


def frozen_facts(shop, name):
    return json.loads(sql(f"SELECT definition->'ruleContext'->'ruleFacts'->'agreement' FROM flow_jobs WHERE tenant='{shop.tenant}' AND flow='{name}' ORDER BY event_id LIMIT 1"))


def lent_goods(shop):
    """Flows of an order with a rental and an access right ask for its model and the state of the rental."""
    order = shop.buy([{'referencedId': shop.product(25.0), 'quantity': 1}], 'lent')['id']
    request(COMMERCE + 'capacity/pools', {'resourceKey': 'drill', 'totalCapacity': 1, 'unit': 'slot'}, shop.auth)
    rental = request(COMMERCE + 'rentals', {'id': 'drill-1', 'orderId': order, 'resourceKey': 'drill', 'depositMinor': 5000}, shop.auth)
    out = asked('rental.states', 'contains', 'handed_over')
    ours = every(asked('model.id', '=', 'dtc-retail'), asked('model.version', '=', '1.0.0'))
    tag = lambda name: step('tag', 'action.add.order.tag', {'tags': [name]})
    save(shop, 'flows', 'gear_out', flow('rental.handed_over', every(ours, out, asked('rental.openCount', '=', 1)), tag('gear-out')))
    save(shop, 'flows', 'other_model', flow('rental.handed_over', asked('model.id', '=', 'school'), tag('school')))
    save(shop, 'flows', 'gear_back', flow('rental.returned', {'type': 'notContainer', 'child': out}, tag('gear-back')))
    save(shop, 'flows', 'still_out', flow('rental.returned', out, tag('still-out')))
    save(shop, 'flows', 'access_told', flow('entitlement.changed', ours, tag('access')))
    # The facts of a flow are read when the worker takes up its event, so every change waits for the flow of the one before.
    for action, name in (('handover', 'gear_out'), ('return_clean', 'gear_back')):
        rental = request(COMMERCE + 'rentals/transition', {'id': 'drill-1', 'action': action, 'revision': rental.get('rental', rental)['revision']}, shop.auth)
        assert [job['state'] for job in ended(shop, name)] == ['completed'], (name, jobs(shop, name))
    request(COMMERCE + 'entitlements', {'id': 'manual-1', 'orderId': order, 'subjectId': 'manual', 'holderId': order, 'paid': True}, shop.auth)
    assert [job['state'] for job in ended(shop, 'access_told')] == ['completed'], jobs(shop, 'access_told')
    assert frozen_facts(shop, 'gear_out')['rentalStates'] == ['handed_over'], frozen_facts(shop, 'gear_out')
    assert not jobs(shop, 'other_model') and not jobs(shop, 'still_out')
    tags = json.loads(sql(f"SELECT data->'automation'->'tags' FROM orders WHERE tenant='{shop.tenant}' AND id='{order}'"))
    assert sorted(set(tags) - {'goods-waiting'}) == ['access', 'gear-back', 'gear-out'], tags
    check('Flows on a handover, a return and an access right read the model and the state of the rental, and keep what they read')


def used_and_late(shop):
    """An agreement without an order: flows ask for its usage when a period closes, and for what is late when it is marked."""
    plan = publish_tariff(request, shop.auth, 'readings', {**READING, 'minorPerUnit': 2})
    bind(request, shop.auth, 'water', 'readings', plan)
    stop = {'kind': 'stop', 'id': 'stop'}
    save(shop, 'flows', 'more_to_bill', flow('usage.period_closed', every(asked('meter.closedPeriods', '=', 1), asked('meter.openUnits', '=', 1300)), stop))
    save(shop, 'flows', 'all_billed', flow('usage.period_closed', every(asked('meter.closedPeriods', '=', 2), asked('meter.openUnits', '=', 0)), stop))
    for period, units in (('2026-10', 1100), ('2026-11', 1300)):
        shop.measure('water', period, units)
    shop.close('water', '2026-10')
    assert [job['state'] for job in ended(shop, 'more_to_bill')] == ['completed'] and not jobs(shop, 'all_billed')
    shop.close('water', '2026-11')
    assert [job['state'] for job in ended(shop, 'all_billed')] == ['completed'] and len(jobs(shop, 'more_to_bill')) == 1
    assert frozen_facts(shop, 'more_to_bill')['openUnits'] == 1300
    check('A flow on a closed billing period reads the closed periods and the usage nobody has billed yet')

    late = every(asked('obligation.overdueCount', '=', 1), asked('obligation.overdueSteps', 'contains', 'veyndo:service:perform'), asked('obligation.openCount', '=', 3))
    save(shop, 'flows', 'remind', flow('obligation.overdue', late, stop))
    save(shop, 'flows', 'other_step', flow('obligation.overdue', asked('obligation.overdueSteps', 'contains', 'veyndo:service:report'), stop))
    [agreement] = late_service(shop)
    told = ended(shop, 'remind')
    assert [job['state'] for job in told] == ['completed'] and not jobs(shop, 'other_step'), told
    event = json.loads(sql(f"SELECT jsonb_agg(data) FROM outbox WHERE tenant='{shop.tenant}' AND kind='obligation.overdue'"))
    assert [(row['agreementId'], row['step']) for row in event] == [(agreement, 'veyndo:service:perform')], event
    check('The worker of the shop marks an obligation late, and a flow that asks for exactly this step runs')


def contacts(shop):
    """An app of the shop that keeps what a flow sends it."""
    manifest = json.loads(CONTACTS.read_text())
    manifest.update(id='contacts', version='1.0.0', runtime='declarative', permissions=['data.read', 'data.write'], events=[], surfaces=[], views=[], apiRoutes=[])
    manifest.pop('intelligence', None)
    manifest['entities'] = [{'name': 'sent', 'fields': [{'name': name, 'kind': 'string', 'required': False} for name in ('to', 'hook')]}]
    kept = {'type': 'object', 'additionalProperties': False, 'properties': {'id': {'type': 'string'}, 'fields': {'type': 'object'}}, 'required': ['id', 'fields']}
    manifest['actions'] = [
        {'name': 'save', 'handler': 'save', 'entity': 'sent', 'description': 'save', 'public': False, 'flowAllowed': True, 'inputSchema': kept},
        {'name': 'list', 'handler': 'list', 'entity': 'sent', 'description': 'list', 'public': False,
         'inputSchema': {'type': 'object', 'additionalProperties': False, 'properties': {'limit': {'type': 'integer'}}, 'required': []}}]
    request('/api/apps', consent({'manifest': manifest}), shop.auth)


def sent(shop):
    rows = request('/api/apps/contacts/actions/list', {}, shop.auth)['elements']
    return {row['id']: (row['to'], row['hook']) for row in rows}


def inputs_of(shop):
    return {row['id']: row for row in request('/api/automation', headers=shop.auth)['inputs']}


def colleague(shop, rights):
    """Sign in as another member who holds exactly these rights."""
    request('/api/workspace/roles/helper', {'revision': 0, 'data': {'name': named('Helper'), 'permissions': rights, 'active': True}}, shop.auth, method='PUT')
    invited = request('/api/workspace/invitations', {'email': f'helper-{shop.tenant}@example.test', 'role': 'helper'}, shop.auth)
    return request('/api/auth/accept', {'invitationToken': invited['token'], 'name': 'Helper', 'password': 'Synthetic-terms-2026!'})['token']


def named_inputs(shop):
    """A saved flow names what belongs to one shop; another shop fills in its own and is told what is missing."""
    other = base.Shop('moved')
    ours = {'to': f'sales@{shop.tenant}.test', 'hook': f'https://hooks.{shop.tenant}.test/T1'}
    theirs = {'to': f'office@{other.tenant}.test', 'hook': f'https://hooks.{other.tenant}.test/T9'}
    for each in (shop, other):
        contacts(each)
    notify = flow('product.updated', {'type': 'customerGroup', 'values': ['consumer']},
                  step('mark', 'app_action', {'app': 'contacts', 'action': 'save', 'arguments': {'id': 'mark', 'fields': {'to': 'nobody', 'hook': 'none'}}}, 'send'),
                  step('send', 'app_action', {'app': 'contacts', 'action': 'save', 'arguments': {'id': 'first', 'fields': ours}}))
    saved = save(shop, 'flows', 'notify', notify)
    assert {row['id']: row['data'] for row in saved['inputs']} == {
        'group_consumer': {'kind': 'customerGroup', 'value': 'consumer'}, 'mail': {'kind': 'mail', 'value': ours['to']},
        'webhook': {'kind': 'webhook', 'value': ours['hook']}}, saved['inputs']
    stored = next(row for row in request('/api/automation', headers=shop.auth)['flows'] if row['id'] == 'notify')['data']
    assert stored == saved['data'] and stored['condition']['values'] == ['input:customerGroup:group_consumer']
    assert stored['pipeline']['nodes'][1]['config']['arguments']['fields'] == {'to': 'input:mail:mail', 'hook': 'input:webhook:webhook'}, stored
    assert not any(value in json.dumps(stored) for value in ours.values())
    goods = shop.product(9.0)
    touch(shop, goods)
    assert ended(shop, 'notify')[0]['state'] == 'completed' and sent(shop) == {'mark': ('nobody', 'none'), 'first': (ours['to'], ours['hook'])}, sent(shop)
    check('Saving a flow names its customer group, mail address and web address, and its app receives the values of the shop')

    save(other, 'flows', 'notify', stored)
    assert {name: row['data'].get('value') for name, row in inputs_of(other).items()} == {'group_consumer': None, 'mail': None, 'webhook': None}
    wares = other.product(9.0)
    touch(other, wares)
    stopped = ended(other, 'notify')[0]
    assert (stopped['state'], stopped['error']) == ('failed', 'Input without a value in this shop: group_consumer, mail, webhook'), stopped

    def fill(name, value, revision=1, expected=200):
        kind = inputs_of(other)[name]['data']['kind']
        return save(other, 'inputs', name, {'kind': kind, 'value': value}, revision, expected)

    fill('group_consumer', 'consumer')
    fill('mail', 'nobody', expected=400)
    save(other, 'inputs', 'mail', {'kind': 'text', 'value': 'nobody'}, 1, 409)
    fill('mail', theirs['to'])
    fill('mail', theirs['to'], expected=409)
    touch(other, wares)
    stopped = next(job for job in ended(other, 'notify', 2) if job['id'] != stopped['id'])
    assert (stopped['state'], stopped['error']) == ('failed', 'Input without a value in this shop: webhook'), stopped
    # Nothing of the flow has run, its first step included.
    assert sql(f"SELECT count(*) FROM flow_steps s JOIN flow_jobs j ON j.id=s.job WHERE j.tenant='{other.tenant}'") == '0' and sent(other) == {}
    fill('webhook', theirs['hook'])
    touch(other, wares)
    ended(other, 'notify', 3)
    assert sent(other) == {'mark': ('nobody', 'none'), 'first': (theirs['to'], theirs['hook'])}, sent(other)
    everything = sql(f"SELECT string_agg(to_jsonb(j)::text,'') FROM flow_jobs j WHERE tenant='{other.tenant}'") + json.dumps(request('/api/automation', headers=other.auth))
    assert not any(value in everything for value in ours.values())
    request(AUTOMATION + 'inputs/mail', {'revision': 1, 'data': {'kind': 'mail', 'value': 'x@y.test'}}, {**shop.auth, 'Authorization': other.auth['Authorization']}, 403, method='PUT')
    check('In another shop the same flow does not run, not even its first step, and says which input has no value; with values it reaches that shop only')

    member = {**shop.public, 'Authorization': 'Bearer ' + colleague(shop, ['automation.read', 'automation.manage'])}
    elsewhere = {'kind': 'webhook', 'value': 'https://elsewhere.test/x'}
    for right, headers in (('apps.manage', member), (None, shop.auth)):
        answer = request(AUTOMATION + 'inputs/webhook', {'revision': 1, 'data': elsewhere}, headers, 403 if right else 200, method='PUT')
        assert not right or right in json.dumps(answer), answer
    history = request('/api/history/input/webhook', headers=member)['elements']
    first = next(row for row in history if row['revision'] == 1)
    request(f"/api/history/input/webhook/{first['id']}/restore", {'approve': True, 'revision': 2, 'side': 'after'}, member, 403)
    request(f"/api/history/input/webhook/{first['id']}/restore", {'approve': True, 'revision': 2, 'side': 'after'}, shop.auth)
    assert inputs_of(shop)['webhook']['data']['value'] == ours['hook']
    save(shop, 'inputs', 'unused', {'kind': 'text', 'value': 'before'})
    request(AUTOMATION + 'inputs/unused', {'revision': 1, 'data': {'kind': 'text', 'value': 'after'}}, member, method='PUT')
    check('Whoever changes or restores a value a flow sends holds the rights of that flow; a value no flow names needs the right to automate only')

    # A definition stored before inputs existed: it runs as written and stays so until somebody saves it.
    before = copy.deepcopy({**notify, 'actor': stored['actor']})
    for node, record in zip(before['pipeline']['nodes'], ('marked', 'second')):
        node['config']['arguments']['id'] = record
    literal = json.dumps(before)
    sql(f"UPDATE commerce_flows SET data=$flow${literal}$flow$::jsonb,revision=revision+1 WHERE tenant='{shop.tenant}' AND id='notify'")
    touch(shop, goods)
    assert [job['state'] for job in ended(shop, 'notify', 2)] == ['completed'] * 2
    assert sent(shop)['second'] == (ours['to'], ours['hook'])
    row = next(row for row in request('/api/automation', headers=shop.auth)['flows'] if row['id'] == 'notify')
    assert row['data'] == json.loads(literal), 'nothing rewrites a stored flow'
    again = save(shop, 'flows', 'notify', row['data'], row['revision'])
    assert again['inputs'] == [] and again['data']['pipeline']['nodes'][1]['config']['arguments']['fields'] == {'to': 'input:mail:mail', 'hook': 'input:webhook:webhook'}
    check('A stored flow with literal values keeps running unchanged; the next save uses the names the shop already has')

    rule = {'name': named('Consumers'), 'active': True, 'condition': {'type': 'customerGroup', 'values': ['consumer']}}
    assert save(shop, 'rules', 'consumers', rule)['data']['condition']['values'] == ['input:customerGroup:group_consumer']
    coupon = {'name': named('Coupon'), 'active': True, 'code': 'NAMED', 'kind': 'percentage', 'amount': 10, 'rule': {'type': 'ruleReference', 'ruleId': 'consumers'},
              'exclusive': False, 'priority': 0, 'maxUses': None, 'start': None, 'end': None}
    save(shop, 'promotions', 'named_group', coupon)
    inline = {**coupon, 'code': 'INLINE', 'rule': {'type': 'customerGroup', 'values': ['input:customerGroup:group_consumer']}}
    save(shop, 'promotions', 'inline', inline, expected=400)
    save(shop, 'inputs', 'group_consumer', {'kind': 'customerGroup', 'value': None}, 1, 400)
    used = request(AUTOMATION + 'inputs/group_consumer/dependencies', headers=shop.auth)
    assert used['blocked'] and {(row['kind'], row['id']) for row in used['dependencies']} == {('rules', 'consumers'), ('flows', 'notify')}, used
    request(AUTOMATION + 'inputs/group_consumer', {'revision': 1}, shop.auth, 409, method='DELETE')
    cart = request('/store-api/checkout/cart', {}, shop.public)
    buyer = {**shop.public, 'sw-context-token': cart['token']}
    cart = request('/store-api/checkout/cart/line-item', {'items': [{'referencedId': goods, 'quantity': 1}]}, buyer)
    discounted = request('/store-api/checkout/coupons', {'revision': cart['revision'], 'codes': ['NAMED']}, buyer, method='PUT')
    assert float(discounted['price']['totalPrice']) < float(cart['price']['totalPrice']), discounted['price']
    save(shop, 'inputs', 'group_consumer', {'kind': 'customerGroup', 'value': 'business'}, 1)
    request('/store-api/checkout/coupons', {'revision': discounted['revision'], 'codes': []}, buyer, method='PUT')
    versions = request('/api/history/input/group_consumer', headers=shop.auth)
    assert versions['canRestore'] and len(versions['elements']) == 2, versions
    check('A promotion asks through a rule with the value of the shop, which then cannot be emptied or deleted; every value keeps its history')


def main():
    server = base.Server()
    try:
        shop = base.Shop('owed')
        relations(shop)
        judgement(shop)
        kept_contradiction(shop)
        withdrawn(shop)
        over(shop)
        lent_out(shop)
        open_steps(shop)
        lent_goods(shop)
        used_and_late(shop)
        named_inputs(shop)
    finally:
        server.close()
    print('PASS owed flows')


if __name__ == '__main__':
    main()
