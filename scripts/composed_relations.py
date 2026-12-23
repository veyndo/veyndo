#!/usr/bin/env python3
"""The relations between the parts of one offer over HTTP, from the model to the last bill: what the shop says about them, what an order of the offer promises, and what starts, ends and is paid with them; synthetic data only."""
from concurrent.futures import ThreadPoolExecutor
from itertools import permutations
import json
import sys
import time

import agreed_terms as base
from agreed_terms import check, request, sql
from due_work import WORKER, closes, day, kernel_id, owe, waiting, work_off
from owed_flows import move, owed, right_of, withdraw
from testing.business_records import connect_payout_provider
from testing.kernel_replay import differences, rebuild
from testing.published_sale import ACCESS, COMMERCE, GOODS, LOAN, SERVICE, SLOT, USAGE, cart_lines, part, publish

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


def metered(product):
    return {**part(USAGE, product, tariff=HOURS), 'billingPeriods': {'usage-meter': 'day'}}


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


def proven(shop):
    """The books are even and the state of every agreement follows from its facts and changes alone."""
    uneven = sql(f"SELECT count(*) FROM (SELECT transaction_id FROM kernel_ledger_entries WHERE tenant='{shop.tenant}' "
                 "GROUP BY transaction_id, unit HAVING sum(debit_minor) <> sum(credit_minor)) t")
    assert uneven == '0' and not differences(rebuild(shop.tenant)), (uneven, differences(rebuild(shop.tenant)))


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
    owe(shop, order, 1)
    work_off(shop, 'The day before the handover was not passed')
    assert not closes(shop), closes(shop)
    lend(shop, order, 'handover')
    running = {LENT: 'ready', HANDED_OVER: 'satisfied', OPENED: 'satisfied', METERED: 'ready'}
    assert owed(shop, order) == running and right_of(shop, order)['state'] == 'active', owed(shop, order)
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
    renewing(shop, hire, window)
    proven(shop)


def tried(path, body, headers):
    """The status of a request that may be refused because another one came first."""
    try:
        request(path, body, headers)
        return 200
    except AssertionError as problem:
        return problem.args[0][1]


def renewing(shop, hire, window):
    """A plan that a merchant puts on one of the products later stops the sale of the offer."""
    product = hire['parts'][1]['products']['digital-unlock']
    plan = f'/api/payments/subscription-plans/{product}'
    stated = {'intervalUnit': 'month', 'intervalCount': 1, 'retryDays': [1]}
    made = request(plan, {'revision': 0, 'plan': stated}, shop.auth, method='PUT')
    cart = request('/store-api/checkout/cart', {}, shop.public)
    buyer = {**shop.public, 'sw-context-token': cart['token']}
    lines = cart_lines(request, buyer, shop.tenant, hire, window)
    refused = request('/store-api/checkout/cart/line-item', {'items': lines}, buyer, 409)
    assert 'renews by subscription' in json.dumps(refused), refused
    said = compose(shop, 'hire-again', hire['parts'], [couple(LOAN, ACCESS)], 400, previewOnly=True)
    assert [one['code'] for one in said['errors'][0]['reasons']] == ['renews'], said
    request(plan, {'revision': made['revision'], 'plan': {**stated, 'active': False}}, shop.auth, method='PUT')
    request('/store-api/checkout/cart/line-item', {'items': lines}, buyer)
    check('An offer whose parts end with one another takes no product with a subscription plan, neither when it is published nor in the cart')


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
    check('Nobody types a split of such an order; the partner is paid what refunds left, and a refund after that shows what it owes back')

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


def main():
    server = base.Server()
    try:
        for number, one in enumerate((one_judgement, with_the_machine, one_bill)):
            if one.__name__ in (sys.argv[1:] or [one.__name__]):
                one(base.Shop(f'related-{number}'))
    finally:
        server.close()
    print('PASS composed relations')


if __name__ == '__main__':
    main()
