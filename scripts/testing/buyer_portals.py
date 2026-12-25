"""What `/store-api/account/commerce` answers a buyer, an employee and a partner company over HTTP: the rentals, deposits and contracts of their own orders, the orders their seat in the company reaches, and of a divided payment only the share of their own company, and when that company is needed."""
import json
import time
import uuid

from testing import published_sale
from testing.business_records import ADDRESS, Shop

RECORDS = ('entitlements', 'usage', 'rentals', 'reservations', 'agreements')
ORG = {'name': {'en-GB': 'Fixture'}, 'active': True}
UNIT = {**ORG, 'currency': 'EUR', 'approvalAboveMinor': None, 'budgetMinor': None, 'budgetPeriod': 'month', 'restrictedCatalog': False,
        'requirePurchaseOrder': False, 'costCenter': ''}


class Person:
    """A customer of the shop with a session of their own."""

    def __init__(self, shop, name):
        self.shop, self.email = shop, f'{name}-{shop.id}@example.test'
        self.password = f'Synthetic-{uuid.uuid4().hex}'
        made = shop.req('/store-api/account/register', {
            'email': self.email, 'password': self.password, **{key: ADDRESS[key] for key in ('name', 'firstName', 'lastName')},
            'billingAddress': ADDRESS, 'shippingAddress': ADDRESS}, headers=shop.public)
        self.session = {**shop.public, 'x-customer-token': made['customerToken']}
        self.id = shop.req('/store-api/account/profile', headers=self.session)['id']

    def reads(self, company=None, expected=200, locale=None):
        query = f'?company={company}' if company else ''
        spoken = {'x-commerce-locale': locale} if locale else {}
        return self.shop.req('/store-api/account/commerce' + query, headers={**self.session, **spoken}, expected=expected)

    def cart(self, unit=None):
        """The headers of an open cart of this person, bought for a unit where one is named."""
        visitor = self.shop.visitor()
        cart = self.shop.req('/store-api/account/login', {'email': self.email, 'password': self.password}, headers=visitor)
        buyer = {**visitor, 'sw-context-token': cart['token'], 'x-customer-token': cart['customerToken']}
        if unit:
            self.shop.req('/store-api/b2b/select', {'unitId': unit, 'revision': cart['revision']}, headers=buyer)
        return buyer

    def buys(self, sold, term, unit=None):
        buyer = self.cart(unit)
        items = published_sale.cart_lines(self.shop.call, buyer, self.shop.id, sold, term)
        cart = self.shop.req('/store-api/checkout/cart/line-item', {'items': items}, headers=buyer)
        return self.shop.place((buyer, cart), uuid.uuid4().hex)


def seat(shop, unit, person, permissions, revision=0, active=True):
    return shop.req('/api/b2b/member.save', {'unitId': unit, 'customerId': person.id, 'revision': revision,
                                             'data': {'active': active, 'permissions': permissions}}, headers=shop.owner)


