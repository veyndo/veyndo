"""The dashboard figures of the active business models: they equal the lists behind them, follow the active models and stay away without the right."""
import time
import uuid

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
    """Rentals, meters, access rights and splits in every state that a figure has to tell apart."""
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
    reading('meter-billed', '2026-10', 'kWh', 999)
    # A billed period is not open any more; the agreement of the meter states its price.
    usage_agreement(lambda path, body, headers: shop.req(path, body, headers=headers), shop.owner, 'meter-billed', {'unit': 'kWh', 'baseMinor': 0, 'includedUnits': 0, 'minorPerUnit': 1})
    shop.post('/metering/rate', {'subscriptionId': 'meter-billed', 'periodKey': '2026-10'})

    def access(name, **more):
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
    shop.activate(*models)
    other.activate(*models)
    now = int(time.time())
    split = seed(shop, now)
    connect_payout_provider(sql, shop.id)
    shop.post('/splits/release', {'orderId': 'split-eur', 'partyId': 'platform', 'revision': split['revision']})

    seen = figures()
    due = seen['returnsDue']
    assert (due['out'], due['due'], due['overdue'], due['elsewhere']) == (3, 2, 1, 0), due
    assert seen['openUsage'] == {'periods': 3, 'units': [{'meterUnit': 'kWh', 'units': 50}, {'meterUnit': 'm3', 'units': 7}], 'elsewhere': 0}, seen['openUsage']
    assert seen['activeAccess'] == {'count': 2, 'elsewhere': 0}, seen['activeAccess']
    assert seen['duePayouts'] == {'shares': 3, 'elsewhere': 0, 'payoutProvider': True, 'amounts': [
        {'currency': 'EUR', 'currencyScale': 2, 'shares': 2, 'amountMinor': 7500}, {'currency': 'JPY', 'currencyScale': 0, 'shares': 1, 'amountMinor': 900}]}, seen['duePayouts']
    assert seen['withheld'] == [], seen
    # Each figure is the total of the list a click on it opens.
    assert shop.records('rentals', model='active', state='handed_over', endsBefore=due['dueBefore'])['total'] == due['due']
    assert shop.records('usage', model='active', state='open')['total'] == seen['openUsage']['periods']
    assert shop.records('entitlements', model='active', state='active')['total'] == seen['activeAccess']['count']
    splits = shop.records('splits', model='active', state='open')['elements']
    assert sum(not share['released'] for row in splits for share in row['shares']) == seen['duePayouts']['shares']
    empty = figures(other.owner)
    assert (empty['returnsDue']['out'], empty['openUsage']['units'], empty['activeAccess']['count'], empty['duePayouts']['amounts'], empty['duePayouts']['payoutProvider']) == (0, [], 0, [], False), empty

    # The right to a figure is the right to its records; without it the figure is named and not shown.
    everything = ['returnsDue', 'openUsage', 'activeAccess', 'duePayouts']
    assert figures(shop.key('overview.read')) == {'withheld': everything}
    known = settled(seen)
    clerk = settled(figures(shop.key('overview.read', 'orders.read')))
    assert clerk == {**{name: known[name] for name in everything[:3]}, 'withheld': ['duePayouts']}, clerk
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
