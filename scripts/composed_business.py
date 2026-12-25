#!/usr/bin/env python3
"""One business that uses all eight relations, from the review of its offer to the last bill: the hire of a machine with access, metered hours, a briefing on the machine, a choice between a kit and a guided start, an inspection after damage and a partner with a share. The same story runs in a sandbox with its own clock, after the release of that sandbox and in the live shop, and ends with the same amounts; synthetic data only."""
import copy
import json
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone

import agreed_terms as base
from agreed_terms import SUFFIX, check, request, sql
from composed_relations import (BOX, HANDED_OVER, INSPECT, KIT, LENT, METERED, OPENED, PARTNER, PAY, SEAT, SHARED, START, TALK, added, article, document, end_part,
                                facts, judged, left, lend, metered, order_of, pay_partner, pool, proven, reference, refund, rental_of, settle, slot, splits_of, stock, taken, tried)
from due_work import TODAY, closes, day, kernel_id, work_off
from owed_flows import move, owed, right_of
from testing.business_records import connect_payout_provider
from testing.published_sale import ACCESS, COMMERCE, GOODS, LOAN, SERVICE, SLOT, USAGE, named_part, one_line_model, part

DAY, MODEL = 86400, 'machine-hire'
NAMES = {LOAN: 'Excavator', ACCESS: 'Manual', USAGE: 'Hours', SLOT: 'Briefing', KIT: 'Starter kit', START: 'Guided start'}
# What each party has of the money: after the payment, a refund of 33.33 and a bill of 50.00 for use.
PAID, REFUNDED, USED = {PARTNER: 3000, 'merchant': 17000}, {PARTNER: 2500, 'merchant': 14167}, {PARTNER: 750, 'merchant': 4250}


def both(first, second):
    return {party: first[party] + second[party] for party in first}


class Live:
    """A live shop: what it bills next is moved into the past for the worker, because nobody can set its clock."""

    copied = ()

    def __init__(self, shop, server, period='day'):
        self.shop, self.server = shop, server
        month = f'{TODAY:%Y-%m}'
        self.periods = (day(1), day(0)) if period == 'day' else (f'{TODAY.replace(day=1) - timedelta(days=1):%Y-%m}', month)
        self.window = slot(2)

    def begins(self, order, period):
        """The machine was handed over in this period, and it is over by now."""
        sql(f"UPDATE kernel_billing_schedule SET period_key='{period}', close_at=now()-interval '1 day', available_at=now() "
            f"WHERE tenant='{self.shop.tenant}' AND agreement_id='{kernel_id(self.shop, order)}'")

    def over(self, order, period):
        """The period has ended and the worker did what it owed; a restart and a second worker find nothing more to do."""
        self.begins(order, period)
        work_off(self.shop, 'A period of the machine was not passed')
        before = closes(self.shop)
        self.server.restart()
        work_off(self.shop, 'The second worker did not finish')
        assert closes(self.shop) == before, closes(self.shop)

    def goes_on(self, order):
        """Time passes once more after the last bill."""
        sql(f"UPDATE kernel_billing_schedule SET close_at=now()-interval '1 day', available_at=now() WHERE tenant='{self.shop.tenant}' AND agreement_id='{kernel_id(self.shop, order)}'")
        work_off(self.shop, 'The time after the return was not passed')


class Staged:
    """A sandbox whose clock goes from month to month."""

    copied = [name for model in (KIT, START) for name in (f'offer:{model}', f'{model}@1.0.0')]

    def __init__(self, shop, begin):
        self.shop, self.begin = shop, int(begin)
        month = datetime.fromtimestamp(begin, timezone.utc)
        self.periods = tuple(f'{month.year}-{month.month + more:02d}' for more in (0, 1))
        self.window = (self.begin + DAY, self.begin + 40 * DAY)
        self.set(begin)

    def set(self, moment):
        return request('/api/agent/scenario-clock', {'at': int(moment)}, self.shop.auth)

    def begins(self, order, period):
        """The clock stands where the machine was handed over."""

    def over(self, order, period):
        year, month = map(int, period.split('-'))
        self.set(datetime(year, month + 1, 3, tzinfo=timezone.utc).timestamp())

    def goes_on(self, order):
        self.set(self.begin + 120 * DAY)