def verify(req, check):
    shop = Shop(req, f'portals-{uuid.uuid4().hex[:8]}')
    day, now = 86400, int(time.time())
    shop.post('/capacity/pools', {'resourceKey': 'lift', 'totalCapacity': 9, 'unit': 'device'})
    sold = shop.publish('lift-days', shop.product('Lift for a day'), 'lift')
    anna, ben, carl, dora = (Person(shop, name) for name in ('anna', 'ben', 'carl', 'dora'))

    # A landlord's customer: the rental with its due date and deposit, the contract and the version it was made with.
    term = (now + day, now + 2 * day)
    order = anna.buys(sold, term)
    shop.post('/rentals', {'id': 'with-deposit', 'orderId': order, 'resourceKey': 'cherry picker', 'depositMinor': 25000, 'startsAt': now - day, 'endsAt': now + day})
    for step in ({'action': 'handover'}, {'action': 'claim_damage', 'damageMinor': 4000}):
        rental = next(row for row in shop.records('rentals', order=order)['elements'] if row['id'] == 'with-deposit')
        offer = next(o for o in rental['actions'] if o['arguments'].get('action') == step['action'])
        shop.run(offer, {name: value for name, value in step.items() if name != 'action'})
    mine = anna.reads()
    rentals = {row['resourceKey']: row for row in mine['rentals']}
    assert set(rentals) == {'lift', 'cherry picker'}, mine
    assert (rentals['lift']['state'], rentals['lift']['startsAt'], rentals['lift']['dueAt']) == ('reserved', *term), mine
    assert rentals['lift']['title'] == 'Lift for a day' and 'title' not in rentals['cherry picker'], mine
    kept = rentals['cherry picker']
    assert (kept['state'], kept['depositMinor'], kept['depositCapturedMinor'], kept['currency'], kept['currencyScale']) == ('damaged', 25000, 4000, 'EUR', 2), kept
    model = {'id': 'lift-days', 'version': '1.0.0'}
    assert [(a['orderId'], a['status'], a['model']) for a in mine['agreements']] == [(order, 'open', model)], mine
    assert all(row['model'] == model for row in mine['rentals']), mine
    # The time a rental booked is part of the rental, so it is not a second record.
    assert mine['reservations'] == [] and mine['orderNumbers'][order], mine
    assert 'shares' not in mine and 'actions' not in json.dumps(mine), 'A buyer is offered no step of the merchant and no payout'
    others = ben.reads()
    assert all(others[kind] == [] for kind in RECORDS) and others['orderNumbers'] == {}, others
    check('A buyer reads the rentals, deposits and contracts of their own orders with the version of the model, and nobody else does')

    # A company: orders reach as far as the seat of the employee.
    for company in ('acme', 'hof'):
        shop.req('/api/b2b/company.save', {'id': company, 'revision': 0, 'data': {**ORG, 'vatId': ''}}, headers=shop.owner)
    for unit, company in (('north', 'acme'), ('south', 'acme'), ('farm', 'hof')):
        shop.req('/api/b2b/unit.save', {'id': unit, 'companyId': company, 'revision': 0, 'data': UNIT}, headers=shop.owner)
    seat(shop, 'north', anna, ['buy', 'companyOrders'])
    first = seat(shop, 'north', ben, ['buy'])
    seat(shop, 'south', carl, ['buy', 'companyOrders', 'payouts'])
    seat(shop, 'farm', dora, ['buy', 'companyOrders', 'payouts'])
    by_anna, by_ben = anna.buys(sold, term, 'north'), ben.buys(sold, term, 'north')

    def orders_of(person, company):
        answer = person.reads(company)
        found = {row['orderId'] for row in answer['rentals']}
        assert found == {row['orderId'] for row in answer['agreements']} == set(answer['orderNumbers']), answer
        return found
    assert orders_of(anna, 'acme') == {by_anna, by_ben}, 'A seat with companyOrders reads every order of its unit and none of the person'
    assert orders_of(ben, 'acme') == {by_ben}, 'Without companyOrders an employee reads their own orders'
    assert orders_of(carl, 'acme') == set(), 'Another unit of the company is another seat'
    for person, company in ((dora, 'acme'), (anna, 'hof'), (anna, 'nobody')):
        person.reads(company, expected=403)
    seat(shop, 'north', ben, ['buy'], revision=first['revision'], active=False)
    ben.reads('acme', expected=403)
    check('A company reads its orders as far as the seat of the employee reaches; another company and a former employee are refused')

    # A partner: of a divided payment only the share of the own company.
    shares = [('hof', 'executor', 1700), ('acme', 'service', 300), ('marketplace', 'platform', 500)]
    shop.post('/splits', {'orderId': by_anna, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 2500, 'shares': [
        {'partyId': party, 'role': role, 'obligationId': party, 'shareMinor': minor} for party, role, minor in shares]}})
    answer = dora.reads('hof')
    number = anna.reads('acme')['orderNumbers'][by_anna]
    assert [(s['orderNumber'], s['role'], s['shareMinor'], s['refundedMinor'], s['released'], s['state'], s['model']) for s in answer['shares']] == [
        (number, 'executor', 1700, 0, False, 'open', model)], answer
    said = json.dumps(answer)
    assert not any(secret in said for secret in (by_anna, anna.email, anna.id, 'acme', 'marketplace', 'partyId', 'grossMinor')), answer
    assert all(answer[kind] == [] for kind in RECORDS), 'The share of an order opens neither the order nor its records'
    assert [s['shareMinor'] for s in carl.reads('acme')['shares']] == [300]
    assert 'shares' not in anna.reads('acme'), 'Payouts are a right of their own'
    # Whoever got the share by hand is needed as well: the lift is what this order is about.
    assert [(one['orderNumber'], one['startsAt'], one['work']) for one in answer['appointments']] == [(number, term[0], ['Lift for a day'])], answer
    check('A partner company reads its own share of an order, never the order, its buyer, the total or another partner')
    appointments(shop, check, ben, carl, dora, now)


