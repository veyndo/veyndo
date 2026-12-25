#!/usr/bin/env python3
"""The relations between the parts of one offer over HTTP, from the model to the last bill: what the shop says about them, what an order of the offer promises, and what starts, ends and is paid with them; synthetic data only."""
from concurrent.futures import ThreadPoolExecutor
from itertools import permutations
import copy
import json
import sys
import time

import agreed_terms as base
from agreed_terms import check, request, sql
from due_work import WORKER, closes, day, kernel_id, owe, waiting, work_off
from owed_flows import EXPORT, IMPORT, move, owed, right_of, withdraw
from testing import composed_cart
from testing.business_records import connect_payout_provider
from testing.kernel_replay import differences, rebuild
from testing.model_plans import bundle_digest, model_digest
from testing.published_sale import ACCESS, COMMERCE, GOODS, LOAN, SERVICE, SLOT, USAGE, bind, cart_lines, named_part, one_line_model, part, publish

MODELS = ['b2b-contract', SLOT, 'combined-messdienst', ACCESS, 'marketplace', 'membership-access', 'negotiated-deal', GOODS, LOAN, SERVICE, 'subscription', USAGE]


def couple(first, then, anchor='after_start', offset=0):
    return {'kind': 'temporal_coupling', 'from': first, 'to': then, 'temporalAnchor': anchor, 'offsetSecs': offset}


def ends(first, then, policy='terminate'):
    return {'kind': 'compensates_with', 'from': first, 'to': then, 'compensationPolicy': policy}


def when(first, condition, then):
    return {'kind': 'conditional', 'from': first, 'to': then, 'condition': condition}


def together(first, then, resource):
    return {'kind': 'shared_resource', 'from': first, 'to': then, 'resourceKey': resource}


def bill(first, then, shares=(), group='bill'):
    return {'kind': 'shared_settlement', 'from': first, 'to': then, 'settlementGroup': group, **({'shares': list(shares)} if shares else {})}


def plain(kind, first, then):
    return {'kind': kind, 'from': first, 'to': then}


LENT, OPENED, METERED = 'rental:asset-loan', 'digital-access:digital-unlock', 'usage-billing:usage-meter'
HANDED_OVER = LENT + ':hand_over'
# A day costs 20.00 with ten hours included, and 1.50 for each further one.
HOURS = {'unit': 'reading', 'baseMinor': 2000, 'includedUnits': 10, 'minorPerUnit': 150}
DAY = 86400


def metered(product, period='day'):
    return {**part(USAGE, product, tariff=HOURS), 'billingPeriods': {'usage-meter': period}}


def pool(shop, resource, amount):
    request(COMMERCE + 'capacity/pools', {'resourceKey': resource, 'totalCapacity': amount, 'unit': 'slot'}, shop.auth)


def slot(days, length=1):
    """A time that begins in so many days; the hour keeps two calls of one test alike."""
    begin = int(time.time()) // 3600 * 3600 + days * DAY
    return begin, begin + length * DAY


def order_of(shop, sold, label, window, paid=True, **more):
    chosen = {} if paid else {'paymentMethodId': 'bank-transfer'}
    order = shop.buy(lambda buyer: cart_lines(request, buyer, shop.tenant, sold, window, **more), label, **chosen)['id']
    if paid:
        move(shop, order, 'payment', 'paid')
    return order


def rental_of(shop, order):
    [found] = request(f'{COMMERCE}records/rentals?order={order}', headers=shop.auth)['elements']
    return found


def lend(shop, order, action, expected=200, revision=None, **more):
    rental = rental_of(shop, order)
    asked = {'id': rental['id'], 'action': action, 'revision': revision or rental['revision'], **more}
    return request(COMMERCE + 'rentals/transition', asked, shop.auth, expected)


def facts(shop, order):
    """How often the agreement of an order holds each kind of fact."""
    counted = {}
    for stored in shop.projection(order)['attestations']:
        counted[stored['attestationType']] = counted.get(stored['attestationType'], 0) + 1
    return counted


def proven(shop, copied=()):
    """The books are even and the state of every agreement follows from its facts and changes alone. A sandbox got the offers `copied` with
    the shop and has no history of them."""
    uneven = sql(f"SELECT count(*) FROM (SELECT transaction_id FROM kernel_ledger_entries WHERE tenant='{shop.tenant}' "
                 "GROUP BY transaction_id, unit HAVING sum(debit_minor) <> sum(credit_minor)) t")
    found = {name: row for name, row in differences(rebuild(shop.tenant)).items() if not set(row['different']) <= set(copied) or not copied}
    assert uneven == '0' and not found, (uneven, found)