def signed_in(shop):
    """The shop as a customer with an account uses it; the orders below are theirs."""
    account = {'email': f'buyer-{SUFFIX}@example.test', 'name': 'Terms Buyer', 'password': 'Synthetic-buyer-2026!'}
    login = request('/store-api/account/register', account, shop.public)
    known = copy.copy(shop)
    known.public = {**shop.public, 'x-customer-token': login['customerToken']}
    return known


def mine(shop, order):
    """The access right as the buyer reads it."""
    [found] = [right for right in request('/store-api/account/commerce', headers=shop.public)['entitlements'] if right['orderId'] == order]
    return found


def stands(shop, order):
    """Where each part of the order stands for the merchant."""
    listed = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['parts']
    return {one['part']: one['state'] for one in listed}


def business(shop, period):
    """The parts of the hire, each with a product of its own."""
    for model, profile in ((KIT, GOODS), (START, SERVICE)):
        one_line_model(request, shop.auth, profile, model)
    priced = {name: shop.product(price, NAMES[name]) for name, price in ((LOAN, 150.0), (ACCESS, 10.0), (USAGE, 5.0), (SLOT, 20.0), (KIT, 15.0), (START, 15.0))}
    return [part(LOAN, priced[LOAN], 'excavator'), part(ACCESS, priced[ACCESS]), metered(priced[USAGE], period), part(SLOT, priced[SLOT], 'excavator'),
            named_part(KIT, GOODS, priced[KIT]), named_part(START, SERVICE, priced[START]), {'id': SERVICE, 'version': '1.0.0'}]


def story(shop, sold, times, partner=PARTNER):
    """Rented, used, paid for by the month, partly refunded, damaged, returned and billed to the end. The shop pays its share to `partner`."""
    first_share, less, used = ({partner if party == PARTNER else party: minor for party, minor in shares.items()} for shares in (PAID, REFUNDED, USED))
    kit = article(sold, KIT)
    in_stock = stock(shop, kit)
    order = order_of(shop, sold, f'story-{shop.tenant}', times.window, taken=(START,))
    states = {LENT: 'ready', HANDED_OVER: 'ready', OPENED: 'pending', METERED: 'pending', SEAT: 'ready', TALK: 'pending'}
    assert owed(shop, order) == states and stock(shop, kit) == in_stock, owed(shop, order)
    assert taken(shop, times.window) and left(shop, order) == first_share, left(shop, order)
    right = mine(shop, order)
    assert (right['state'], right['waitsFor'], right['title']) == ('pending', [{'title': NAMES[LOAN], 'handover': True}], NAMES[ACCESS]), right
    waits = {LOAN: 'waiting', ACCESS: 'waiting', USAGE: 'waiting', SLOT: 'waiting', START: 'waiting'}
    assert stands(shop, order) == waits, stands(shop, order)

    lend(shop, order, 'handover')
    right = mine(shop, order)
    assert right['state'] == 'active' and 'waitsFor' not in right and 'endedAt' not in right, right
    runs = {**waits, LOAN: 'running', ACCESS: 'running', USAGE: 'running'}
    assert stands(shop, order) == runs, stands(shop, order)
    first, last = times.periods
    times.begins(order, first)
    shop.measure(order, first, 30)
    times.over(order, first)
    agreement = kernel_id(shop, order)
    billed = lambda: {period: [total for _, total in rows] for (of, period), rows in closes(shop).items() if of == agreement}
    assert billed() == {first: [5000]}, billed()
    pay = {'orderId': order, 'periodKey': first, 'amountMinor': 5000, 'receipt': 'bank-1', 'kind': 'paid'}
    assert [request(PAY, pay, shop.auth)['recorded'] for _ in range(2)] == [True, False]
    assert left(shop, order) == both(first_share, used), left(shop, order)
    before = owed(shop, order)
    refund(shop, order, 3333)
    assert left(shop, order) == both(less, used) and owed(shop, order) == before and right_of(shop, order)['state'] == 'active', left(shop, order)

    ask = {'id': rental_of(shop, order)['id'], 'action': 'claim_damage', 'revision': rental_of(shop, order)['revision'], 'claimMinor': 0}
    with ThreadPoolExecutor(2) as pair:
        answers = [pair.submit(tried, COMMERCE + 'rentals/transition', ask, shop.auth) for _ in range(2)]
        assert sorted(answer.result() for answer in answers) == [200, 409], [answer.result() for answer in answers]
    after, known = owed(shop, order), facts(shop, order)
    assert (after[OPENED], after[METERED], after[INSPECT], after[SEAT]) == ('satisfied', 'satisfied', 'ready', 'ready'), after
    assert (known['rental.returned'], known['access.revoke'], known['part.ended']) == (1, 1, 2) and added(shop, order) == {SERVICE: 1}, known
    assert taken(shop, times.window), 'The briefing still uses the time'
    right = mine(shop, order)
    assert right['state'] == 'revoked' and right['endedWith'] == NAMES[LOAN] and right['endedAt'] > 0, right
    ended = {**runs, LOAN: 'running', ACCESS: 'ended', USAGE: 'ended', SERVICE: 'waiting'}
    assert stands(shop, order) == ended, stands(shop, order)

    shop.measure(order, last, 20)
    lend(shop, order, 'close')
    times.over(order, last)
    times.goes_on(order)
    assert billed() == {first: [5000], last: [2000 + 10 * 150]}, billed()
    waiting = sql(f"SELECT count(*) FROM kernel_billing_schedule WHERE tenant='{shop.tenant}' AND agreement_id='{agreement}'")
    assert waiting == '0', 'A period follows the return'
    for step in (SEAT, TALK, INSPECT):
        settle(shop, order, step)
    assert not taken(shop, times.window) and set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    assert stands(shop, order) == {**dict.fromkeys((LOAN, SLOT, START, SERVICE), 'fulfilled'), ACCESS: 'ended', USAGE: 'ended'}, stands(shop, order)
    done = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)['parts']
    assert not any(one['actions'] for one in done), ('A part that is done is not taken out of the order', done)
    proven(shop, times.copied)
    return left(shop, order), list(billed().values()), owed(shop, order), facts(shop, order)