def appointments(shop, check, buyer, colleague, partner, now):
    """A partner reads when it is needed and for what, in its own language, from the order on and until its work is done."""
    shop.post('/capacity/pools', {'resourceKey': 'bay', 'totalCapacity': 9, 'unit': 'slot'})
    parts = [published_sale.part(published_sale.SLOT, shop.product('The bay', others={'de': 'Der Platz'}), 'bay'),
             published_sale.part(published_sale.SERVICE, shop.product('Fitting the charger', others={'de': 'Wallbox einbauen'}))]
    shares = [{'partyId': 'hof', 'role': 'executor', 'shareBps': 6000}]
    paid_together = {'kind': 'shared_settlement', 'from': published_sale.SLOT, 'to': published_sale.SERVICE, 'settlementGroup': 'bill', 'shares': shares}
    texts = {code: {'name': name} for code, name in (('en', 'Charging at home'), ('de', 'Laden zu Hause'))}
    sold = published_sale.publish(shop.call, shop.owner, 'visit', parts, relations=[paid_together], texts=texts)
    times = [(now + days * 86400, now + days * 86400 + 7200) for days in (9, 3)]
    late, soon = (buyer.buys(sold, term) for term in times)
    numbers = buyer.reads()['orderNumbers']

    def needed(person, company, locale=None):
        return [(one['orderNumber'], one['startsAt'], one['endsAt'], one['work'], one['offer']) for one in person.reads(company, locale=locale)['appointments']
                if one['resourceKey'] == 'bay']
    told = [(numbers[order], *term, ['Fitting the charger'], 'Charging at home') for order, term in ((soon, times[1]), (late, times[0]))]
    assert needed(partner, 'hof') == told, partner.reads('hof')
    german = [(*one[:3], ['Wallbox einbauen'], 'Laden zu Hause') for one in told]
    assert needed(partner, 'hof', 'de-DE') == german and needed(partner, 'hof', 'fr-FR') == told, partner.reads('hof', locale='de-DE')
    # A room and a lift hired with it take the same hours. The partner comes once, for the room.
    shop.post('/capacity/pools', {'resourceKey': 'hall', 'totalCapacity': 9, 'unit': 'slot'})
    both = [published_sale.part(published_sale.SLOT, shop.product('The hall'), 'hall'), published_sale.part(published_sale.LOAN, shop.product('A lift for the hall'), 'lift')]
    day = published_sale.publish(shop.call, shop.owner, 'hall-day', both, relations=[{**paid_together, 'to': published_sale.LOAN}])
    order = buyer.buys(day, times[0])
    number = buyer.reads()['orderNumbers'][order]
    called = [(one['startsAt'], one['endsAt'], one['work']) for one in partner.reads('hof')['appointments'] if one['orderNumber'] == number]
    assert called == [(*times[0], ['The hall'])], called
    said = json.dumps(partner.reads('hof')['appointments'])
    assert not any(secret in said for secret in (soon, late, buyer.email, buyer.id, 'acme', 'The bay')), said
    assert needed(colleague, 'acme') == [], 'A company without a share of the order is not called'
    assert 'appointments' not in buyer.reads(), 'A buyer reads its booked times as its own'
    check('A partner reads when it is needed and for what in its own language, before the order is paid, and nothing about the buyer')

    _, steps = shop.owed(soon)
    work, place = steps['services:service-milestone'], steps['booking-capacity:capacity-slot']
    assert work['partners'] == ['hof'] and 'partners' not in place and work['debtor'] == 'merchant', steps
    [done] = work['actions']
    shop.run(done)
    assert shop.owed(soon)[1]['booking-capacity:capacity-slot']['state'] == 'ready'
    assert needed(partner, 'hof') == told[1:], partner.reads('hof')
    check('The team reads which partner does a step, and with the work done the partner is not needed any more although the time is still booked')