def compose(shop, model, parts, relations, expected=200, **more):
    return request(COMMERCE + 'models/compile', {
        'rootId': model, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': relations, **more}, shop.auth, expected)


def judged(shop, relations, parts=None, expected=200):
    """What the shop says about relations: between parts as a composition takes them, or between the models it sells."""
    names = sorted({name for one in relations for name in (one['from'], one['to'])})
    asked = {'graph': {'instances': names, 'relations': relations}, **({'composeProfiles': parts} if parts else {})}
    return request(COMMERCE + 'models/relations/validate', asked, shop.auth, expected)


def one_judgement(shop):
    """Whatever a merchant states about two of the built-in models, the check says what publishing does with it."""
    share = {'partyId': 'service-partner', 'role': 'service', 'shareBps': 1500}
    statements = [
        lambda a, b: plain('depends_on', a, b), lambda a, b: plain('parallel', a, b), lambda a, b: plain('alternative', a, b),
        *(lambda a, b, condition=condition: when(a, condition, b) for condition in ('started', 'returned', 'damaged', 'fulfilled', 'approved')),
        lambda a, b: together(a, b, 'machine'), lambda a, b: bill(a, b), lambda a, b: bill(a, b, [share]),
        *(lambda a, b, policy=policy: ends(a, b, policy) for policy in ('terminate', 'cascade', 'keep')),
        *(lambda a, b, moment=moment: couple(a, b, *moment) for moment in (('after_start', 0), ('after_start', 60), ('after_completion', 0), ('before_end', 60))),
    ]

    def compare(pair):
        parts = [{'id': name, 'version': '1.0.0', **({'resources': [{'lineId': line, 'resourceKey': 'machine'}]} if line else {})}
                 for name in pair for line in [{LOAN: 'asset-loan', SLOT: 'capacity-slot'}.get(name)]]
        found = []
        for state in statements:
            relation = state(*pair)
            answer = judged(shop, [relation], parts)
            preview = compose(shop, 'pair', parts, [relation], 200 if answer['publishable'] else 400, previewOnly=True)
            [row] = answer['relations']
            if answer['publishable']:
                assert preview['relations'] == answer['relations'] and row['carriedOut'] and 'code' not in row, (answer, preview)
                assert all(preview[name] == answer[name] for name in ('implied', 'choices', 'later')), (answer, preview)
            else:
                [error] = preview['errors']
                assert not row['carriedOut'] and row['code'] in [one['code'] for one in error['reasons']], (answer, preview)
                assert row['reason'] in error['detail'] and all(one['reason'] in error['detail'] for one in error['reasons']), (answer, preview)
            found.append((relation['kind'], row.get('code')))
        return found

    with ThreadPoolExecutor(8) as pool:
        found = [one for rows in pool.map(compare, permutations(MODELS, 2)) for one in rows]
    assert len(found) == 132 * len(statements), len(found)
    carried = {kind: sum(1 for stated, code in found if stated == kind and code is None) for kind in sorted({kind for kind, _ in found})}
    offered = {row['kind']: row['carriedOut'] for row in judged(shop, [])['kinds']}
    assert offered == {kind: amount > 0 for kind, amount in carried.items()}, (offered, carried)
    check(f'For {len(found)} statements about two built-in models the check says what the preview does with them; accepted: {json.dumps(carried)}')


def with_the_machine(shop):
    """Access and metered use start with the handover of the machine and end when it is back, whatever its state."""
    pool(shop, 'digger', 20)
    parts = [part(LOAN, shop.product(150.0), 'digger'), part(ACCESS, shop.product(10.0)), metered(shop.product(5.0))]
    together = [rule(LOAN, other) for other in (ACCESS, USAGE) for rule in (couple, ends)]
    hire = publish(request, shop.auth, 'hire', parts, relations=together)
    window = slot(2)
    assert {row['lineId'] for row in hire['offerPlan']['lines']} == {LENT, OPENED, METERED}, hire['offerPlan']

    order = order_of(shop, hire, 'hire-paid-first', window)
    before = {LENT: 'ready', HANDED_OVER: 'ready', OPENED: 'pending', METERED: 'pending'}
    assert owed(shop, order) == before and right_of(shop, order)['state'] == 'pending', owed(shop, order)
    def steps_of(order):
        answer = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)
        return {node['nodeKey']: ([one['id'] for one in node['actions']], node['waitsFor'], node['dueAt']) for node in answer['obligations']}, answer['parts']
    steps, parts_now = steps_of(order)
    # One handover is one step: the hire itself is only taken back, and waits for the handover until then.
    assert steps[HANDED_OVER] == (['handover'], [], window[0]) and steps[LENT] == ([], [HANDED_OVER], window[1]), steps
    assert all(one['actions'] for one in parts_now if one['state'] in ('waiting', 'running')), parts_now
    still = {one['nodeKey']: one.get('confirm') for one in request(f'/api/merchant/orders/{order}', headers=shop.auth)['workflow']['openObligations']}
    assert still[HANDED_OVER]['action'] == 'handover' and still[LENT] is None, still
    owe(shop, order, 1)
    work_off(shop, 'The day before the handover was not passed')
    assert not closes(shop), closes(shop)
    lend(shop, order, 'handover')
    running = {LENT: 'ready', HANDED_OVER: 'satisfied', OPENED: 'satisfied', METERED: 'ready'}
    assert owed(shop, order) == running and right_of(shop, order)['state'] == 'active', owed(shop, order)
    steps, _ = steps_of(order)
    assert 'handover' not in steps[LENT][0] and 'return_clean' in steps[LENT][0] and steps[LENT][1:] == ([], window[1]), steps
    check('Access that was paid waits for the handover, starts with it, and use is owed from then on; the day before costs nothing')

    shop.measure(order, day(0), 20)
    back = rental_of(shop, order)['revision']
    with ThreadPoolExecutor(2) as pair:
        ask = {'id': rental_of(shop, order)['id'], 'action': 'claim_damage', 'revision': back, 'claimMinor': 0}
        answers = [pair.submit(tried, COMMERCE + 'rentals/transition', ask, shop.auth) for _ in range(2)]
        assert sorted(answer.result() for answer in answers) == [200, 409], [answer.result() for answer in answers]
    ended = {LENT: 'ready', HANDED_OVER: 'satisfied', OPENED: 'satisfied', METERED: 'satisfied'}
    known = facts(shop, order)
    assert owed(shop, order) == ended and right_of(shop, order)['state'] == 'revoked', (owed(shop, order), right_of(shop, order))
    assert (known['rental.returned'], known['rental.damage_claimed'], known['part.ended'], known['access.revoke']) == (1, 1, 2, 1), known
    lend(shop, order, 'close')
    after = facts(shop, order)
    assert {name: after[name] for name in known} == known, (known, after)
    assert set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    owe(shop, order, 0)
    work_off(shop, 'The day of the return was not closed')
    bill = {(kernel_id(shop, order), day(0)): [(WORKER, 2000 + 10 * 150)]}
    assert closes(shop) == bill, closes(shop)
    row = f"kernel_billing_schedule WHERE tenant='{shop.tenant}' AND agreement_id='{kernel_id(shop, order)}'"
    sql(row.replace(' WHERE', " SET close_at=now()-interval '1 day', available_at=now() WHERE").replace('kernel', 'UPDATE kernel', 1))
    work_off(shop, 'The day after the return was not passed')
    assert closes(shop) == bill and sql(f'SELECT count(*) FROM {row}') == '0', closes(shop)
    check('A damaged machine is back as well: reported twice at the same moment it ends access and use once, the last day is billed with its reading, and no day follows')

    order = order_of(shop, hire, 'hire-clean', window)
    for action in ('handover', 'return_clean'):
        lend(shop, order, action)
    assert owed(shop, order) == ended and right_of(shop, order)['state'] == 'revoked'
    check('A clean return ends the same parts')

    order = order_of(shop, hire, 'hire-on-account', window, paid=False)
    lend(shop, order, 'handover')
    assert right_of(shop, order)['state'] == 'pending' and owed(shop, order)[OPENED] == 'ready', owed(shop, order)
    move(shop, order, 'payment', 'paid')
    assert right_of(shop, order)['state'] == 'active' and owed(shop, order) == running, owed(shop, order)
    order = order_of(shop, hire, 'hire-paid-late', window, paid=False)
    for action in ('handover', 'return_clean'):
        lend(shop, order, action)
    assert right_of(shop, order)['state'] == 'revoked', right_of(shop, order)
    move(shop, order, 'payment', 'paid')
    assert right_of(shop, order)['state'] == 'revoked' and owed(shop, order) == ended, owed(shop, order)
    check('Paid after the handover, access starts with the payment; paid after the return, it stays ended')

    order = order_of(shop, hire, 'hire-cancelled', window, paid=False)
    move(shop, order, 'order', 'cancelled')
    assert set(owed(shop, order).values()) == {'cancelled'} and right_of(shop, order)['state'] == 'revoked', owed(shop, order)
    assert 'access.granted' not in facts(shop, order) and lend(shop, order, 'handover', 409)
    check('Cancelled before the handover, access never starts and nothing can be handed over')
    renewing(shop, hire, together, window)
    proven(shop)


def tried(path, body, headers):
    """The status of a request that may be refused because another one came first."""
    try:
        request(path, body, headers)
        return 200
    except AssertionError as problem:
        return problem.args[0][1]


def handed_over(shop, model, name):
    """What the shop hands over of a model, as another shop would that calls it `name`."""
    bundle = request(EXPORT, {'profileId': model, 'operatorApproved': True}, shop.auth)
    was = bundle['modelDigests'][f'{model}@1.0.0']
    definitions = [{**one, 'id': name} if one['id'] == model else one for one in bundle['definitions']]
    now = model_digest(definitions, name, '1.0.0')
    renamed = json.loads(json.dumps(bundle).replace(f'"{model}"', f'"{name}"').replace(f'"{model}@1.0.0"', f'"{name}@1.0.0"').replace(was, now))
    return {**renamed, 'digest': bundle_digest(renamed)}


def two_offers_to_release(shop, hire, relations):
    """A sandbox with two new models; one of them is an offer that can never renew by a plan. Returns the release of both."""
    stage = request('/api/environments', {'name': 'Offers of next season'}, shop.auth)['id']
    inside = {**shop.auth, 'x-tenant': stage}
    publish(request, inside, 'hire-next', hire['parts'], relations=relations)
    one_line_model(request, inside, GOODS, 'map-next')
    changes = request(f'/api/environments/{stage}/diff', headers=shop.auth)['changes']
    chosen = [{'key': one['key'], 'digest': one['digest']} for one in changes]
    assert {'model:hire-next@1.0.0', 'model:map-next@1.0.0'} <= {one['key'] for one in chosen}, chosen
    return lambda expected: request(f'/api/environments/{stage}/release', {'approve': True, 'selections': chosen}, shop.auth, expected)


def names_offer(refusal, offer):
    """The answer names the offer that cannot renew by the plans of the shop, for a program and for a reader."""
    return refusal['pointer'] == f'/release/renews/{offer}' and refusal['detail'].startswith(f'Offer {offer} cannot go on sale in this shop: ')


def published(shop, *models):
    named = ', '.join(f"'{model}'" for model in models)
    return sql(f"SELECT model_id FROM business_model_definitions WHERE tenant='{shop.tenant}' AND model_id IN ({named}) ORDER BY 1").split()


def renewing(shop, hire, relations, window):
    """A plan that a merchant puts on one of the products later stops the sale of the offer."""
    product = hire['parts'][1]['products']['digital-unlock']
    plan = f'/api/payments/subscription-plans/{product}'
    stated = {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1]}
    release = two_offers_to_release(shop, hire, relations)
    made = request(plan, {'revision': 0, 'plan': stated}, shop.auth, method='PUT')
    cart = request('/store-api/checkout/cart', {}, shop.public)
    buyer = {**shop.public, 'sw-context-token': cart['token']}
    lines = cart_lines(request, buyer, shop.tenant, hire, window)
    refused = request('/store-api/checkout/cart/line-item', {'items': lines}, buyer, 409)
    assert 'renews by subscription' in json.dumps(refused), refused
    said = compose(shop, 'hire-again', hire['parts'], [couple(LOAN, ACCESS)], 400, previewOnly=True)
    reasons = [(one['code'], one.get('index'), one['from']) for one in said['errors'][0]['reasons']]
    assert reasons == [('renews', 0, LOAN), ('renews_kind', None, LOAN), ('renews_kind', None, USAGE)], reasons
    # An import asks the same question in the shop that receives the offer. What this shop published before stays as it is.
    imported = request(IMPORT, handed_over(shop, 'hire', 'hire-imported'), shop.auth, 400)['errors'][0]
    composed = compose(shop, 'hire-imported', hire['parts'], relations, 400, previewOnly=True)['errors'][0]
    assert imported['reasons'] == composed['reasons'] and {one['code'] for one in imported['reasons']} == {'renews', 'renews_kind'}, imported
    assert names_offer(imported, 'hire-imported@1.0.0'), imported
    assert sql(f"SELECT count(*) FROM business_model_definitions WHERE tenant='{shop.tenant}' AND model_id='hire-imported'") == '0'
    # So does a release from a sandbox, whose product has no plan. One such offer keeps everything back, and the answer says which.
    refused = release(400)['errors'][0]
    assert names_offer(refused, 'hire-next@1.0.0') and refused['reasons'] == imported['reasons'], refused
    assert published(shop, 'hire-next', 'map-next') == [], 'a refused release publishes nothing'
    request(IMPORT, handed_over(shop, 'hire', 'hire'), shop.auth)
    request(plan, {'revision': made['revision'], 'plan': {**stated, 'active': False}}, shop.auth, method='PUT')
    request('/store-api/checkout/cart/line-item', {'items': lines}, buyer)
    request(IMPORT, handed_over(shop, 'hire', 'hire-imported'), shop.auth)
    release(200)
    assert published(shop, 'hire-next', 'map-next') == ['hire-next', 'map-next']
    check('An offer with a stated start, a loan and metered use takes no product with a subscription plan, neither when it is published, imported or released nor in the cart, and the refusal names the offer')


PARTNER = 'service-partner'
SHARE = {'partyId': PARTNER, 'role': 'service', 'shareBps': 1500}


def refund(shop, order, minor):
    move(shop, order, 'payment', 'refunded', amountMinor=minor)


def split_of(shop, order):
    """The recorded split of an order, or none."""
    found = json.loads(sql(f"SELECT coalesce(jsonb_agg(to_jsonb(s)), '[]') FROM order_settlement_splits s WHERE tenant='{shop.tenant}' AND order_id='{order}'"))
    return found[0] if found else None


def left(shop, order):
    """What each party has of the money of an order, by the ledger."""
    rows = json.loads(sql(f"""SELECT coalesce(jsonb_object_agg(party, minor), '{{}}') FROM (
        SELECT split_part(e.account_id, ':', 3) AS party, sum(e.credit_minor-e.debit_minor) AS minor FROM kernel_ledger_entries e
        JOIN kernel_ledger_transactions t ON t.tenant=e.tenant AND t.id=e.transaction_id
        WHERE e.tenant='{shop.tenant}' AND t.agreement_id='{kernel_id(shop, order)}' AND e.account_id LIKE 'acct:party:%' GROUP BY 1) shares"""))
    return {party: minor for party, minor in rows.items()}


def pay_partner(shop, order, expected=200):
    return request(COMMERCE + 'splits/release', {'orderId': order, 'partyId': PARTNER, 'revision': split_of(shop, order)['revision']}, shop.auth, expected)