def reviewed(shop, sold):
    """The check of the relations, the review and what was published say the same."""
    says = compile_of(shop, sold)['relations']
    answer = judged(shop, says, sold['parts'])
    assert all(one['carriedOut'] for one in answer['relations']) and answer['reasons'] == [], answer
    assert answer['choices'] == sold['offerPlan']['choices'] == [[START, KIT]] and answer['later'] == sold['offerPlan']['later'] == [SERVICE], answer
    turned = [*says, {'kind': 'depends_on', 'from': ACCESS, 'to': LOAN}]
    refused = judged(shop, turned, sold['parts'], 400)['errors'][0]['reasons']
    assert {'circle'} <= {one['code'] for one in refused} and all(one['index'] < len(turned) for one in refused if 'index' in one), refused


def compile_of(shop, sold):
    """The parameters of the published model as the team reads them, with the shares of the partners."""
    listed = request('/store-api/commerce/models', headers=shop.auth)['models']
    return next(model for model in listed if model['id'] == sold['modelId'])['parameters']


def one_part_less(shop, sold, window):
    """The machine is taken out before the handover: no partner is paid from money the buyer gets back."""
    order = order_of(shop, sold, 'one-part-less', window, taken=(KIT,))
    assert end_part(shop, order, LOAN)['refundMinor'] == 16500
    assert stands(shop, order) == {LOAN: 'withdrawn', ACCESS: 'withdrawn', USAGE: 'withdrawn', SLOT: 'waiting', KIT: 'waiting'}, stands(shop, order)
    right = mine(shop, order)
    assert (right['state'], right['endedWith']) == ('revoked', NAMES[LOAN]), right
    connect_payout_provider(lambda tenant, text: sql(text.replace(":'shop'", f"'{tenant}'")), shop.tenant)
    assert left(shop, order) == PAID and 'still open' in json.dumps(pay_partner(shop, order, 409))
    refund(shop, order, 16500)
    assert left(shop, order) == {PARTNER: 525, 'merchant': 2975}, left(shop, order)
    assert pay_partner(shop, order)['releasedMinor'] == 525 and taken(shop, window)
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    settle(shop, order, SEAT)
    assert not taken(shop, window) and set(owed(shop, order).values()) == {'satisfied'}, owed(shop, order)
    check('Taking the machine out owes 165.00 back; the partner waits for that refund and then has 5.25, 15 percent of the 35.00 that stay paid, while the briefing keeps its time and the kit still ships')


