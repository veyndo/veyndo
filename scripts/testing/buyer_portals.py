"""What `/store-api/account/commerce` answers a buyer, an employee and a partner company over HTTP: the rentals, deposits and contracts of their own orders, the orders their seat in the company reaches, and of a divided payment only the share of their own company."""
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

    def reads(self, company=None, expected=200):
        query = f'?company={company}' if company else ''
        return self.shop.req('/store-api/account/commerce' + query, headers=self.session, expected=expected)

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
    check('A partner company reads its own share of an order, never the order, its buyer, the total or another partner')