def one_bill(shop):
    """The parts are paid as one amount, and the partner has its share of what was really paid at every moment."""
    pool(shop, 'press', 20)
    parts = [part(LOAN, shop.product(150.0), 'press'), part(ACCESS, shop.product(10.0)), part(SERVICE, shop.product(40.0))]
    joined = [bill(LOAN, ACCESS, [SHARE]), bill(ACCESS, SERVICE)]
    compose(shop, 'outside', parts, joined[:1], 400, previewOnly=True)
    sold = publish(request, shop.auth, 'service-hire', parts, relations=joined)
    visitor, team = ([row for row in request('/store-api/commerce/models', headers=headers)['models'] if row['id'] == 'service-hire'][0] for headers in (shop.public, shop.auth))
    assert PARTNER in json.dumps(visitor) and 'shareBps' not in json.dumps(visitor) and '"shareBps": 1500' in json.dumps(team), visitor
    check('Everybody reads which partner takes part in an offer, and only the team reads the share of the partner')
    window = slot(2)
    order = order_of(shop, sold, 'shared', window, paid=False)
    assert split_of(shop, order) is None
    move(shop, order, 'payment', 'paid')
    split = split_of(shop, order)
    assert (split['gross_minor'], split['refunded_minor'], split['released_parties']) == (20000, 0, ['merchant']), split
    assert left(shop, order) == {PARTNER: 3000, 'merchant': 17000}, left(shop, order)
    before = owed(shop, order)
    refund(shop, order, 3333)
    assert left(shop, order) == {PARTNER: 2500, 'merchant': 14167} and split_of(shop, order)['refunded_minor'] == 3333, left(shop, order)
    assert owed(shop, order) == before, owed(shop, order)
    check('The payment that settles the price divides it, 30.00 and 170.00, and a refund of 33.33 takes 5.00 and 28.33 back and ends nothing')

    typed = {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 20000, 'shares': [{'partyId': PARTNER, 'role': 'service', 'obligationId': 'x', 'shareMinor': 20000}]}
    for path, body in (('splits', {'orderId': order, 'split': typed}), ('splits/refund', {'orderId': order, 'refundMinor': 1, 'revision': 2})):
        assert 'follow its payments' in json.dumps(request(COMMERCE + path, body, shop.auth, 409)), path
    connect_payout_provider(lambda tenant, text: sql(text.replace(":'shop'", f"'{tenant}'")), shop.tenant)
    paid = pay_partner(shop, order)
    assert paid['releasedMinor'] == 2500 and left(shop, order) == {PARTNER: 0, 'merchant': 14167}, paid
    pay_partner(shop, order, 409)
    refund(shop, order, 6667)
    assert left(shop, order) == {PARTNER: -1000, 'merchant': 8500}, left(shop, order)

    def listed(order):
        row = splits_of(shop, order)[0]
        return row['state'], {share['partyId']: (share['state'], share.get('owedBackMinor')) for share in row['shares']}
    assert listed(order) == ('to_recover', {PARTNER: ('to_recover', 1000), 'merchant': ('own', None)}), listed(order)
    refund(shop, order, 10000)
    assert left(shop, order) == {PARTNER: -2500, 'merchant': 0}, left(shop, order)
    assert listed(order) == ('to_recover', {PARTNER: ('to_recover', 2500), 'merchant': ('own', None)}), listed(order)
    check('Nobody types a split of such an order; the partner is paid what refunds left, and a refund after that shows what it owes back in the ledger and in the list')

    order = order_of(shop, sold, 'one-part', window)
    said_before = end_part(shop, order, ACCESS, preview=True)
    assert (said_before['refundMinor'], said_before['stays']) == (1000, [LOAN, SERVICE]), said_before
    assert said_before['partners'] == [{'partyId': PARTNER, 'lessMinor': 150, 'owesMinor': 0}], said_before
    assert left(shop, order)[PARTNER] == 3000 and pay_partner(shop, order)['releasedMinor'] == 3000
    ended = end_part(shop, order, ACCESS)
    assert ended['partners'] == [{'partyId': PARTNER, 'lessMinor': 150, 'owesMinor': 150}] and left(shop, order)[PARTNER] == 0, ended
    refund(shop, order, 1000)
    assert left(shop, order) == {PARTNER: -150, 'merchant': 16150} and {party: owed_back for party, (_, owed_back) in listed(order)[1].items()}[PARTNER] == 150, listed(order)
    check('Before a part ends the shop reads what stays and what the partner has less then, or owes back once it was paid; the refund does exactly that')

    order = order_of(shop, sold, 'given-back', window)
    withdraw(shop, order)
    assert left(shop, order)[PARTNER] == 3000 and 'still open' in json.dumps(pay_partner(shop, order, 409))
    refund(shop, order, 20000)
    assert left(shop, order) == {PARTNER: 0, 'merchant': 0}, left(shop, order)
    order = order_of(shop, sold, 'never-paid', window, paid=False)
    move(shop, order, 'order', 'cancelled')
    assert split_of(shop, order) is None
    check('While a withdrawal still owes the buyer money no partner is paid from it; after the refund nothing is left to share, and an order nobody paid has no shares')
    proven(shop)


CART = '/store-api/checkout/cart/line-item'
KIT, START = 'starter-kit', 'guided-start'


def said(refused):
    return refused['errors'][0]['detail']


def visitor(shop):
    cart = request('/store-api/checkout/cart', {}, shop.public)
    return {**shop.public, 'sw-context-token': cart['token']}


def refusal(call):
    """What the shop says when it refuses one of the steps of `call`."""
    try:
        call()
    except AssertionError as problem:
        return json.dumps(problem.args[0][3])
    raise AssertionError('nothing was refused')


def a_choice(shop):
    """One part of a choice is bought with everything else, and a part that comes later is nobody's to order."""
    pool(shop, 'drill', 20)
    for name, profile in ((KIT, GOODS), (START, SERVICE), ('handbook', ACCESS)):
        one_line_model(request, shop.auth, profile, name)
    kit, foreign = shop.product(15.0), shop.product(3.0)
    parts = [part(LOAN, shop.product(150.0), 'drill'), named_part(KIT, GOODS, kit), named_part(START, SERVICE, shop.product(15.0)),
             {'id': SERVICE, 'version': '1.0.0'}, named_part('handbook', ACCESS)]
    says = [plain('alternative', KIT, START), when(LOAN, 'damaged', SERVICE), when(LOAN, 'started', 'handbook')]
    preview = compose(shop, 'drill-hire', parts, says, previewOnly=True)
    assert (preview['choices'], sorted(preview['later'])) == ([[START, KIT]], ['handbook', SERVICE]), preview
    sold = publish(request, shop.auth, 'drill-hire', parts, relations=says)
    plan = sold['offerPlan']
    assert (plan['choices'], sorted(plan['later'])) == ([[START, KIT]], ['handbook', SERVICE]), plan
    window = slot(2)
    buyer = visitor(shop)
    items = cart_lines(request, buyer, shop.tenant, sold, window, taken=(KIT, START))
    by_part = {item['offer']['lineId'].split(':')[0]: item for item in items}
    assert set(by_part) == {LOAN, KIT, START}, by_part
    in_cart = request(CART, {'items': [by_part[LOAN]]}, buyer)
    assert len(in_cart['lineItems']) == 1
    request(CART, {'items': [by_part[KIT]]}, buyer)
    assert 'holds two of them' in said(request(CART, {'items': [by_part[START]]}, buyer, 409))
    assert 'ordered on its own' in said(request(CART, {'items': [{'referencedId': foreign, 'quantity': 1}]}, buyer, 409))
    later = {**by_part[START], 'offer': {**by_part[START]['offer'], 'lineId': f'{SERVICE}:service-milestone'}}
    assert 'added later by itself' in said(request(CART, {'items': [later]}, buyer, 409))
    now = request('/store-api/checkout/cart', headers=buyer)
    answer = request('/store-api/checkout/cart', {'revision': now['revision'], 'items': []}, buyer, method='PUT')
    assert answer['lineItems'] == [], answer
    request(CART, {'items': [{'referencedId': foreign, 'quantity': 1}]}, buyer)
    assert 'ordered on its own' in said(request(CART, {'items': [by_part[LOAN]]}, buyer, 409))
    check('A cart holds one part of a choice beside the other parts of the offer; the second one, a part that comes later and another article are refused, and what is in can be taken out')

    neither = refusal(lambda: order_of(shop, sold, 'no-choice', window))
    assert 'Choose one of the parts before ordering' in neither, neither
    before = stock(shop, kit)
    order = order_of(shop, sold, 'with-start', window, taken=(START,))
    assert set(owed(shop, order)) == {LENT, f'{START}:service-milestone'}, owed(shop, order)
    agreement = shop.projection(order)['agreement']
    assert agreement['modelLockId'].startswith(f"{sold['modelId']}@1.0.0+parts.1."), agreement
    [listed] = request(f'{COMMERCE}records/agreements?order={order}', headers=shop.auth)['elements']
    assert (listed['model']['id'], listed['model']['version']) == (sold['modelId'], '1.0.0'), listed
    assert stock(shop, kit) == before, (before, stock(shop, kit))
    other = order_of(shop, sold, 'with-kit', window, taken=(KIT,))
    assert set(owed(shop, other)) == {LENT, f'{KIT}:goods-delivery'}, owed(shop, other)
    assert stock(shop, kit) == before - 1 and shop.projection(other)['agreement']['modelLockId'] != agreement['modelLockId']
    again = order_of(shop, sold, 'with-start-too', window, taken=(START,))
    assert shop.projection(again)['agreement']['modelLockId'] == agreement['modelLockId']
    check('Without a choice nothing is ordered; an order and its agreement know the chosen part alone, and the goods of the other one stay in stock')

    lend(shop, order, 'handover')
    opened = right_of(shop, order)
    assert opened['state'] == 'active' and owed(shop, order)['handbook:digital-unlock'] == 'satisfied', (opened, owed(shop, order))
    holder = right_of(shop, order)['holderId']
    assert holder == shop.projection(order)['agreement']['parties'][0].removeprefix('principal:'), opened
    revision = rental_of(shop, order)['revision']
    with ThreadPoolExecutor(2) as pair:
        ask = {'id': rental_of(shop, order)['id'], 'action': 'claim_damage', 'revision': revision, 'claimMinor': 0}
        answers = [pair.submit(tried, COMMERCE + 'rentals/transition', ask, shop.auth) for _ in range(2)]
        assert sorted(answer.result() for answer in answers) == [200, 409]
    inspection = f'{SERVICE}:service-milestone'
    assert owed(shop, order)[inspection] == 'ready', owed(shop, order)
    lend(shop, order, 'close')
    assert added(shop, order) == {'handbook': 1, SERVICE: 1}, added(shop, order)
    lend(shop, other, 'handover')
    lend(shop, other, 'return_clean')
    lend(shop, other, 'close')
    assert added(shop, other) == {'handbook': 1} and inspection not in owed(shop, other), added(shop, other)
    check('The handover opens the free handbook for the buyer; a damaged machine brings the inspection once, a clean return never')

    settle(shop, order, inspection)
    assert owed(shop, order)[inspection] == 'satisfied', owed(shop, order)
    late = order_of(shop, sold, 'late-money', window, paid=False, taken=(KIT,))
    lend(shop, late, 'handover')
    assert right_of(shop, late)['state'] == 'pending', right_of(shop, late)
    move(shop, late, 'payment', 'paid')
    assert right_of(shop, late)['state'] == 'active', right_of(shop, late)
    gone = order_of(shop, sold, 'gone', window, paid=False, taken=(KIT,))
    move(shop, gone, 'order', 'cancelled')
    assert added(shop, gone) == {} and set(owed(shop, gone).values()) == {'cancelled'}, owed(shop, gone)
    check('What comes later is confirmed like any other part, waits for the payment as well, and never comes to a cancelled order')
    by_order_only(shop, sold, parts, says)
    proven(shop)