def nothing_left(shop, sold, window):
    """The whole order is cancelled before the handover, and one is paid only after the machine is back."""
    in_stock = stock(shop, article(sold, KIT))
    order = order_of(shop, sold, 'cancelled', window, taken=(KIT,))
    refund(shop, order, 20000)
    move(shop, order, 'order', 'cancelled')
    assert left(shop, order) == {PARTNER: 0, 'merchant': 0} and stock(shop, article(sold, KIT)) == in_stock and not taken(shop, window)
    assert set(owed(shop, order).values()) == {'cancelled'} and 'access.granted' not in facts(shop, order) and mine(shop, order)['state'] == 'revoked', owed(shop, order)
    order = order_of(shop, sold, 'paid-at-last', window, paid=False, taken=(START,))
    for action in ('handover', 'return_clean', 'close'):
        lend(shop, order, action)
    move(shop, order, 'payment', 'paid')
    right = mine(shop, order)
    assert right['state'] == 'revoked' and 'access.granted' not in facts(shop, order) and added(shop, order) == {} and left(shop, order) == PAID, (right, owed(shop, order))
    check('A cancelled order frees the time and the goods and leaves no share; paid after the machine is back, access stays ended and the partner still has its share of what was paid')


def staged(shop):
    """A sandbox of the shop with a clock, as its owner uses it."""
    made = request('/api/environments', {'name': 'New hire'}, shop.auth)['id']
    known = copy.copy(shop)
    known.tenant = made
    known.auth = known.public = {**shop.auth, 'x-tenant': made}
    return known


def released(shop, stage):
    """Everything the sandbox changed goes live, as it was reviewed."""
    changes = request(f'/api/environments/{stage.tenant}/diff', headers=shop.auth)['changes']
    chosen = [{'key': one['key'], 'digest': one['digest']} for one in changes]
    done = request(f'/api/environments/{stage.tenant}/release', {'approve': True, 'selections': chosen}, shop.auth)
    assert any(MODEL in name for name in done['published']), done
    assert request(f'/api/environments/{stage.tenant}/diff', headers=shop.auth)['changes'] == []


def same(told, lived):
    """Two tellings of the story end alike in their money, their bills, their steps and the facts they recorded."""
    assert told == lived, [(here, there) for here, there in zip(told, lived) if here != there]


def main():
    server = base.Server()
    try:
        shop = signed_in(base.Shop('composed'))
        times = Live(shop, server)
        sold = reference(shop, MODEL, relations=SHARED, own=business(shop, 'day'))
        reviewed(shop, sold)
        lived = story(shop, sold, times)
        check('Rented, paid, used, partly refunded, damaged and billed: access and use start with the handover and end with the return, the inspection comes once, the partner has 32.50 and the shop 184.17, and a restart and a second worker change nothing')
        one_part_less(shop, sold, slot(5))
        nothing_left(shop, sold, slot(7))
        proven(shop)

        other = base.Shop('composed-staged')
        parts = business(other, 'month')
        stage = staged(other)
        pretend = Staged(signed_in(stage), datetime(2031, 3, 10, tzinfo=timezone.utc).timestamp())
        hire = reference(stage, MODEL, relations=SHARED, own=parts)
        same(story(pretend.shop, hire, pretend), lived)
        check('In a sandbox whose clock goes from month to month the same story ends with the same amounts')
        released(other, stage)
        other = signed_in(other)
        same(story(other, hire, Live(other, server, 'month')), lived)
        check('After the release the live shop sells the reviewed hire, and the story ends the same way')
    finally:
        server.close()
    print('PASS composed business')


if __name__ == '__main__':
    sys.exit(main())
