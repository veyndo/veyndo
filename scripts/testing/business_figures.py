"""The dashboard figures of the active business models: they equal the lists behind them, follow the active models and stay away without the right."""
import time
import uuid

from testing import published_sale
from testing.business_records import Shop, connect_payout_provider
from testing.usage_agreement import usage_agreement

FIGURES = '/api/merchant/reports/business'
DAY = 86400


def settled(figures):
    """The figures without the moment they were counted for, which moves with every request."""
    due = figures.get('returnsDue')
    if due is None:
        return figures
    assert abs(due['dueBefore'] - time.time() - DAY) < 60, due
    return {**figures, 'returnsDue': {**due, 'dueBefore': None}}


def seed(shop, now):
    """Rentals, meters, access rights and splits in every state that a figure has to tell apart.

    They name orders of another system, which the shop admits until it has agreements for them.
    """
    shop.req('/api/merchant/commerce/authority', {'strict': False}, headers=shop.owner, method='PUT')
    def rental(name, due, *steps):
        shop.post('/rentals', {'id': name, 'orderId': 'order-' + name, 'resourceKey': 'crane', 'depositMinor': 0, 'startsAt': now - 9 * DAY, 'endsAt': due})
        for revision, step in enumerate(steps, 1):
            shop.post('/rentals/transition', {'id': name, 'action': step, 'revision': revision})
    rental('late', now - DAY, 'handover')
    rental('today', now + DAY // 2, 'handover')
    rental('later', now + 5 * DAY, 'handover')
    rental('waiting', now - DAY)
    rental('back', now - DAY, 'handover', 'return_clean')

    def reading(subscription, period, unit, units):
        shop.post('/metering/record', {'subscriptionId': subscription, 'periodKey': period, 'meterUnit': unit, 'quantity': units, 'source': 'gateway', 'externalEventId': uuid.uuid4().hex})
    reading('meter-a', '2026-11', 'kWh', 40)
    reading('meter-a', '2026-11', 'kWh', 2)
    reading('meter-b', '2026-11', 'kWh', 8)
    reading('meter-c', '2026-11', 'm3', 7)
    # A billed period of an agreement is no open usage.
    usage_agreement(shop.call, shop.owner, 'meter-d', {'unit': 'kWh', 'minorPerUnit': 1})
    reading('meter-d', '2026-10', 'kWh', 999)
    shop.post('/metering/rate', {'subscriptionId': 'meter-d', 'periodKey': '2026-10'})

    portal = published_sale.publish(shop.call, shop.owner, 'portal', [published_sale.part(published_sale.ACCESS, shop.product('Portal'))])

    def access(name, **more):
        # Access needs an order that is paid or an agreement the merchant bound.
        shop.cover('order-' + name, portal)
        shop.post('/entitlements', {'id': name, 'orderId': 'order-' + name, 'subjectId': 'portal', 'holderId': 'holder', 'paid': True, **more})
    access('open')
    access('until', validUntil=now + DAY)
    access('over', validUntil=now - DAY)
    access('unpaid', paid=False)
    access('gone')
    shop.post('/entitlements/transition', {'id': 'gone', 'action': 'revoke', 'revision': 1})

    def split(order, currency, scale, **shares):
        parties = [{'partyId': party, 'role': 'executor', 'obligationId': party, 'shareMinor': minor} for party, minor in shares.items()]
        return shop.post('/splits', {'orderId': order, 'split': {'currency': currency, 'currencyScale': scale, 'grossMinor': sum(shares.values()), 'shares': parties}})
    first = split('split-eur', 'EUR', 2, trader=7000, platform=3000)
    split('split-eur-2', 'EUR', 2, trader=500)
    split('split-jpy', 'JPY', 0, trader=900)
    return first


def verify(call, sql):
    """`call(path, body, headers, method, expected)` is the caller's own request; `sql` runs as the database owner."""
    def req(path, body=None, headers=None, method=None, expected=200):
        return call(path, body, headers, method, expected)
    tag = uuid.uuid4().hex[:8]
    shop, other = Shop(req, 'figures-' + tag), Shop(req, 'figures-other-' + tag)

    def figures(headers=None, expected=200):
        return req(FIGURES, headers=headers or shop.owner, expected=expected)
    assert figures() == {'withheld': []}, 'a shop without a business model has no figures'
    models = ['rental', 'usage-billing', 'digital-access', 'marketplace']
    other.activate(*models)
    now = int(time.time())
    split = seed(shop, now)
    shop.activate(*models, 'portal')
    connect_payout_provider(sql, shop.id)
    shop.post('/splits/release', {'orderId': 'split-eur', 'partyId': 'platform', 'revision': split['revision']})

    seen = figures()
    due = seen['returnsDue']
    assert (due['out'], due['due'], due['overdue'], due['elsewhere']) == (3, 2, 1, 0), due
    assert seen['openUsage'] == {'periods': 3, 'units': [{'meterUnit': 'kWh', 'units': 50}, {'meterUnit': 'm3', 'units': 7}], 'moreUnits': False, 'elsewhere': 0}, seen['openUsage']
    assert seen['activeAccess'] == {'count': 2, 'elsewhere': 0}, seen['activeAccess']
    assert seen['duePayouts'] == {'shares': 3, 'elsewhere': 0, 'payoutProvider': True, 'amounts': [
        {'currency': 'EUR', 'currencyScale': 2, 'shares': 2, 'amountMinor': 7500}, {'currency': 'JPY', 'currencyScale': 0, 'shares': 1, 'amountMinor': 900}]}, seen['duePayouts']
    assert seen['withheld'] == [], seen
    # What the marketplace keeps is the shop's own money: it is no payout due, before and after a refund and a payout.
    kept = [{'partyId': party, 'role': role, 'obligationId': party, 'shareMinor': minor}
            for party, role, minor in (('farm', 'executor', 700), ('carrier', 'service', 200), ('market', 'platform', 100))]
    own = shop.post('/splits', {'orderId': 'split-own', 'split': {'currency': 'CHF', 'currencyScale': 2, 'grossMinor': 1000, 'shares': kept}})

    def listed(state):
        """Whether the list of one state shows the split: among the newest and in another order, each with its total."""
        pages = [shop.records('splits', state=state, limit=100, **order) for order in ({}, {'direction': 'asc'})]
        assert all(page['total'] == len(page['elements']) and all(row['state'] == state for row in page['elements']) for page in pages), pages
        return {any(row['orderId'] == 'split-own' for row in page['elements']) for page in pages}

    def unknown_to_the_kernel():
        return next((one['count'] for one in shop.req('/api/merchant/commerce/authority', headers=shop.owner)['missing'] if one['kind'] == 'payouts'), 0)
    without = unknown_to_the_kernel()
    francs = lambda: next(((row['shares'], row['amountMinor']) for row in figures()['duePayouts']['amounts'] if row['currency'] == 'CHF'), None)
    assert francs() == (2, 900), figures()['duePayouts']
    own = shop.post('/splits/refund', {'orderId': 'split-own', 'refundMinor': 500, 'revision': own['revision']})
    assert francs() == (2, 450), figures()['duePayouts']
    for party, left in (('farm', (1, 100)), ('carrier', None)):
        own = shop.post('/splits/release', {'orderId': 'split-own', 'partyId': party, 'revision': shop.records('splits', order='split-own')['elements'][0]['revision']})
        assert francs() == left, figures()['duePayouts']
        # A split is open while somebody else waits for a share, not while the shop's own share is left.
        assert (listed('open'), listed('released')) == ({bool(left)}, {not left}), (party, left)
    # The shop's own share is paid out to nobody, and a split that waits for nothing else needs no agreement any more.
    row = shop.records('splits', order='split-own')['elements'][0]
    assert [share['state'] for share in row['shares']] == ['released', 'released', 'own'] and all(share['actions'] == [] for share in row['shares']), row
    refused = shop.post('/splits/release', {'orderId': 'split-own', 'partyId': 'market', 'revision': row['revision']}, expected=409)
    assert refused['errors'][0]['detail'] == 'This share stays with the shop; there is nothing to pay out', refused
    assert unknown_to_the_kernel() == without - 1, (without, unknown_to_the_kernel())
    # A refund after the payouts is owed back by the partners; the figure falls with every amount they pay and ends with the list behind it.
    nothing = {'shares': 0, 'amounts': [], 'elsewhere': 0}
    assert seen['owedBack'] == figures()['owedBack'] == nothing, figures()['owedBack']
    shop.post('/splits/refund', {'orderId': 'split-own', 'refundMinor': 100, 'revision': row['revision']})
    # Nobody can pay back without an agreement once the shop writes on agreements only, so the split needs one again.
    assert unknown_to_the_kernel() == without, (without, unknown_to_the_kernel())
    for party, minor, (shares, left) in (('farm', 70, (2, 90)), ('carrier', 20, (1, 20))):
        assert figures()['owedBack'] == {'shares': shares, 'elsewhere': 0, 'amounts': [{'currency': 'CHF', 'currencyScale': 2, 'shares': shares, 'amountMinor': left}]}, figures()['owedBack']
        assert other.req(FIGURES, headers=other.owner)['owedBack'] == nothing
        row = shop.records('splits', model='active', state='to_recover')['elements'][0]
        assert sum(share.get('owedBackMinor', 0) for share in row['shares']) == left, row
        shop.post('/splits/recover', {'id': f'back-{party}', 'orderId': 'split-own', 'partyId': party, 'amountMinor': minor, 'revision': row['revision']})
    assert figures()['owedBack'] == nothing and shop.records('splits', model='active', state='to_recover')['total'] == 0, figures()['owedBack']
    assert unknown_to_the_kernel() == without - 1, (without, unknown_to_the_kernel())
    # One partner owes while another one still waits for the same order: both figures count it, and both lists show it.
    parties = [{'partyId': party, 'role': 'executor', 'obligationId': party, 'shareMinor': minor} for party, minor in (('farm', 600), ('carrier', 400))]
    revision = shop.post('/splits', {'orderId': 'split-both', 'split': {'currency': 'CHF', 'currencyScale': 2, 'grossMinor': 1000, 'shares': parties}})['revision']
    step = lambda path, **more: shop.post(path, {'orderId': 'split-both', 'revision': shop.records('splits', order='split-both')['elements'][0]['revision'], **more})
    shop.post('/splits/release', {'orderId': 'split-both', 'partyId': 'farm', 'revision': revision})
    step('/splits/refund', refundMinor=500)
    assert francs() == (1, 200) and [row['amountMinor'] for row in figures()['owedBack']['amounts']] == [300], figures()
    for order in ({}, {'direction': 'asc'}):
        for state in ('open', 'to_recover', 'open,to_recover'):
            page = shop.records('splits', model='active', state=state, limit=100, **order)
            assert [row['orderId'] for row in page['elements']].count('split-both') == 1 and page['total'] == len(page['elements']), (state, order, page)
    assert shop.records('splits', model='active', state='to_recover')['total'] == 1 == figures()['owedBack']['shares']
    step('/splits/recover', id='back-both', partyId='farm', amountMinor=300)
    assert figures()['owedBack'] == nothing and shop.records('splits', model='active', state='to_recover')['total'] == 0, figures()['owedBack']
    step('/splits/release', partyId='carrier')
    assert francs() is None, figures()['duePayouts']
    # Each figure is the total of the list a click on it opens.
    assert shop.records('rentals', model='active', state='handed_over', endsBefore=due['dueBefore'])['total'] == due['due']
    assert shop.records('usage', model='active', state='open')['total'] == seen['openUsage']['periods']
    assert shop.records('entitlements', model='active', state='active')['total'] == seen['activeAccess']['count']
    splits = shop.records('splits', model='active', state='open')['elements']
    assert sum(not share['released'] for row in splits for share in row['shares']) == seen['duePayouts']['shares']
    empty = figures(other.owner)
    assert (empty['returnsDue']['out'], empty['openUsage']['units'], empty['activeAccess']['count'], empty['duePayouts']['amounts'], empty['duePayouts']['payoutProvider']) == (0, [], 0, [], False), empty

    # The right to a figure is the right to its records; without it the figure is named and not shown.
    everything = ['returnsDue', 'openUsage', 'activeAccess', 'duePayouts', 'owedBack']
    assert figures(shop.key('overview.read')) == {'withheld': everything}
    known = settled(seen)
    clerk = settled(figures(shop.key('overview.read', 'orders.read')))
    assert clerk == {**{name: known[name] for name in everything[:3]}, 'withheld': ['duePayouts', 'owedBack']}, clerk
    assert settled(figures(shop.key('overview.read', 'orders.read', 'payments.read'))) == known
    # A right to payments alone does not open the records of orders.
    assert figures(shop.key('overview.read', 'payments.read')) == {'withheld': everything}
    figures(shop.key('catalog.read', 'payments.read'), expected=403)
    figures(shop.public, expected=401)

    # Only active models have figures; what an inactive model left open is named with the others.
    shop.activate('digital-access')
    assert set(figures()) == {'activeAccess', 'withheld'}, figures()
    assert shop.records('rentals', model='active')['total'] == 0 and shop.records('rentals')['total'] > 0
    shop.activate()
    assert figures() == {'withheld': []}
    print('PASS dashboard figures equal their lists, follow the active business models and are withheld without the right to the records')