def one_booking(shop):
    """The machine and the briefing on it are booked once, and the time is free when both are over."""
    pool(shop, 'excavator', 1)
    lent, briefing = part(LOAN, shop.product(150.0), 'excavator'), part(SLOT, shop.product(20.0), 'excavator')
    joined = together(LOAN, SLOT, 'excavator')
    apart = publish(request, shop.auth, 'two-bookings', [lent, briefing])
    sold = publish(request, shop.auth, 'with-briefing', [lent, briefing], relations=[joined])
    assert 'sameBooking' not in apart['offerPlan'] and [sorted(group) for group in sold['offerPlan']['sameBooking']] == [[SEAT, LENT]], sold['offerPlan']
    window, next_one = slot(2), slot(5)

    buyer = visitor(shop)
    booked = cart_lines(request, buyer, shop.tenant, sold, window)
    assert booked[0]['offer']['subject'] == booked[1]['offer']['subject'], booked
    one_time = {**apart, 'offerPlan': {**apart['offerPlan'], 'sameBooking': [[SEAT, LENT]]}}
    release(buyer, booked)
    twice = cart_lines(request, buyer, shop.tenant, one_time, window)
    assert 'Reserve the time' in said(request(CART, {'items': twice}, buyer, 409))
    release(buyer, twice)
    two_times = [cart_lines(request, buyer, shop.tenant, sold, at)[place] for place, at in enumerate((window, next_one))]
    assert 'differs from the reserved one' in said(request(CART, {'items': two_times}, buyer, 409))
    release(buyer, two_times)
    check('One reservation stands for two lines only where the model says that their parts use one booking, and there it has to be one')

    order = order_of(shop, sold, 'briefed', window)
    assert taken(shop, window) and len(windows_of(shop, order)) == 1, windows_of(shop, order)
    named = {node['nodeKey']: node['record'] for node in request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['obligations']}
    assert named[SEAT]['id'] == windows_of(shop, order)[0] and named[SEAT]['name'] == 'excavator' and named[LENT]['kind'] == 'rentals', named
    lend(shop, order, 'handover')
    answer = lend(shop, order, 'return_clean')
    assert not answer['capacityReleased'] and taken(shop, window), answer
    settle(shop, order, SEAT)
    assert not taken(shop, window), windows_of(shop, order)
    lend(shop, order, 'close')
    check('With a pool of one the second buyer is refused; an early return keeps the time for the briefing, and the briefing frees it')

    order = order_of(shop, sold, 'briefed-first', window)
    settle(shop, order, SEAT)
    lend(shop, order, 'handover')
    lend(shop, order, 'claim_damage', claimMinor=0)
    assert taken(shop, window)
    assert lend(shop, order, 'close')['capacityReleased'] and not taken(shop, window)
    order = order_of(shop, sold, 'briefing-cancelled', window, paid=False)
    move(shop, order, 'order', 'cancelled')
    assert not taken(shop, window)
    check('The time is free once the machine is back after the briefing, and at once after a cancellation')
    proven(shop)


SEAT = 'booking-capacity:capacity-slot'


def release(buyer, items):
    """Give back what the cart of a buyer holds for these lines."""
    for held in sorted({item['offer']['subject']['id'] for item in items}):
        request('/store-api/commerce/capacity/release', {'id': held.removeprefix('alloc:')}, buyer)


def taken(shop, window, resource='excavator'):
    """Whether somebody else is refused this time."""
    other = visitor(shop)
    asked = {'resourceKey': resource, 'startsAt': window[0], 'endsAt': window[1], 'quantity': 1}
    try:
        held = request('/store-api/commerce/capacity/reserve', asked, other)
    except AssertionError as problem:
        assert problem.args[0][1] == 409, problem
        return True
    request('/store-api/commerce/capacity/release', {'id': held['id']}, other)
    return False


def windows_of(shop, order):
    return json.loads(sql(f"SELECT coalesce(jsonb_agg(id), '[]') FROM capacity_allocations WHERE tenant='{shop.tenant}' AND order_id='{order}'"))


def by_order_only(shop, sold, parts, says):
    """No other way to an agreement leaves the choice open, and no price covers parts that are not all bought."""
    closed = 'sell it through an order'
    assert closed in json.dumps(bind(request, shop.auth, 'by-hand', sold, expected=409))
    [listed] = [one for one in request(COMMERCE + 'offers', headers=shop.auth)['offers'] if one['id'] == sold['id']]
    named = {'offerId': sold['id'], 'offerVersion': listed['version'], 'valuationInput': {'selectionKey': sold['id'], 'quantity': 1, 'unitMinor': 100, 'taxBps': 1900, 'currency': 'EUR'}}
    allowed = {'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
               'mandates': [{'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}]}
    shop.setup(allowed)
    assert closed in json.dumps(shop.execute('request_quote', named, 409))
    overall = {'id': sold['id'], 'modelLockId': 'drill-hire@1.0.0', 'offerVersion': listed['version'] + 1, 'parameters': {'unitMinor': 100, 'currency': 'EUR'}, 'active': True}
    assert 'price each part' in json.dumps(request(base.EIS + 'setup', {**allowed, 'offers': [overall]}, shop.auth, 400))
    assert 'price each part' in json.dumps(request(COMMERCE + 'offers/revise', {'offerId': sold['id'], 'expectedVersion': listed['version'], 'unitMinor': 16500}, shop.auth, 400))
    free = {'offerId': sold['id'], 'expectedVersion': listed['version'], 'priceProducts': {f'{SERVICE}:service-milestone': parts[0]['products']['asset-loan']}}
    assert 'it has no price' in json.dumps(request(COMMERCE + 'offers/revise', free, shop.auth, 400))
    priced = [*parts[:3], part(SERVICE, shop.product(9.0)), parts[4]]
    said_so = compose(shop, 'priced-later', priced, says, 400, previewOnly=True)
    assert [one['code'] for one in said_so['errors'][0]['reasons']] == ['later_priced'], said_so
    check('An offer with a choice is sold by orders alone: a quote, an agreement by hand, an overall price and a price for a later part are refused')


def stock(shop, sku):
    return int(sql(f"SELECT stock FROM products WHERE tenant='{shop.tenant}' AND id='{sku}'"))


def added(shop, order):
    """How often each part came to the agreement of an order after it was placed."""
    keys = json.loads(sql(f"SELECT coalesce(jsonb_agg(idempotency_key), '[]') FROM kernel_amendments WHERE tenant='{shop.tenant}' AND agreement_id='{kernel_id(shop, order)}' AND idempotency_key LIKE '%:part:%:added'"))
    parts = [key.removesuffix(':added').split(':part:')[1] for key in keys]
    return {one: parts.count(one) for one in parts}


def settle(shop, order, node, expected=200):
    """The merchant confirms a step no record of the shop reports."""
    listed = request(f'{COMMERCE}records/agreements?order={order}', headers=shop.auth)['elements'][0]
    return request(COMMERCE + 'agreements/settle', {'agreementId': kernel_id(shop, order), 'obligation': node, 'revision': listed['revision']}, shop.auth, expected)


BOX, TALK, INSPECT = f'{KIT}:goods-delivery', f'{START}:service-milestone', f'{SERVICE}:service-milestone'
AGREEMENTS = COMMERCE + 'agreements/'


def reference(shop, name, machines=1, relations=(), own=()):
    """The hire of a machine with access, metered hours, a briefing on it and a choice of a kit or a guided start."""
    pool(shop, 'excavator', machines)
    if not own:
        for model, profile in ((KIT, GOODS), (START, SERVICE)):
            one_line_model(request, shop.auth, profile, model)
        own = [part(LOAN, shop.product(150.0), 'excavator'), part(ACCESS, shop.product(10.0)), metered(shop.product(5.0)), part(SLOT, shop.product(20.0), 'excavator'),
               named_part(KIT, GOODS, shop.product(15.0)), named_part(START, SERVICE, shop.product(15.0)), {'id': SERVICE, 'version': '1.0.0'}]
    says = [*(rule(LOAN, other) for other in (ACCESS, USAGE) for rule in (couple, ends)), together(LOAN, SLOT, 'excavator'), plain('alternative', KIT, START),
            when(LOAN, 'damaged', SERVICE), plain('depends_on', SLOT, START), plain('parallel', LOAN, KIT), *relations]
    return publish(request, shop.auth, name, own, relations=says)


def document(shop, order):
    return request(f'/api/merchant/orders/{order}', headers=shop.auth)


def end_part(shop, order, name, expected=200, revision=None, **more):
    asked = {'orderId': order, 'part': name, 'revision': revision or document(shop, order)['revision'], **more}
    return request(AGREEMENTS + 'end-part', asked, shop.auth, expected)


def effects(answer):
    return {one['part']: (one['effect'], one['started'], one['amountMinor']) for one in answer['parts']}


def article(sold, name):
    """The product that prices the one line of a part."""
    [products] = [list(one['products'].values()) for one in sold['parts'] if one['id'] == name]
    return products[0]


def a_part_ends(shop):
    """The merchant ends one part: what belongs to it goes with its money, what does not goes on."""
    sold = reference(shop, 'hire')
    window = slot(2)
    order = order_of(shop, sold, 'part', window, taken=(KIT,))
    before, known = owed(shop, order), document(shop, order)
    asked = end_part(shop, order, LOAN, preview=True)
    gone = {LOAN: ('withdrawn', False, 15000), ACCESS: ('withdrawn', False, 1000), USAGE: ('withdrawn', False, 500)}
    assert effects(asked) == gone and (asked['refundMinor'], asked['creditMinor'], asked['whole'], asked['preview']) == (16500, 0, False, True), asked
    assert (asked['stays'], asked['partners']) == ([SLOT, KIT], []), asked
    assert asked['parts'][0]['because'] is None and {one['because'] for one in asked['parts'][1:]} == {LOAN}, asked
    after = document(shop, order)
    # A flow of the shop writes its note about the new order whenever it runs.
    changed = {key for key in {*known, *after} - {'activity'} if known.get(key) != after.get(key)}
    assert owed(shop, order) == before and not changed and taken(shop, window), changed
    assert 'revision changed' in said(end_part(shop, order, LOAN, 409, revision=known['revision'] + 1))
    for unknown in ('something', START):
        assert 'no such part' in said(end_part(shop, order, unknown, 400))
    with ThreadPoolExecutor(2) as pair:
        ask = {'orderId': order, 'part': LOAN, 'revision': known['revision']}
        answers = [pair.submit(tried, AGREEMENTS + 'end-part', ask, shop.auth) for _ in range(2)]
        assert sorted(answer.result() for answer in answers) == [200, 409], [answer.result() for answer in answers]
    [entry] = document(shop, order)['returns']
    assert (entry['refundMinor'], entry['whole'], entry['state'], len(entry['positions'])) == (16500, False, 'received', 3), entry
    assert 'Nothing is left' in said(end_part(shop, order, LOAN, 409))
    states = owed(shop, order)
    assert {LENT: states[LENT], HANDED_OVER: states[HANDED_OVER], OPENED: states[OPENED], METERED: states[METERED]} == dict.fromkeys((LENT, HANDED_OVER, OPENED, METERED), 'satisfied'), states
    assert (states[SEAT], states[BOX]) == ('ready', 'ready') and right_of(shop, order)['state'] == 'revoked' and 'access.granted' not in facts(shop, order), states
    assert taken(shop, window) and rental_of(shop, order)['actions'] == [], rental_of(shop, order)
    assert 'was withdrawn' in json.dumps(lend(shop, order, 'handover', 409))
    check('Ending the machine before the handover owes 165.00 back for it, its access and its hours, exactly as the preview said; the briefing keeps the time, the kit its delivery, and nothing is handed over')

    owe(shop, order, 1)
    work_off(shop, 'The days of a part that never began were not passed')
    assert not closes(shop), closes(shop)
    refund(shop, order, 16500)
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    settle(shop, order, SEAT)
    assert not taken(shop, window) and set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    move(shop, order, 'order', 'in_progress')
    assert move(shop, order, 'order', 'completed')['state'] == 'completed'
    check('No day is billed for hours that never began, and the order completes with the kit, the briefing and the refund')

    order = order_of(shop, sold, 'part-unpaid', window, paid=False, taken=(START,))
    assert owed(shop, order)[TALK] == 'pending', owed(shop, order)
    ended = end_part(shop, order, LOAN)
    assert effects(ended) == gone and (ended['refundMinor'], ended['creditMinor']) == (0, 16500), ended
    ended = end_part(shop, order, SLOT)
    assert effects(ended) == {SLOT: ('withdrawn', False, 2000)} and not taken(shop, window), ended
    assert owed(shop, order)[TALK] == 'ready', owed(shop, order)
    move(shop, order, 'payment', 'paid')
    settle(shop, order, TALK)
    assert document(shop, order)['payment']['state'] == 'paid' and set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    assert right_of(shop, order)['state'] == 'revoked', right_of(shop, order)
    check('What nobody paid yet is waived; the time is free with the last part that used it, and the guided start that waited for the briefing goes on without it')

    order = order_of(shop, sold, 'part-by-part', window, taken=(KIT,))
    for name, amount in ((KIT, 1500), (LOAN, 16500)):
        assert end_part(shop, order, name)['refundMinor'] == amount
    last = end_part(shop, order, SLOT)
    assert last['whole'] and last['refundMinor'] == 2000 and not taken(shop, window), last
    refund(shop, order, 20000)
    assert document(shop, order)['state'] == 'cancelled' and set(owed(shop, order).values()) == {'cancelled', 'satisfied'}, owed(shop, order)
    check('An order all of whose parts were ended one after another is over once its money went back')
    running(shop, sold, window)
    by_article(shop, sold)
    never_used(shop)
    still_waiting(shop)
    proven(shop)


def running(shop, sold, window):
    """A part that has begun ends with its price kept, one that is out has to come back first, and `cascade` pays back."""
    order = order_of(shop, sold, 'part-out', window, taken=(KIT,))
    lend(shop, order, 'handover')
    for preview in (True, False):
        assert 'returnFirst' in said(end_part(shop, order, LOAN, 409, preview=preview))
    assert right_of(shop, order)['state'] == 'active' and document(shop, order).get('returns', []) == []
    lend(shop, order, 'return_clean')
    ended = end_part(shop, order, LOAN)
    assert effects(ended) == {LOAN: ('withdrawn', True, 15000)} and ended['refundMinor'] == 15000, ended
    lend(shop, order, 'close')
    refund(shop, order, 15000)
    check('A machine that is out has to come back first; then its price is owed back and what it had ended keeps its own')

    parts = [part(LOAN, shop.product(150.0), 'excavator'), part(ACCESS, shop.product(10.0)), part(SERVICE, shop.product(40.0)), named_part(KIT, GOODS, shop.product(15.0))]
    for policy, effect, amount, when_then in (('terminate', 'ended', 0, slot(5)), ('cascade', 'withdrawn', 1000, slot(7))):
        club = publish(request, shop.auth, f'open-{policy}', parts, relations=[ends(LOAN, ACCESS, policy), ends(LOAN, SERVICE, 'cascade')])
        order = order_of(shop, club, f'open-{policy}', when_then)
        assert right_of(shop, order)['state'] == 'active', right_of(shop, order)
        ended = end_part(shop, order, LOAN)
        assert effects(ended) == {LOAN: ('withdrawn', False, 15000), ACCESS: (effect, True, amount), SERVICE: ('withdrawn', False, 4000)}, ended
        assert ended['refundMinor'] == 19000 + amount and right_of(shop, order)['state'] == 'revoked', ended
        done = {'access.revoke': 1, 'part.withdrawn': 2 + (policy == 'cascade'), 'part.ended': policy == 'terminate'}
        assert {name: facts(shop, order).get(name, 0) for name in done} == done, facts(shop, order)
    check('Access that is used already ends with the machine and keeps its price under terminate; under cascade its price goes back as well')


def by_article(shop, sold):
    """A withdrawal a buyer filed can name the article of a part, and then means the part as a whole."""
    window = slot(9)
    order = order_of(shop, sold, 'by-article', window, taken=(KIT,))
    withdraw(shop, order, article(sold, KIT))
    withdraw(shop, order, article(sold, LOAN))
    kit, machine = document(shop, order)['returns']
    assert (kit['refundMinor'], machine['refundMinor']) == (1500, 16500) and len(machine['positions']) == 3 and len(machine['along']) == 2, machine
    states = owed(shop, order)
    assert states[SEAT] == 'ready' and states[LENT] == states[BOX] == 'satisfied' and taken(shop, window), states
    order = order_of(shop, sold, 'only-access', slot(11), taken=(KIT,))
    withdraw(shop, order, article(sold, ACCESS))
    [entry] = document(shop, order)['returns']
    assert entry['refundMinor'] == 1000 and right_of(shop, order)['state'] == 'revoked' and owed(shop, order)[METERED] == 'pending', entry
    lend(shop, order, 'handover')
    assert right_of(shop, order)['state'] == 'revoked' and owed(shop, order)[METERED] == 'ready', owed(shop, order)
    lend(shop, order, 'return_clean')
    lend(shop, order, 'close')
    pair = [part(LOAN, shop.product(30.0), 'excavator'), {'id': 'marketplace', 'version': '1.0.0', 'products': {'partner-delivery': shop.product(9.0), 'partner-split': shop.product(1.0)}}]
    two = publish(request, shop.auth, 'two-lines', pair)
    order = order_of(shop, two, 'half-a-part', slot(13))
    assert 'as a whole' in said(withdraw(shop, order, two['parts'][1]['products']['partner-split'], expected=409))
    check('A withdrawal that names the article of a part takes the part with all that belongs to it; half a part is refused')


def never_used(shop):
    """Hours a buyer could use from the start cost their base fee only when the part began before it was withdrawn."""
    sold = publish(request, shop.auth, 'hours', [metered(shop.product(5.0)), named_part(KIT, GOODS, shop.product(15.0))])
    unused, used = (order_of(shop, sold, label, None) for label in ('hours-unused', 'hours-used'))
    shop.measure(used, day(0), 12)
    for order, begun in ((unused, False), (used, True)):
        assert effects(end_part(shop, order, USAGE)) == {USAGE: ('withdrawn', begun, 500)}
        owe(shop, order, 0)
    work_off(shop, 'The last days of the withdrawn parts were not passed')
    found = {order: closes(shop).get((kernel_id(shop, order), day(0))) for order in (unused, used)}
    assert found == {unused: None, used: [(WORKER, 2000 + 2 * 150)]}, found
    check('A part billed by use that was withdrawn before anybody used it costs no base fee, and one that was used is billed to its end')


def still_waiting(shop):
    """A booked part can be withdrawn while it still waits for another part, and somebody else can book its time at once."""
    sold = publish(request, shop.auth, 'fitted-later', [named_part(KIT, GOODS, shop.product(15.0)), part(SLOT, shop.product(20.0), 'excavator')],
                   relations=[plain('depends_on', KIT, SLOT)])
    window = slot(15)
    order = order_of(shop, sold, 'fitted-later', window)
    assert owed(shop, order)[SEAT] == 'pending' and taken(shop, window), owed(shop, order)
    assert effects(end_part(shop, order, SLOT)) == {SLOT: ('withdrawn', False, 2000)}
    assert not taken(shop, window), windows_of(shop, order)
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    assert owed(shop, order)[SEAT] == 'satisfied' and not taken(shop, window), owed(shop, order)
    check('A time whose part was withdrawn while it still waited for the delivery is free at once')


def at_its_time(shop):
    """Access starts and ends at the distance from the loan the model states, whenever it was paid."""
    pool(shop, 'crane', 20)
    parts = [part(LOAN, shop.product(150.0), 'crane'), part(ACCESS, shop.product(10.0))]
    window, hour = slot(2), 3600
    sell = lambda name, *relations: publish(request, shop.auth, name, parts, relations=relations)
    use = lambda right, expected: request(COMMERCE + 'entitlements/transition', {'id': right['id'], 'action': 'redeem', 'revision': right['revision']}, shop.auth, expected)
    now = lambda: int(sql('SELECT floor(extract(epoch FROM now()))::bigint'))

    until_then = sell('until-then', couple(LOAN, ACCESS), couple(LOAN, ACCESS, 'before_end', hour))
    paid = order_of(shop, until_then, 'paid-before', window)
    late = order_of(shop, until_then, 'paid-after', window, paid=False)
    for order in (paid, late):
        lend(shop, order, 'handover')
    move(shop, late, 'payment', 'paid')
    for order in (paid, late):
        right = right_of(shop, order)
        assert right['state'] == 'active' and right['validUntil'] == window[1] - hour and right['validFrom'] <= now(), (right, window)
        use(right, 200)
    check('Access that ends an hour before the agreed end of the machine ends then, whether it was paid before or after the handover')

    after = sell('an-hour-later', couple(LOAN, ACCESS, offset=hour), ends(LOAN, ACCESS))
    order = order_of(shop, after, 'an-hour-later', window)
    begin = now()
    lend(shop, order, 'handover')
    right = right_of(shop, order)
    assert right['state'] == 'active' and begin + hour <= right['validFrom'] <= now() + hour, (right, begin)
    use(right, 409)
    after = sell('when-it-is-back', couple(LOAN, ACCESS, 'after_completion', hour))
    order = order_of(shop, after, 'when-it-is-back', window)
    lend(shop, order, 'handover')
    assert right_of(shop, order)['state'] == 'pending'
    for action in ('return_clean', 'close'):
        lend(shop, order, action)
    right = right_of(shop, order)
    assert right['state'] == 'active' and right['validFrom'] >= begin + hour and use(right, 409), right
    check('An hour after the handover or after the return means that moment and one hour, and nobody uses the access before')
    proven(shop)


def long_enough(shop):
    """A booking in which access would be over before it begins is refused before anybody pays, and the refusal says how long it has to be."""
    pool(shop, 'lift', 20)
    hour = 3600
    begin = slot(2)[0]
    parts = [part(LOAN, shop.product(150.0), 'lift'), part(ACCESS, shop.product(10.0))]
    ending = couple(LOAN, ACCESS, 'before_end', 2 * hour)
    sold = publish(request, shop.auth, 'lift-hire', parts, relations=[couple(LOAN, ACCESS), ending])
    words = (409, 'The access in this offer would end before it begins; book a time longer than 2 hours')

    buyer = visitor(shop)
    refused = request(CART, {'items': cart_lines(request, buyer, shop.tenant, sold, (begin, begin + 2 * hour))}, buyer, 409)
    assert (409, said(refused)) == words and refused['errors'][0]['pointer'] == '/offer/bookLonger/120', refused
    ways = composed_cart.Ways(base.answer, shop.tenant, shop.auth)
    for name in ways.STATING:
        buyer = visitor(shop)
        for length, expected in ((hour, words), (2 * hour + 60, (200, None))):
            lines = cart_lines(request, buyer, shop.tenant, sold, (begin, begin + length))
            assert getattr(ways, name)(buyer, lines) == expected, (name, length)
            assert len(ways.cart(buyer)['lineItems']) == (2 if expected[0] == 200 and name != 'store_preview' else 0), (name, length)
    composed_cart.open_register(base.answer, shop.auth)
    cashier = lambda call, sale, resource, window, quantity: call(COMMERCE + 'capacity/reserve', {
        'resourceKey': resource, 'startsAt': window[0], 'endsAt': window[1], 'quantity': quantity, 'cartId': sale['id']}, shop.auth)
    for how in ('add', 'items'):
        till = composed_cart.Register(base.answer, shop.auth)
        for length, expected in ((hour, words), (2 * hour + 60, (200, None))):
            lines = cart_lines(request, till.sale, shop.tenant, sold, (begin, begin + length), hold=cashier)
            assert till.change(how, lines) == expected, (how, length)
            assert len(till.sale['lineItems']) == (2 if expected[0] == 200 else 0), (how, length)
    check('A loan that is not longer than the time its access ends before the return is refused in the cart, by an agent and at the register, and one of a minute more is sold')

    # The order looks again: a cart can be older than the rule.
    buyer, cart = shop.fill(lambda buyer: cart_lines(request, buyer, shop.tenant, sold, (begin, begin + 3 * hour)))
    token = buyer['sw-context-token']
    sql(f"UPDATE carts SET data=replace(data::text, '{begin + 3 * hour}', '{begin + hour}')::jsonb WHERE tenant='{shop.tenant}' AND token='{token}'")
    assert (409, said(shop.place(buyer, cart, 'stored-short', 409))) == words
    assert sql(f"SELECT count(*) FROM orders WHERE tenant='{shop.tenant}'") == '0'
    check('An order of a cart that already holds such a booking is refused as well, and nothing is owed or paid')

    order = order_of(shop, sold, 'long-enough', (begin, begin + 3 * hour))
    lend(shop, order, 'handover')
    assert right_of(shop, order)['validUntil'] == begin + hour, right_of(shop, order)
    at_once = publish(request, shop.auth, 'lift-with-guide', parts, relations=[ending])
    order = order_of(shop, at_once, 'guide-before', (begin, begin + hour))
    right = right_of(shop, order)
    assert right['state'] == 'active' and right['validUntil'] == begin - hour, right
    request(COMMERCE + 'entitlements/transition', {'id': right['id'], 'action': 'redeem', 'revision': right['revision']}, shop.auth)
    now = int(sql('SELECT floor(extract(epoch FROM now()))::bigint'))
    buyer = visitor(shop)
    lines = cart_lines(request, buyer, shop.tenant, at_once, (now, now + hour))
    status, told = ways.store_add(buyer, lines)
    assert status == 409 and 'book a time longer than' in told, told
    check('Access that begins with the payment can be used until its end, also when the loan is short, and is refused only once that end has passed')

    # The briefing uses the booking of the machine, so it is given once the machine is there and not when the order is paid.
    briefing = part(SLOT, shop.product(20.0), 'lift')
    briefed = publish(request, shop.auth, 'lift-with-briefing', [*parts, briefing], relations=[
        together(LOAN, SLOT, 'lift'), plain('depends_on', SLOT, ACCESS), ending])
    buyer = visitor(shop)
    assert ways.store_add(buyer, cart_lines(request, buyer, shop.tenant, briefed, (begin, begin + hour))) == words
    order = order_of(shop, briefed, 'briefed-in-time', (begin, begin + 3 * hour))
    settle(shop, order, SEAT)
    right = right_of(shop, order)
    assert right['state'] == 'active' and right['validUntil'] == begin + hour, right
    check('Access that waits for a briefing on the machine needs a loan longer than the time it ends before the return, and opens with the briefing')
    proven(shop)


PAY = COMMERCE + 'usage/payments'
SHARED = [bill(LOAN, ACCESS, [SHARE]), *(bill(LOAN, other) for other in (USAGE, SLOT, KIT, START))]


def splits_of(shop, order):
    return request(f'{COMMERCE}records/splits?order={order}', headers=shop.auth)['elements']


def paid_use(shop):
    """What a buyer pays for a bill of use is recorded once per receipt, and the partner has its share of it."""
    sold = reference(shop, 'shared-hire', machines=9, relations=SHARED)
    order = order_of(shop, sold, 'paid-use', slot(2), taken=(KIT,))
    lend(shop, order, 'handover')
    today = day(0)
    pay = lambda minor, receipt, expected=200, kind='paid': request(PAY, {
        'orderId': order, 'periodKey': today, 'amountMinor': minor, 'receipt': receipt, 'kind': kind}, shop.auth, expected)
    assert 'no bill yet' in said(pay(5000, 'bank-1', 409))
    assert shop.bill(order, today, 30) == 5000
    assert 'exceed its bill' in said(pay(5001, 'bank-1', 409)) and 'not been paid that much' in said(pay(1, 'bank-1', 409, kind='refunded'))
    with ThreadPoolExecutor(2) as pair:
        answers = [one.result() for one in [pair.submit(pay, 5000, 'bank-1') for _ in range(2)]]
    assert sorted(answer['recorded'] for answer in answers) == [False, True] and {answer['paidMinor'] for answer in answers} == {5000}, answers
    assert not pay(5000, ' bank-1 ')['recorded'], 'Blanks around a receipt make another one of it'
    assert 'another amount' in said(pay(4999, 'bank-1', 409)) and 'exceed its bill' in said(pay(1, 'bank-2', 409))
    own, used = sorted(splits_of(shop, order), key=lambda row: row.get('periodKey', ''))
    name = f'{order}:usage:{today}'
    assert (own['reference'], own['grossMinor']) == (order, 20000) and 'periodKey' not in own, own
    assert (used['reference'], used['orderId'], used['periodKey'], used['grossMinor']) == (name, order, today, 5000), used
    assert [(share['partyId'], share['shareMinor']) for share in used['shares']] == [(PARTNER, 750), ('merchant', 4250)], used
    assert left(shop, order) == {PARTNER: 3750, 'merchant': 21250}, left(shop, order)
    known = facts(shop, order)
    assert known['usage.paid'] == 1, known
    check('A bill of 50.00 recorded twice with one receipt is paid once and gives the partner 7.50 beside the 30.00 of the order')

    by_hand_and_paid_out(shop, order, name)
    order = order_of(shop, sold, 'paid-in-parts', slot(2), taken=(START,))
    lend(shop, order, 'handover')
    assert shop.bill(order, today, 10) == 2000
    pay(500, 'bank-3')
    assert len(splits_of(shop, order)) == 1
    pay(1500, 'bank-4')
    assert left(shop, order)[PARTNER] == 3000 + 300 and len(splits_of(shop, order)) == 2
    for _ in range(2):
        pay(1000, 'back-1', kind='refunded')
    assert left(shop, order)[PARTNER] == 3300 - 150, left(shop, order)
    pay(1000, 'bank-5')
    assert left(shop, order) == {PARTNER: 3300, 'merchant': 22000 - 3300}, left(shop, order)
    check('A bill paid in parts is divided when it is paid in full; money that goes back takes its part of the share, and money paid again returns it')
    proven(shop)


def by_hand_and_paid_out(shop, order, name):
    """Nobody types a split of a bill, and each split of an order is paid out on its own."""
    for path, body in (('splits', {'orderId': name, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 1, 'shares': [{'partyId': PARTNER, 'role': 'service', 'obligationId': 'x', 'shareMinor': 1}]}}),
                       ('splits/refund', {'orderId': name, 'refundMinor': 1, 'revision': 1})):
        assert 'follow its payments' in said(request(COMMERCE + path, body, shop.auth, 409)), path
    connect_payout_provider(lambda tenant, text: sql(text.replace(":'shop'", f"'{tenant}'")), shop.tenant)
    paid_out = {}
    for row in splits_of(shop, order):
        paid_out[row['reference']] = request(COMMERCE + 'splits/release', {'orderId': row['reference'], 'partyId': PARTNER, 'revision': row['revision']}, shop.auth)['releasedMinor']
    assert paid_out == {order: 3000, name: 750} and left(shop, order)[PARTNER] == 0, (paid_out, left(shop, order))
    assert [row['state'] for row in splits_of(shop, order)] == ['released'] * 2
    check('Each split of an order is paid out on its own, and nobody types one for a bill')
    paid_back_and_paid_again(shop, order, name)


def paid_back_and_paid_again(shop, order, name):
    """The partner returns what went back to the buyer. When the buyer pays again, the partner gets that part again, and only that."""
    def pay(minor, receipt, kind='paid'):
        request(PAY, {'orderId': order, 'periodKey': name.rsplit(':', 1)[1], 'amountMinor': minor, 'receipt': receipt, 'kind': kind}, shop.auth)

    def period():
        row = next(row for row in splits_of(shop, order) if row['reference'] == name)
        share = next(share for share in row['shares'] if share['partyId'] == PARTNER)
        return row, share, {offer['id']: offer['arguments'] for offer in share['actions']}
    pay(2000, 'back-2', kind='refunded')
    row, share, steps = period()
    assert (row['state'], share['owedBackMinor'], set(steps)) == ('to_recover', 300, {'recover'}) and left(shop, order)[PARTNER] == -300, row
    request(COMMERCE + 'splits/recover', {**steps['recover'], 'amountMinor': 300}, shop.auth)
    assert (period()[0]['state'], left(shop, order)[PARTNER]) == ('released', 0), period()
    pay(2000, 'bank-9')
    row, share, steps = period()
    assert (row['state'], share['state'], share['waitsMinor'], set(steps)) == ('open', 'open', 300, {'release'}), row
    [again] = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['afterPayout']
    assert (again['periodKey'], again['waitsMinor'], again['repaidMinor'], [one['id'] for one in again['actions']]) == (name.rsplit(':', 1)[1], 300, 300, ['release']), again
    assert request(COMMERCE + 'splits/release', steps['release'], shop.auth)['releasedMinor'] == 300
    assert (period()[0]['state'], left(shop, order)[PARTNER]) == ('released', 0), period()
    refused = request(COMMERCE + 'splits/release', {**steps['release'], 'revision': period()[0]['revision']}, shop.auth, 409)
    assert 'already released' in said(refused), refused
    check('What a partner paid back is paid to it again when the buyer pays again, once and no more than that')


HIRE, COURSE, PASS, REVIEW = 'digger-hire', 'safety-course', 'yearly-pass', 'garden-review'
# What the lines and parts of the hire are called where it is a part itself.
MACHINE, MANUAL, INNER_KIT, INNER_START, INNER_CHECK = (f'{HIRE}:{name}' for name in (LOAN, ACCESS, KIT, START, SERVICE))


def standing(shop, order):
    listed = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['parts']
    return {one['part']: (one['state'], one.get('title')) for one in listed}


def one_inside(shop):
    """An offer with a choice, a later part and ends of its own is one part of another offer, and both keep their rules."""
    pool(shop, 'digger', 20)
    for name, profile in ((KIT, GOODS), (START, SERVICE), (COURSE, SERVICE), (REVIEW, SERVICE), (PASS, ACCESS)):
        one_line_model(request, shop.auth, profile, name)
    priced = {LOAN: shop.product(150.0, 'Digger'), ACCESS: shop.product(10.0, 'Manual'), KIT: shop.product(15.0, 'Kit'), START: shop.product(15.0, 'Guided start')}
    own = [part(LOAN, priced[LOAN], 'digger'), part(ACCESS, priced[ACCESS]), named_part(KIT, GOODS, priced[KIT]), named_part(START, SERVICE, priced[START]),
           {'id': SERVICE, 'version': '1.0.0'}]
    alone = publish(request, shop.auth, HIRE, own, relations=[
        couple(LOAN, ACCESS), ends(LOAN, ACCESS), plain('alternative', KIT, START), when(LOAN, 'damaged', SERVICE)])
    hire = {'id': HIRE, 'version': '1.0.0', 'products': {f"{one['id']}:{line}": product for one in own for line, product in one.get('products', {}).items()},
            'resources': [{'lineId': LENT, 'resourceKey': 'digger'}]}
    parts = [hire, named_part(COURSE, SERVICE, shop.product(30.0, 'Course')), named_part(REVIEW, SERVICE, shop.product(20.0, 'Review')), named_part(PASS, ACCESS)]
    around = [ends(HIRE, COURSE, 'cascade'), plain('depends_on', HIRE, REVIEW), when(HIRE, 'returned', PASS)]

    said_so = judged(shop, around, parts)
    assert said_so['publishable'] and [(row['from'], row['to']) for row in said_so['relations']] == [(one['from'], one['to']) for one in around], said_so
    assert (said_so['choices'], said_so['later']) == ([[INNER_START, INNER_KIT]], [INNER_CHECK, PASS]), said_so
    codes = lambda relations, own=parts: [one['code'] for one in judged(shop, relations, own)['reasons']]
    assert codes([plain('depends_on', MACHINE, COURSE)]) == ['unknown_part']
    for chosen in (plain('alternative', HIRE, COURSE), plain('alternative', COURSE, HIRE)):
        [inside] = judged(shop, [chosen], parts)['reasons']
        assert (inside['code'], inside['from'], inside['to'], inside['index']) == ('choice_inside', HIRE, COURSE, 0), inside
    elsewhere = {**hire, 'products': {**hire['products'], f'{ACCESS}:digital-unlock': priced[LOAN]}}
    [same] = judged(shop, around, [elsewhere, *parts[1:]])['reasons']
    assert (same['code'], 'index' in same, f"'{MACHINE}'" in same['reason']) == ('same_product', False, True), same
    sold = publish(request, shop.auth, 'garden-day', parts, relations=around)
    assert (sold['offerPlan']['choices'], sold['offerPlan']['later']) == ([[INNER_START, INNER_KIT]], [INNER_CHECK, PASS]), sold['offerPlan']
    check('An offer with a choice, a later part and ends of its own is published as one part of another offer; a relation that reaches into it or chooses it is refused')

    guest, window = shop, slot(2)
    login = request('/store-api/account/register', {'email': f'buyer-{base.SUFFIX}@example.test', 'name': 'Terms Buyer', 'password': 'Synthetic-buyer-2026!'}, shop.public)
    shop = copy.copy(shop)
    shop.public = {**shop.public, 'x-customer-token': login['customerToken']}
    neither = refusal(lambda: order_of(shop, sold, 'inside-no-choice', window))
    assert 'Choose one of the parts before ordering' in neither, neither
    order = order_of(shop, sold, 'inside', window, taken=(INNER_START,))
    lent, opened, talk, review = f'{HIRE}:{LENT}', f'{HIRE}:{OPENED}', f'{HIRE}:{TALK}', f'{REVIEW}:service-milestone'
    states = {lent: 'ready', f'{lent}:hand_over': 'ready', opened: 'pending', talk: 'ready', f'{COURSE}:service-milestone': 'ready', review: 'pending'}
    assert owed(shop, order) == states, owed(shop, order)
    named = {MACHINE: 'Digger', MANUAL: 'Manual', INNER_START: 'Guided start', COURSE: 'Course', REVIEW: 'Review'}
    assert standing(shop, order) == {name: ('waiting', title) for name, title in named.items()}, standing(shop, order)
    [right] = [one for one in request('/store-api/account/commerce', headers=shop.public)['entitlements'] if one['orderId'] == order]
    assert (right['title'], right['waitsFor']) == ('Manual', [{'title': 'Digger', 'handover': True}]), right
    lend(shop, order, 'handover')
    assert right_of(shop, order)['state'] == 'active' and owed(shop, order)[review] == 'pending', owed(shop, order)
    lend(shop, order, 'claim_damage', claimMinor=0)
    assert added(shop, order) == {INNER_CHECK: 1, PASS: 1} and right_of(shop, order, ACCESS)['state'] == 'revoked', (added(shop, order), owed(shop, order))
    assert right_of(shop, order, PASS)['state'] == 'active' and owed(shop, order)[f'{HIRE}:{INSPECT}'] == 'ready', owed(shop, order)
    lend(shop, order, 'close')
    assert owed(shop, order)[review] == 'pending', owed(shop, order)
    settle(shop, order, talk)
    assert owed(shop, order)[review] == 'ready' and owed(shop, order)[f'{HIRE}:{INSPECT}'] == 'ready', owed(shop, order)
    check('The buyer reads what the manual waits for; the damaged machine ends it, brings the inspection of the inner offer and the pass of the outer one, and the review waits for all that was bought of the inner offer and for nothing that came later')

    parted(shop, sold, window)
    shared_inside(shop, window)
    one_time_inside(shop)
    in_two_steps(shop, sold, window)
    assert alone['digest'] and order_of(guest, alone, 'alone', window, taken=(KIT,))
    proven(shop)


def parted(shop, sold, window):
    """One part of the inner offer ends, then what is left of it, and at another order all of it at once."""
    order = order_of(shop, sold, 'inside-parted', window, taken=(INNER_START,))
    before = owed(shop, order)
    asked = end_part(shop, order, INNER_START, preview=True)
    assert effects(asked) == {INNER_START: ('withdrawn', False, 1500)} and asked['stays'] == [MANUAL, MACHINE, REVIEW, COURSE] and owed(shop, order) == before, asked
    assert end_part(shop, order, INNER_START)['refundMinor'] == 1500
    refund(shop, order, 1500)
    states = owed(shop, order)
    assert (states[f'{HIRE}:{TALK}'], states[f'{HIRE}:{LENT}'], states[f'{REVIEW}:service-milestone']) == ('satisfied', 'ready', 'pending'), states
    ended = end_part(shop, order, MACHINE)
    assert effects(ended) == {MACHINE: ('withdrawn', False, 15000), MANUAL: ('withdrawn', False, 1000), COURSE: ('withdrawn', False, 3000)}, ended
    assert not ended['whole'] and ended['refundMinor'] == 19000 and owed(shop, order)[f'{REVIEW}:service-milestone'] == 'ready', ended
    assert end_part(shop, order, REVIEW)['whole']
    refund(shop, order, 21000)
    assert document(shop, order)['state'] == 'cancelled' and right_of(shop, order)['state'] == 'revoked', owed(shop, order)
    check('One part of the inner offer ends with its 15.00 and leaves the rest; the machine takes its manual along, and with the last part of the inner offer goes the course that belongs to the whole of it, while the review that waited for it goes on')

    order = order_of(shop, sold, 'inside-whole', window, taken=(INNER_KIT,))
    ended = end_part(shop, order, HIRE)
    gone = {MACHINE: ('withdrawn', False, 15000), MANUAL: ('withdrawn', False, 1000), INNER_KIT: ('withdrawn', False, 1500), COURSE: ('withdrawn', False, 3000)}
    assert effects(ended) == gone and ended['refundMinor'] == 20500, ended
    assert added(shop, order) == {}, added(shop, order)
    check('Named as a whole, the inner offer ends with every part of it, and nothing is added to it any more')


def shared_inside(shop, window):
    """A partner of the inner offer has its share of the money, and nothing that is paid stands beside it."""
    shared = [part(LOAN, shop.product(150.0), 'digger'), part(ACCESS, shop.product(50.0))]
    publish(request, shop.auth, 'partner-hire', shared, relations=[bill(LOAN, ACCESS, [SHARE])])
    inner = {'id': 'partner-hire', 'version': '1.0.0', 'products': {f"{one['id']}:{line}": product for one in shared for line, product in one['products'].items()},
             'resources': [{'lineId': LENT, 'resourceKey': 'digger'}]}
    beside = [inner, named_part(COURSE, SERVICE, shop.product(30.0))]
    [refused] = judged(shop, [plain('depends_on', 'partner-hire', COURSE)], beside)['reasons']
    assert refused['code'] == 'outside_group', refused
    [other] = judged(shop, [bill('partner-hire', COURSE)], beside)['reasons']
    assert other['code'] == 'second_group' and "'partner-hire:bill'" in other['reason'], other
    joined = publish(request, shop.auth, 'partner-course', beside, relations=[bill('partner-hire', COURSE, group='partner-hire:bill')])
    order = order_of(shop, joined, 'inside-joined', window)
    assert left(shop, order) == {PARTNER: 3450, 'merchant': 19550}, left(shop, order)
    sold = publish(request, shop.auth, 'partner-day', [inner, named_part(PASS, ACCESS)], relations=[when('partner-hire', 'returned', PASS)])
    order = order_of(shop, sold, 'inside-shared', window)
    assert left(shop, order) == {PARTNER: 3000, 'merchant': 17000}, left(shop, order)
    assert end_part(shop, order, f'partner-hire:{ACCESS}')['partners'] == [{'partyId': PARTNER, 'lessMinor': 750, 'owesMinor': 0}]
    refund(shop, order, 5000)
    assert left(shop, order) == {PARTNER: 2250, 'merchant': 12750}, left(shop, order)
    check('The partner of the inner offer has 30.00 of 200.00 and 22.50 once a part was refunded; another part with a price beside it is refused until the outer offer puts it into the group of the inner one')


def one_time_inside(shop):
    """What is lent inside of an offer and booked beside it is one booking of one machine, and it is free once both are over."""
    pool(shop, 'roller', 1)
    lent = [part(LOAN, shop.product(150.0), 'roller'), part(ACCESS, shop.product(10.0))]
    publish(request, shop.auth, 'roller-hire', lent, relations=[couple(LOAN, ACCESS), ends(LOAN, ACCESS)])
    inner = {'id': 'roller-hire', 'version': '1.0.0', 'products': {f"{one['id']}:{line}": product for one in lent for line, product in one['products'].items()},
             'resources': [{'lineId': LENT, 'resourceKey': 'roller'}]}
    briefed = [inner, part(SLOT, shop.product(20.0), 'roller')]
    sold = publish(request, shop.auth, 'roller-day', briefed, relations=[together('roller-hire', SLOT, 'roller')])
    [booked] = sold['offerPlan']['sameBooking']
    assert sorted(booked) == sorted([f'roller-hire:{LENT}', SEAT]), booked
    window = slot(4)
    order = order_of(shop, sold, 'one-time-inside', window)
    assert taken(shop, window, 'roller') and owed(shop, order)[f'roller-hire:{LENT}'] == 'ready', owed(shop, order)
    assert effects(end_part(shop, order, SLOT)) == {SLOT: ('withdrawn', False, 2000)} and taken(shop, window, 'roller')
    assert end_part(shop, order, 'roller-hire')['refundMinor'] == 16000 and not taken(shop, window, 'roller')
    check('The machine lent inside of an offer and booked beside it is held once, stays held while one of the two is left and is free once both are over')


def in_two_steps(shop, sold, window):
    """An offer inside of an offer inside of an offer, and one that comes later as a whole."""
    priced = {f"{one['id']}:{line}": product for one in sold['parts'] for line, product in one.get('products', {}).items()}
    day_ = {'id': 'garden-day', 'version': '1.0.0', 'products': priced, 'resources': [{'lineId': f'{HIRE}:{LENT}', 'resourceKey': 'digger'}]}
    one_line_model(request, shop.auth, GOODS, 'map')
    season = publish(request, shop.auth, 'season', [day_, named_part('map', GOODS, shop.product(5.0))])
    assert season['offerPlan']['choices'] == [[f'garden-day:{INNER_START}', f'garden-day:{INNER_KIT}']], season['offerPlan']
    order = order_of(shop, season, 'season', window, taken=(f'garden-day:{INNER_KIT}',))
    assert end_part(shop, order, f'garden-day:{MACHINE}')['refundMinor'] == 16000
    ended = end_part(shop, order, f'garden-day:{INNER_KIT}')
    assert effects(ended) == {f'garden-day:{INNER_KIT}': ('withdrawn', False, 1500), f'garden-day:{COURSE}': ('withdrawn', False, 3000)}, ended

    free = [named_part(COURSE, SERVICE), named_part(PASS, ACCESS), {'id': SERVICE, 'version': '1.0.0'}]
    publish(request, shop.auth, 'after-care', free, relations=[plain('depends_on', COURSE, PASS), when(PASS, 'started', SERVICE)])
    care = {'id': 'after-care', 'version': '1.0.0'}
    later = publish(request, shop.auth, 'cared-hire', [part(LOAN, shop.product(150.0), 'digger'), care], relations=[when(LOAN, 'returned', 'after-care')])
    order = order_of(shop, later, 'cared', window)
    for action in ('handover', 'return_clean', 'close'):
        lend(shop, order, action)
    lesson, unlock, look = f'after-care:{COURSE}:service-milestone', f'after-care:{PASS}:digital-unlock', f'after-care:{INSPECT}'
    assert added(shop, order) == {'after-care': 1} and right_of(shop, order)['state'] == 'pending', added(shop, order)
    states = owed(shop, order)
    assert (states[lesson], states[unlock], look in states) == ('ready', 'pending', False), states
    settle(shop, order, lesson)
    assert right_of(shop, order)['state'] == 'active' and owed(shop, order)[look] == 'ready', owed(shop, order)
    check('An offer three levels deep ends part by part; one that comes later as a whole comes in its own order, and what a fact adds to it comes after that')


def main():
    server = base.Server()
    try:
        for number, one in enumerate((one_judgement, with_the_machine, one_bill, a_choice, one_booking, a_part_ends, at_its_time, long_enough, paid_use, one_inside)):
            if one.__name__ in (sys.argv[1:] or [one.__name__]):
                one(base.Shop(f'related-{number}'))
    finally:
        server.close()
    print('PASS composed relations')


if __name__ == '__main__':
    main()
