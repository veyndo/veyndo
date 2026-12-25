"""The merchant's record lists over HTTP: exact totals, model and shop boundaries, offered steps by right and state, payouts and what an order still owes."""
import json
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from testing import partner_debts, published_sale
from testing.usage_agreement import bind, publish_tariff, usage_agreement

COMMERCE = '/api/merchant/commerce'
STEPS = {
    'commerce.rentals.transition': '/rentals/transition', 'commerce.entitlements.transition': '/entitlements/transition',
    'commerce.entitlements.grant': '/entitlements', 'commerce.capacity.release': '/capacity/release',
    'commerce.capacity.reserve': '/capacity/reserve', 'commerce.capacity.pool.save': '/capacity/pools',
    'commerce.metering.record': '/metering/record', 'commerce.metering.rate': '/metering/rate',
    'commerce.splits.record': '/splits', 'commerce.splits.release': '/splits/release',
    'commerce.splits.refund': '/splits/refund', 'commerce.splits.recover': '/splits/recover', 'commerce.agreements.settle': '/agreements/settle',
    'commerce.rentals.create': '/rentals',
}
ADDRESS = {'name': 'Record Buyer', 'firstName': 'Record', 'lastName': 'Buyer', 'street': 'Hauptstr 1',
           'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}


def connect_payout_provider(sql, tenant, ready=True, pays_out=True):
    """The rows a provider's onboarding leaves behind; `sql` runs as the owner of the isolated test database.
    `pays_out=None` is an account whose provider does not say whether it pays out."""
    manifest = json.loads((Path(__file__).parents[2] / 'extensions/apps/payment-provider/manifest.json').read_text())
    manifest['id'] = 'payout_fixture'
    status = {'status': {} if pays_out is None else {'payoutsEnabled': pays_out}}
    sql(tenant, f"""INSERT INTO app_packages(tenant,id,version,manifest,digest) VALUES(:'shop','payout_fixture','1.0.0',$m${json.dumps(manifest)}$m$,'fixture')
        ON CONFLICT(tenant,id) DO UPDATE SET active=true;
        INSERT INTO payment_provider_accounts(tenant,app,channel,account_ref,environment,ready,data)
        VALUES(:'shop','payout_fixture','default','acct-fixture','contract-fixture',{str(ready).lower()},'{json.dumps(status)}')
        ON CONFLICT(tenant,app,channel) DO UPDATE SET ready=EXCLUDED.ready,data=EXCLUDED.data;""")


class Shop:
    """One shop of its own, so that every number in it is known; `made` is the answer of its registration, if it exists."""

    def __init__(self, req, name, made=None):
        self.req, self.name = req, name
        made = made or req('/api/auth/register', {
            'workspaceId': name, 'workspaceName': name, 'name': 'Record Owner',
            'email': f'{name}@example.test', 'password': 'Synthetic-records-password-2026!'})
        self.id = made['workspace']
        self.owner = {'x-tenant': self.id, 'Authorization': 'Bearer ' + made['token']}
        self.public = {'x-tenant': self.id}
        self.sellers = {}

    def call(self, path, body, auth, expected=200):
        return self.req(path, body, headers=auth, expected=expected)

    def visitor(self):
        """A visitor of the storefront with an open cart."""
        return {**self.public, 'sw-context-token': self.req('/store-api/checkout/cart', {}, headers=self.public)['token']}

    def key(self, *permissions):
        made = self.req('/api/workspace/integrations', {'name': 'records', 'permissions': list(permissions), 'expiresInDays': 1}, headers=self.owner)
        return {'x-tenant': self.id, 'Authorization': 'Bearer ' + made['key']}

    def records(self, kind, headers=None, expected=200, **filters):
        query = '&'.join(f'{key}={value}' for key, value in filters.items())
        return self.req(f'{COMMERCE}/records/{kind}?{query}', headers=headers or self.owner, expected=expected)

    def post(self, path, body, headers=None, expected=200):
        return self.req(COMMERCE + path, body, headers=headers or self.owner, expected=expected)

    def run(self, offer, values=None, expected=200, headers=None):
        """Runs an offered step exactly as offered, with the asked values in their places."""
        body = json.loads(json.dumps(offer['arguments']))
        for name, value in (values or {}).items():
            assert name in {field['name'] for field in offer['fields']}, (name, offer)
            *path, last = name.split('.')
            place = body
            for part in path:
                place = place.setdefault(part, {})
            place[last] = value
        return self.post(STEPS[offer['operation']], body, headers=headers, expected=expected)

    def product(self, label, number=None, price=25.0, language='en', others=None):
        """A product with its name in one language, and in `others` by language."""
        sku = str(uuid.uuid4())
        self.req('/api/merchant/products', {
            'id': sku, 'revision': 0,
            'catalog': {'active': True, 'parentId': None, 'productNumber': number or f'REC-{sku[:8]}', 'options': {}, 'categoryIds': []},
            'commerce': {'price': price, 'taxRate': 19, 'stock': 50, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {code: {'name': name, 'description': name} for code, name in {language: label, **(others or {})}.items()}}, headers=self.owner)
        return sku

    def publish(self, model, sku, resource):
        """A published model that rents one resource out."""
        return published_sale.publish(self.call, self.owner, model, [published_sale.part(published_sale.LOAN, sku, resource)])

    def cover(self, reference, sold):
        """An agreement for a reference of another system, so that records can name it."""
        return published_sale.bind(self.call, self.owner, reference, sold)

    def seller(self, profile):
        """The product that sells a line of a built-in model beyond goods; there is one, because its number names the line."""
        if profile not in self.sellers:
            self.sellers[profile] = self.product(profile, number=published_sale.number(profile))
        return self.sellers[profile]

    def activate(self, *models):
        settings = self.req('/api/merchant/commerce', headers=self.owner)
        settings['data']['activeBusinessModels'] = [{'id': model, 'version': '1.0.0'} for model in models]
        self.req('/api/merchant/commerce', settings, headers=self.owner, method='PUT')

    def fill(self, items):
        """A visitor with these lines in the cart, ready to order; `items` may make them for the visitor whose cart holds their times."""
        buyer = self.visitor()
        items = items(buyer) if callable(items) else items
        policy = self.req('/store-api/legal', headers=buyer)
        self.req('/store-api/privacy/consent', {'policyVersion': policy['policyVersion'], 'choices': {'analytics': False}}, headers=buyer, method='PUT')
        cart = self.req('/store-api/checkout/cart/line-item', {'items': items if isinstance(items, list) else [items]}, headers=buyer)
        chosen = {**cart['checkout'], 'customerEmail': f'{uuid.uuid4().hex[:12]}@example.test', 'address': ADDRESS, 'billingAddress': ADDRESS}
        return buyer, self.req('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, headers=buyer, method='PUT')

    def place(self, filled, key, expected=200):
        """Orders a filled cart. The id of the order, or the refusal where one is expected."""
        buyer, cart = filled
        answer = self.req('/store-api/checkout/order', {}, headers={
            **buyer, 'Idempotency-Key': key, 'x-commerce-cart-revision': str(cart['revision']),
            'x-commerce-total-minor': str(round(float(cart['price']['totalPrice']) * 100)), 'x-commerce-currency': 'EUR'}, expected=expected)
        return answer['id'] if expected == 200 else answer

    def order(self, items, key):
        return self.place(self.fill(items), key)

    def rent(self, sold, term):
        """Books the window and orders it under the published model, as the storefront does."""
        return self.order(lambda buyer: published_sale.cart_lines(self.call, buyer, self.id, sold, term), f"{sold['modelId']}-order")

    def shared(self):
        """An order of the marketplace: a partner delivers, and its price is divided."""
        items = published_sale.builtin_lines(self.id, published_sale.MARKET, self.product('Partner goods'), self.seller(published_sale.MARKET))
        return self.order(items, f'shared-{uuid.uuid4().hex[:6]}')

    def metered(self):
        """An order of the bundled usage model, which names no tariff."""
        return self.order([published_sale.builtin_line(self.id, published_sale.USAGE, self.seller(published_sale.USAGE))], f'metered-{uuid.uuid4().hex[:6]}')

    def owed(self, order, headers=None):
        """What an order owes, by the key of the obligation, next to the whole answer."""
        answer = self.req(f'{COMMERCE}/orders/{order}/obligations', headers=headers or self.owner)
        return answer, {node['nodeKey']: node for node in answer['obligations']}

    def balances(self, order):
        accounts = self.req(f'/api/merchant/orders/{order}/projection', headers=self.owner)['ledgerAccounts']
        return {account['id']: account['balanceMinor'] for account in accounts}


def offered(row):
    return [offer['id'] for offer in row['actions']]


def pages(shop, kind, limit, **filters):
    """Every record of a list, page by page; each page names the same total."""
    rows, totals, after = [], set(), {}
    while True:
        page = shop.records(kind, limit=limit, **filters, **after)
        assert len(page['elements']) <= limit, page
        rows += page['elements']
        totals.add(page['total'])
        if not page['nextCursor']:
            assert totals == {len(rows)}, (totals, len(rows))
            return rows
        after = {'after': page['nextCursor']}


def verify(req, sql, check):
    tag = uuid.uuid4().hex[:8]
    shop, other = Shop(req, f'records-{tag}'), Shop(req, f'records-other-{tag}')
    day, now = 86400, int(time.time())
    tools, boats = f'tools-{tag}', f'boats-{tag}'
    orders = {}
    for model in (tools, boats):
        sku, resource = shop.product(model), f'{model}-pool'
        shop.post('/capacity/pools', {'resourceKey': resource, 'totalCapacity': 5, 'unit': 'device'})
        orders[model] = shop.rent(shop.publish(model, sku, resource), (now - 3 * day, now - day))
    goods = shop.order([{'referencedId': shop.product('Plain goods'), 'quantity': 1}], 'plain-goods-order')

    # The checkout made one rental per model; the merchant records 29 more for one and two more for the other.
    def add(order, n, target=shop, **more):
        return target.post('/rentals', {'id': f'{order[:8]}-{n:02}', 'orderId': order, 'resourceKey': 'loan', 'depositMinor': 5000, **more})
    for n in range(29):
        add(orders[tools], n, startsAt=now - day, endsAt=now + (n + 1) * day)
    for n in range(2):
        add(orders[boats], n)
    add(goods, 0)
    # A record names an order or a reference the merchant bound an agreement for.
    refused = other.post('/rentals', {'id': 'nobody', 'orderId': 'foreign-order', 'resourceKey': 'loan', 'depositMinor': 0}, expected=409)
    assert refused['errors'][0]['detail'].startswith('Nothing covers this record yet'), refused
    other.cover('foreign-order', other.publish(f'theirs-{tag}', other.product('Their tools'), 'loan'))
    for n in range(4):
        add('foreign-order', n, target=other)

    def ids(rows):
        return [row['id'] for row in rows]
    mine = pages(shop, 'rentals', 7, model=tools)
    assert len(set(ids(mine))) == len(mine) == 30, ids(mine)
    assert {row['orderId'] for row in mine} == {orders[tools]} and {row['model']['id'] for row in mine} == {tools}, mine[0]
    assert ids(mine) == ids(sorted(mine, key=lambda row: (row['createdAt'], row['id']), reverse=True))[:30] or len({row['createdAt'] for row in mine}) < 30
    theirs = pages(shop, 'rentals', 1, model=boats)
    assert len(theirs) == 3 and {row['orderId'] for row in theirs} == {orders[boats]}, theirs
    assert not {*ids(mine)} & {*ids(theirs)}
    everything = pages(shop, 'rentals', 30)
    assert len(everything) == 34 and len(pages(other, 'rentals', 30)) == 4
    assert not {*ids(everything)} & {*ids(pages(other, 'rentals', 30))}
    assert shop.req(COMMERCE + '/overview', headers=shop.owner)['totals']['rentals'] == 34
    # The other shop reads neither the records nor what a foreign order owes.
    assert other.records('rentals', model=tools)['total'] == 0 == other.records('rentals', order=orders[tools])['total']
    other.req(f'{COMMERCE}/orders/{orders[tools]}/obligations', headers=other.owner, expected=404)
    check('Thirty rentals of a model are counted as thirty over five pages; no page holds a record of another model or shop')

    # The rental of the checkout names the booked resource and its window, not the reservation that holds it.
    booked = next(row for row in mine if row['allocationId'])
    assert (booked['resourceKey'], booked['startsAt'], booked['dueAt']) == (f'{tools}-pool', now - 3 * day, now - day), booked
    assert shop.records('rentals', query=f'{tools}-pool')['total'] == 1

    # The page names the number of every order of the shop; a reference from outside has none.
    page = shop.records('rentals', order=orders[tools], limit=1)
    assert list(page['orderNumbers']) == [orders[tools]] and page['orderNumbers'][orders[tools]], page['orderNumbers']
    assert other.records('rentals')['orderNumbers'] == {}

    # A record whose order names no model belongs to the only active model that promises it, and to none when two do.
    unnamed = pages(shop, 'rentals', 30, model='unassigned')
    assert [row['orderId'] for row in unnamed] == [goods] and unnamed[0]['model'] is None, unnamed
    shop.activate(tools)
    assert shop.records('rentals', model=tools)['total'] == 31 and shop.records('rentals', model=tools)['includesUnassigned']
    assert shop.records('rentals', model='active')['total'] == 31, 'the active models leave the rentals of the others out'
    shop.activate(tools, boats)
    assert shop.records('rentals', model='active')['total'] == 34
    assert shop.records('rentals', model=tools)['total'] == 30 and not shop.records('rentals', model=tools)['includesUnassigned']

    # Filters narrow the page and the total alike; a filter the kind does not have is refused.
    assert shop.records('rentals', order=orders[boats])['total'] == 3
    assert shop.records('rentals', state='reserved', limit=2)['total'] == 34 and shop.records('rentals', state='closed')['total'] == 0
    assert shop.records('rentals', query=orders[boats][:8].upper())['total'] == 3
    due = pages(shop, 'rentals', 30, model=tools, endsBefore=now + 5 * day - 60)
    assert len(due) == 5 and all(row['dueAt'] < now + 5 * day for row in due), [row['dueAt'] for row in due]
    for wrong in ({'state': 'returnd'}, {'limit': 0}, {'limit': 101}, {'modell': tools}):
        shop.records('rentals', expected=400, **wrong)
    shop.records('pools', expected=400, model=tools)
    shop.records('unknown', expected=400)
    verify_places(shop, tools, now)
    check('Model, state, order, text and due date narrow page and total alike; a mistyped filter is refused instead of ignored')

    # Reading rights show the records without a single step; the step itself refuses the same member.
    reader, clerk = shop.key('orders.read'), shop.key('orders.read', 'orders.write')
    row = next(row for row in mine if row['dueAt'] and row['depositMinor'])
    assert offered(row) == ['handover'], row
    for kind in ('rentals', 'pools', 'agreements', 'reservations'):
        seen = shop.records(kind, headers=reader)
        assert seen['total'] == shop.records(kind)['total'] > 0 and seen['create'] == [], seen
        assert all(element['actions'] == [] for element in seen['elements']), seen['elements'][0]
    shop.run(row['actions'][0], headers=reader, expected=403)
    shop.records('rentals', headers=shop.key('catalog.read'), expected=403)
    shop.records('splits', headers=clerk, expected=403)
    assert offered(shop.records('pools', headers=clerk)['elements'][0]) == ['reserve']
    check('A member with reading rights gets every record and no step; the step itself refuses that member too')

    # Whatever a list offers the server accepts, and whatever it leaves out the server refuses.
    def rental(name):
        return next(one for one in shop.records('rentals', query=name)['elements'] if one['id'] == name)
    lives = {'plain': ['handover', 'return_clean', 'close'], 'damaged': ['handover', 'claim_damage', 'close']}
    free = [one['id'] for one in mine if one['resourceKey'] == 'loan'][:len(lives)]
    for name, life in zip(free, lives.values()):
        for step in life:
            now_open = rental(name)
            for left_out in {'handover', 'return_clean', 'claim_damage', 'close'} - set(offered(now_open)):
                shop.post('/rentals/transition', {'id': name, 'action': left_out, 'revision': now_open['revision'], 'damageMinor': 1}, expected=409)
            offer = next(one for one in now_open['actions'] if one['id'] == step)
            values = {field['name']: field['max'] for field in offer['fields']}
            assert all(field['max'] == 5000 and field['currency'] == 'EUR' for field in offer['fields']), offer
            shop.run(offer, values)
            shop.run(offer, values, expected=409)
        assert rental(name)['state'] == 'closed' and rental(name)['actions'] == []
    assert rental(free[1])['depositCapturedMinor'] == 5000
    check('Every offered rental step runs once with the revision of its record, and every step left out is refused')

    verify_order_steps(shop, goods, check)
    verify_access_and_usage(shop, orders[tools], tools, now)
    verify_payouts(shop, sql, orders[tools], tools, clerk, check)
    verify_duties(shop, orders[boats], reader, check)
    verify_agents(shop, tools, reader, check)
    verify_additions(shop, orders[tools], now, check)
    verify_found_and_held(Shop(req, f'records-found-{tag}'), now, check)
    verify_retail(shop, tools, goods, check)
    verify_times(shop, orders[tools], now, check)
    money = Shop(req, f'records-money-{tag}')
    connect_payout_provider(sql, money.id)
    money.activate('marketplace')
    verify_refunded_payouts(money, check)
    verify_division(money, check)
    verify_own_share(money, check)
    partner_debts.verify(money, other, sql, divide, check)
    verify_metered(money, check)


def verify_order_steps(shop, order, check):
    """The order names the steps this member may run on it, and a step it left out is refused."""
    def workflow(*permissions):
        headers = shop.key(*permissions) if permissions else shop.owner
        return headers, shop.req(f'/api/merchant/orders/{order}', headers=headers)
    seen = {name: workflow(*permissions) for name, permissions in {
        'owner': (), 'reader': ('orders.read', 'customers.pii'),
        'clerk': ('orders.read', 'orders.write', 'customers.pii'),
    }.items()}
    steps = {name: {(step['kind'], step['state']) for step in answer['workflow']['actions']} for name, (_, answer) in seen.items()}
    assert steps['owner'] and steps['reader'] == set() and steps['clerk'] <= steps['owner'], steps
    headers, answer = seen['reader']
    assert all('confirm' not in duty for duty in answer['workflow'].get('openObligations', [])), answer['workflow']
    kind, state = sorted(steps['owner'])[0]
    shop.req(f'/api/merchant/orders/{order}/transition', {'revision': answer['revision'], 'kind': kind, 'state': state, 'requestKey': 'reader-step'}, headers=headers, expected=403)
    assert shop.req(f'/api/merchant/orders/{order}', headers=shop.owner)['revision'] == answer['revision']
    check('The order detail offers a member with reading rights no step, and the step itself refuses them')


def verify_places(shop, model, now):
    """A page goes on where the one before ended, in the order it was asked for; a cursor of nothing or of another list is refused."""
    newest = shop.records('rentals', limit=5)
    for kind in ('rentals', 'entitlements', 'reservations', 'pools', 'usage', 'splits', 'agreements'):
        for unknown in ('nothing', newest['nextCursor'] if kind == 'pools' else 'name:', 'created.desc:x:y'):
            refused = shop.records(kind, expected=400, after=unknown)
            assert refused['errors'][0]['detail'].startswith('Unknown page'), (kind, unknown, refused)
    shop.records('rentals', expected=400, after=newest['nextCursor'], sort='end')
    unit = shop.req(f'{COMMERCE}/usage/units?after=kWh', headers=shop.owner, expected=400)
    assert unit['errors'][0]['detail'].startswith('Unknown page'), unit
    # Ordered by the agreed end; a rental without one comes last in both directions.
    for direction in ('asc', 'desc'):
        rows = pages(shop, 'rentals', 7, model=model, sort='end', direction=direction)
        ends = [row['dueAt'] for row in rows]
        known = [end for end in ends if end is not None]
        assert len({row['id'] for row in rows}) == 30 and ends[:len(known)] == sorted(known, reverse=direction == 'desc'), ends
    ends = [row['dueAt'] for row in pages(shop, 'rentals', 7, sort='end', direction='asc')]
    assert ends[-1] is None and ends[0] == now - 86400, ends
    oldest = [row['createdAt'] for row in pages(shop, 'rentals', 7, sort='created', direction='asc')]
    assert oldest == sorted(oldest), oldest
    # A day in words is the day of the reader.
    listed = pages(shop, 'rentals', 30, model=model)
    for due, within in (('overdue', lambda end: end < time.time()), ('week', lambda end: now - 86400 < end < now + 7 * 86400)):
        rows = pages(shop, 'rentals', 30, model=model, due=due, zone='Europe/Berlin')
        assert rows and all(within(row['dueAt']) for row in rows) and len(rows) < len(listed), (due, len(rows))
    for wrong in ({'due': 'someday'}, {'due': 'today', 'zone': 'Mars/Olympus'}, {'due': 'today', 'endsBefore': now}, {'sort': 'price'},
                  {'risk': 'boring'}, {'direction': 'up'}):
        shop.records('rentals', expected=400, **wrong)
    shop.records('splits', expected=400, due='today')


def verify_found_and_held(shop, now, check):
    """The lists find a record by the number of its order and, for who may read it, by its buyer; a time in a cart is held and not booked."""
    day = 86400
    shop.post('/capacity/pools', {'resourceKey': 'bench', 'totalCapacity': 9, 'unit': 'place'})
    parts = [published_sale.part(published_sale.LOAN, shop.product('Bench hire', others={'de': 'Werkbank zur Miete'}), 'bench'),
             published_sale.part(published_sale.ACCESS, shop.product('Course videos', others={'de': 'Kursvideos'}))]
    sold = published_sale.publish(shop.call, shop.owner, 'course', parts)
    term = (now + 3 * day, now + 4 * day)
    first, second = (shop.order(lambda buyer: published_sale.cart_lines(shop.call, buyer, shop.id, sold, term), f'found-order-{number}') for number in range(2))
    numbers = shop.records('rentals')['orderNumbers']
    blind = shop.key('orders.read')
    for kind in ('rentals', 'reservations', 'entitlements', 'agreements'):
        found = shop.records(kind, query=numbers[first].lower())
        assert found['total'] == 1 and [row['orderId'] for row in found['elements']] == [first], (kind, numbers, found)
        assert shop.records(kind, query=numbers[first], headers=blind)['total'] == 1, kind
        assert shop.records(kind, query='record%20buy')['total'] == 2, kind
        assert shop.records(kind, query='record%20buy', headers=blind)['total'] == 0, 'Without the right to read customers nobody finds out who bought'
        assert shop.records(kind, query='nobody-is-called-this')['total'] == 0
    check('Every list finds a record by the number of its order, and by its buyer only for members who may read customers')

    def right(locale, headers=None):
        [row] = shop.records('entitlements', headers={**(headers or shop.owner), 'x-commerce-locale': locale}, order=first)['elements']
        return row.get('title'), row.get('holderName')
    assert right('en-GB') == ('Course videos', 'Record Buyer') and right('de-DE') == ('Kursvideos', 'Record Buyer'), right('de-DE')
    assert right('en-GB', blind) == ('Course videos', None), right('en-GB', blind)
    check('An access right names the product it was bought with and its holder, the holder only for members who may read customers')

    visitor = shop.visitor()
    later = {'startsAt': now + 9 * day, 'endsAt': now + 10 * day}
    held = shop.req('/store-api/commerce/capacity/reserve', {'resourceKey': 'bench', 'quantity': 1, **later}, headers=visitor)['id']
    [row] = shop.records('reservations', query=held)['elements']
    assert (row['state'], row['orderId']) == ('tentative', None) and 23 * 3600 < row['heldUntil'] - time.time() <= day + 60, row
    states = {state: [one['id'] for one in shop.records('reservations', state=state)['elements']] for state in ('tentative', 'committed', 'released')}
    assert states['tentative'] == [held] and len(states['committed']) == 2 and states['released'] == [], states
    assert {state: shop.records('reservations', state=state, sort='start')['total'] for state in states} == {'tentative': 1, 'committed': 2, 'released': 0}
    assert all('heldUntil' not in one for one in shop.records('reservations', state='committed')['elements'])
    shop.req('/store-api/commerce/capacity/release', {'id': held}, headers=visitor)
    [row] = shop.records('reservations', query=held)['elements']
    assert row['state'] == 'released' and 'heldUntil' not in row, row
    check('A time a cart holds is listed as held until the moment it ends, and as booked once it is ordered')


def verify_retail(shop, model, goods, check):
    """Retail is no model of its own until the shop has it active; then its records are in its list alone."""
    chosen = [one['id'] for one in shop.req('/api/merchant/commerce', headers=shop.owner)['data']['activeBusinessModels']]
    shop.activate(model)
    assert goods in {row['orderId'] for row in pages(shop, 'rentals', 30, model=model)}
    shop.activate('dtc-retail', model)
    retail = pages(shop, 'rentals', 30, model='dtc-retail')
    assert {row['orderId'] for row in retail} == {goods} and {row['model']['id'] for row in retail} == {'dtc-retail'}, retail
    assert goods not in {row['orderId'] for row in pages(shop, 'rentals', 30, model=model)}
    assert goods not in {row['orderId'] for row in pages(shop, 'rentals', 30, model='unassigned')}
    assert goods in {row['orderId'] for row in pages(shop, 'rentals', 30, model='active')}
    shop.activate(*chosen)
    check('With retail as an active model of its own, no record of a goods order is in the list of another model')


def verify_times(shop, order, now, check):
    """The agreed time of an access right and of a rental counts for the step itself, not only for what a list offers."""
    day = 86400

    def access(name):
        return shop.records('entitlements', query=name)['elements'][0]
    for name, term in (('over', {'validUntil': now - day}), ('ahead', {'validFrom': now + day})):
        shop.post('/entitlements', {'id': name, 'orderId': order, 'subjectId': 'hall', 'holderId': 'holder', 'paid': True, **term})
        assert 'redeem' not in offered(access(name)), access(name)
        shop.post('/entitlements/transition', {'id': name, 'action': 'redeem', 'revision': access(name)['revision']}, expected=409)
        assert access(name)['usedCount'] == 0
    check('An access right is used only within its agreed time')

    # One machine: a rental the merchant adds for a time takes the machine for it, as an order in the shop does.
    machine = f'single-{uuid.uuid4().hex[:6]}'
    shop.post('/capacity/pools', {'resourceKey': machine, 'totalCapacity': 1, 'unit': 'device'})
    term = {'startsAt': now + 40 * day, 'endsAt': now + 41 * day}

    def add():
        return next(one for one in shop.owed(order)[0]['create'] if one['id'] == 'createRental')
    values = {'resourceKey': machine, 'depositMinor': 0, **term}
    offer = add()
    shop.run(offer, values)
    repeated = shop.run(offer, values, expected=409)
    assert repeated['errors'][0]['detail'] == 'This rental is already recorded', repeated
    window = shop.records('reservations', query=machine)
    assert window['total'] == 1 and window['elements'][0]['orderId'] == order, window
    refused = shop.run(add(), values, expected=409)
    assert refused['errors'][0]['detail'] == 'Insufficient capacity for requested time window', refused
    visitor = shop.visitor()
    # The window belongs to the rental: given back on its own it would be booked twice.
    assert window['elements'][0]['actions'] == [], window
    held = shop.post('/capacity/release', {'id': window['elements'][0]['id']}, expected=409)
    assert held['errors'][0]['detail'].startswith(f'Order {order} holds this window'), held
    assert shop.records('reservations', query=machine)['elements'][0]['state'] == 'committed'
    shop.req('/store-api/commerce/capacity/reserve', {'resourceKey': machine, 'quantity': 1, **term}, headers=visitor, expected=409)
    assert shop.records('rentals', query=machine)['total'] == 1, 'a refused rental leaves no record'

    # Without a deposit the member still says that the machine came back damaged.
    def rental():
        return shop.records('rentals', query=machine)['elements'][0]
    for step in ('handover', 'claim_damage', 'close'):
        offer = next(one for one in rental()['actions'] if one['id'] == step)
        assert offer['fields'] == [], offer
        shop.run(offer)
    assert rental()['state'] == 'closed' and rental()['depositCapturedMinor'] == 0
    shop.req('/store-api/commerce/capacity/reserve', {'resourceKey': machine, 'quantity': 1, **term}, headers=visitor)
    check('A rental added for a time takes its place in the pool and gives it back; damage is recorded with or without a deposit')


def divide(shop, order, parts, expected=200, own=()):
    """`parts` are (partner, amount); one partner can have several. `own` names what the shop keeps."""
    shares = [{'partyId': party, 'role': 'platform' if party in own else 'executor', 'obligationId': f'{party}-{at}', 'shareMinor': minor}
              for at, (party, minor) in enumerate(parts)]
    return shop.post('/splits', {'orderId': order, 'split': {
        'currency': 'EUR', 'currencyScale': 2, 'grossMinor': sum(minor for _, minor in parts), 'shares': shares}}, expected=expected)


def verify_refunded_payouts(shop, check):
    """A partner gets what refunds left of the shares; the list, the figure and the ledger name the same amount."""
    def split(order):
        return shop.records('splits', order=order)['elements'][0]

    def refund(order, minor):
        return dict(shop.post('/splits/refund', {'orderId': order, 'refundMinor': minor, 'revision': split(order)['revision']})['parts'])

    def release(order, party):
        return shop.run(next(one for share in split(order)['shares'] if share['partyId'] == party for one in share['actions']))['releasedMinor']

    def waiting():
        due = shop.req('/api/merchant/reports/business', headers=shop.owner)['duePayouts']
        return due['shares'], sum(row['amountMinor'] for row in due['amounts'])

    def account(order, party):
        return shop.balances(order).get(f'acct:party:{party}:EUR', 0)
    assert waiting() == (0, 0)
    order = shop.shared()
    divide(shop, order, [('north', 7000), ('platform', 2000), ('south', 1000)])
    assert waiting() == (3, 10000)
    parts = refund(order, 3333)
    assert sum(parts.values()) == 3333 and waiting() == (3, 6667), parts
    assert release(order, 'north') == 7000 - parts['north'] and account(order, 'north') == 0, shop.balances(order)
    # A second refund after the first payout: the figure counts what the ledger still owes the others.
    refund(order, 1111)
    left = {party: -account(order, party) for party in ('platform', 'south')}
    assert waiting() == (2, sum(left.values())), (waiting(), left)
    listed = {share['partyId']: share['shareMinor'] - share['refundedMinor'] for share in split(order)['shares'] if not share['released']}
    assert listed == left, (listed, left)
    assert {party: release(order, party) for party in left} == left
    # The first partner was paid before the second refund and owes its part of it.
    owed = {share['partyId']: share.get('owedBackMinor') for share in split(order)['shares']}
    assert owed == {'north': account(order, 'north'), 'platform': None, 'south': None} and owed['north'] > 0, (owed, shop.balances(order))
    assert waiting() == (0, 0) and split(order)['state'] == 'to_recover', split(order)
    assert account(order, 'platform') == account(order, 'south') == 0

    # An account collects a partner's shares of all orders, so every order here has its own partners.
    # Refunded in full, nothing waits: no step is offered and none is accepted.
    order = shop.shared()
    divide(shop, order, [('east', 7000), ('platform', 3000)])
    refund(order, 10000)
    row = split(order)
    assert row['state'] == 'refunded' and offered(row) == [] and all(offered(share) == [] for share in row['shares']), row
    assert waiting() == (0, 0) and shop.records('splits', state='open')['total'] == 0
    shop.post('/splits/release', {'orderId': order, 'partyId': 'east', 'revision': row['revision']}, expected=409)
    assert account(order, 'east') == 0
    check('A payout is what refunds left of a share; list, dashboard figure and ledger name the same amount')

    # Two shares of one partner are one payout.
    order = shop.shared()
    divide(shop, order, [('west', 6000), ('platform', 3000), ('west', 1000)])
    assert [offered(share) for share in split(order)['shares']] == [['release'], ['release'], []], split(order)
    assert release(order, 'west') == 7000 and account(order, 'west') == 0
    assert waiting() == (1, 3000) and [share['released'] for share in split(order)['shares']] == [True, False, True]
    assert release(order, 'platform') == 3000
    check('A partner with several shares of an order gets all of them with one payout')


def verify_division(shop, check):
    """An order is divided once, and its payout obligation ends with the payouts."""
    clerk = shop.key('orders.read', 'orders.write')
    order = shop.shared()
    first = divide(shop, order, [('north', 1500), ('platform', 1000)])
    assert divide(shop, order, [('north', 1500), ('platform', 1000)])['revision'] == first['revision'], 'the same split again changes nothing'
    outside = f'outside-{order[:6]}'
    partners = published_sale.shared_part(shop.product('Outside goods'), shop.product('Outside share'))
    shop.cover(outside, published_sale.publish(shop.call, shop.owner, f'partners-{order[:6]}', [partners]))
    for reference in (order, outside):
        divide(shop, reference, [('north', 1500), ('platform', 1000)])
        for other in ([('south', 1500), ('platform', 1000)], [('north', 1400), ('platform', 1100)], [('north', 2500)]):
            refused = divide(shop, reference, other, expected=409)
            assert refused['errors'][0]['detail'] == 'This order is already divided differently', refused
    check('An order is divided once: the same split again changes nothing, another one is refused')

    def settle(headers, expected, step='settlement_1_pay_out'):
        revision = shop.req(f'/api/merchant/commerce/agreements/{order}', headers=shop.owner)['revision']
        return shop.post('/agreements/settle', {'agreementId': order, 'revision': revision, 'obligation': step}, headers=headers, expected=expected)
    assert {one['subject'] for one in shop.owed(order)[1]['settlement_1_pay_out']['actions']} == {'north', 'platform'}
    assert shop.owed(order, clerk)[1]['settlement_1_pay_out']['actions'] == []
    for headers in (clerk, shop.owner):
        settle(headers, 409)
    shop.post('/eis/setup', {
        'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True},
                       {'id': 'stranger', 'partyRef': 'stranger', 'displayKind': 'buyer', 'active': True}],
        'mandates': [{'id': 'm-op', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True},
                     {'id': 'm-stranger', 'principalId': 'stranger', 'role': 'buyer', 'allowedActions': ['submit_attestation'], 'active': True}]})
    known = shop.req(f'/api/merchant/orders/{order}/projection', headers=shop.owner)
    payout = next(id for id, one in known['obligations'] if one['nodeKey'] == 'settlement_1_pay_out')

    def attest(key, expected, area='/api/merchant', agreement=known['agreement']['id'], **who):
        return shop.req(area + '/commerce/eis/execute', {'verb': 'submit_attestation', **who, 'args': {
            'agreementId': agreement, 'obligationId': payout, 'attestationType': 'paid', 'proofDigest': 'a' * 64,
        }}, headers={**shop.owner, 'Idempotency-Key': key + order}, expected=expected)
    assert attest('early-', 409)['errors'][0]['detail'] == 'The shares of this order are not paid out yet'
    # A buyer learns nothing about the shares of an order that is not theirs.
    for key, agreement in (('other-', known['agreement']['id']), ('none-', 'no-such-agreement')):
        attest(key, 404, area='/store-api', agreement=agreement, principalId='stranger')
    assert shop.owed(order)[1]['settlement_1_pay_out']['state'] == 'ready'
    row = shop.records('splits', order=order)['elements'][0]
    shop.post('/splits/refund', {'orderId': order, 'refundMinor': 2500, 'revision': row['revision']})
    shop.run(next(one for one in shop.owed(order)[1]['settlement_1_pay_out']['actions'] if one['id'] == 'settle'))
    assert shop.owed(order)[1]['settlement_1_pay_out']['state'] == 'satisfied'
    # A business that divides nothing here keeps the obligation by hand; the panel offers to record the split.
    order = shop.shared()
    assert shop.owed(order)[1]['settlement_1_pay_out']['actions'] == []
    for step in ('settlement_1_split', 'settlement_1_pay_out'):
        settle(shop.owner, 200, step)
    assert shop.owed(order)[1]['settlement_1_pay_out']['state'] == 'satisfied'
    check('Nobody states a payout while a recorded share waits; without a split the obligation is kept by hand')


def verify_own_share(shop, check):
    """What the shop keeps of a split is paid out to nobody, and a refund after a payout names what the partner owes back."""
    def split(order):
        return shop.records('splits', order=order)['elements'][0]

    def states(order):
        row = split(order)
        return row['state'], [(share['state'], share['released'], share.get('owedBackMinor')) for share in row['shares']]

    def found(state):
        return {row['orderId'] for row in shop.records('splits', state=state, limit=100)['elements']}

    def pay_out(order, party, expected=200):
        return shop.post('/splits/release', {'orderId': order, 'partyId': party, 'revision': split(order)['revision']}, expected=expected)

    def refund(order, minor):
        shop.post('/splits/refund', {'orderId': order, 'refundMinor': minor, 'revision': split(order)['revision']})

    def owes(order, partner):
        return shop.balances(order).get(f'acct:party:{partner}:EUR', 0)
    order, partner = shop.shared(), f'mill-{uuid.uuid4().hex[:6]}'
    divide(shop, order, [(partner, 8000), ('hall', 2000)], own=('hall',))
    row = split(order)
    assert row['state'] == 'open' and [offered(share) for share in row['shares']] == [['release'], []], row
    assert [one['subject'] for one in shop.owed(order)[1]['settlement_1_pay_out']['actions']] == [partner], shop.owed(order)
    refused = pay_out(order, 'hall', expected=409)
    assert refused['errors'][0]['detail'] == 'This share stays with the shop; there is nothing to pay out', refused
    assert states(order) == ('open', [('open', False, None), ('own', False, None)]), states(order)
    assert pay_out(order, partner)['releasedMinor'] == 8000
    # The partner is paid, so the promise to pay partners is kept; the shop has no step left to take for itself.
    assert states(order) == ('released', [('released', True, None), ('own', False, None)]), states(order)
    assert shop.owed(order)[1]['settlement_1_pay_out']['state'] == 'satisfied', shop.owed(order)
    check('The share the shop keeps is neither offered nor paid out, and the split is settled once its partners are paid')

    # A refund takes from the share that was paid out: the partner owes it back, and the ledger names the same amount.
    refund(order, 2500)
    assert states(order) == ('to_recover', [('to_recover', True, 2000), ('own', False, None)]), states(order)
    refund(order, 7500)
    assert states(order) == ('to_recover', [('to_recover', True, 8000), ('own', False, None)]) and owes(order, partner) == 8000, (states(order), shop.balances(order))
    assert order in found('to_recover') and order not in found('released') | found('refunded') | found('open')
    # Refunded before the payout, the same split owes nobody anything; paid between two refunds, only the second one comes back.
    order, partner = shop.shared(), f'mill-{uuid.uuid4().hex[:6]}'
    divide(shop, order, [(partner, 8000), ('hall', 2000)], own=('hall',))
    refund(order, 10000)
    assert states(order) == ('refunded', [('refunded', False, None), ('own', False, None)]) and order in found('refunded'), states(order)
    order, partner = shop.shared(), f'mill-{uuid.uuid4().hex[:6]}'
    divide(shop, order, [(partner, 8000), ('hall', 2000)], own=('hall',))
    refund(order, 5000)
    assert pay_out(order, partner)['releasedMinor'] == 4000
    refund(order, 5000)
    assert states(order) == ('to_recover', [('to_recover', True, 4000), ('own', False, None)]) and owes(order, partner) == 4000, (states(order), shop.balances(order))
    check('A split refunded after its payout says that it was paid out and what has to come back, the amount the ledger names')


def verify_metered(shop, check):
    """A period is billed with the tariff of its agreement: the step asks for no price, and usage no agreement prices offers no bill."""
    usage_agreement(shop.call, shop.owner, 'meter-1', {'unit': 'kWh', 'baseMinor': 100, 'includedUnits': 10, 'minorPerUnit': 2})
    loose = shop.metered()
    for subscription in ('meter-1', loose):
        shop.post('/metering/record', {'subscriptionId': subscription, 'externalEventId': 'one', 'source': 'gateway', 'meterUnit': 'kWh', 'quantity': 50, 'periodKey': '2026-11'})

    def period(subscription, **filters):
        return next(row for row in shop.records('usage', **filters)['elements'] if row['subscriptionId'] == subscription)
    unpriced, priced = period(loose), period('meter-1')
    assert (unpriced['priced'], offered(unpriced)) == (False, ['read']), unpriced
    assert (priced['priced'], offered(priced)) == (True, ['read', 'rate']), priced
    assert [one['id'] for one in shop.owed(loose)[1]['usage_1_meter']['actions']] == ['read']
    shop.post('/metering/rate', {'subscriptionId': loose, 'periodKey': '2026-11'}, expected=409)
    bill = priced['actions'][1]
    assert bill['fields'] == [] and bill['arguments'] == {'subscriptionId': 'meter-1', 'periodKey': '2026-11'}, bill
    assert shop.records('usage', state='rated')['total'] == 0
    shop.run(bill)
    rated = shop.records('usage', state='rated')
    assert rated['total'] == 1 and rated['elements'][0]['totalMinor'] == 180 and offered(rated['elements'][0]) == ['pay'], rated
    seen = shop.records('usage', headers=shop.key('orders.read'))
    assert seen['withheld'] == ['amounts'] and all(row['totalMinor'] is row['paidMinor'] is None and row['actions'] == [] for row in seen['elements']), seen
    check('A metered period is billed with the agreed tariff from its list, which then takes its payment; without a tariff the list says so and offers no bill')
    verify_meters(shop, check)


def verify_meters(shop, check):
    """One subscription with power and water: each source and unit counts for itself, and the bill has a line for each tariff."""
    publish_tariff(shop.call, shop.owner, 'water-plan', {'unit': 'm3', 'baseMinor': 300, 'includedUnits': 0, 'minorPerUnit': 40})
    both = publish_tariff(shop.call, shop.owner, 'house-plan', {'unit': 'kWh', 'baseMinor': 100, 'includedUnits': 10, 'minorPerUnit': 2},
                          others=[{'id': 'water-plan', 'version': '1.0.0'}])
    bind(shop.call, shop.owner, 'house', 'house-plan', both)

    def read(event, source, unit, units, expected=200):
        return shop.post('/metering/record', {'subscriptionId': 'house', 'externalEventId': event, 'source': source,
                                              'meterUnit': unit, 'quantity': units, 'periodKey': '2026-10'}, expected=expected)
    assert read('p1', 'power', 'kWh', 50)['periodTotalUnits'] == 50
    assert read('w1', 'water', 'm3', 7)['periodTotalUnits'] == 7
    assert read('p2', 'garage', 'kWh', 20)['periodTotalUnits'] == 20
    refused = read('g1', 'gas', 'l', 5, expected=409)
    assert refused['errors'][0]['detail'] == "the agreement has no tariff for the unit 'l'", refused

    def period():
        return shop.records('usage', query='house')['elements'][0]
    row = period()
    assert row['meters'] == [{'unit': 'kWh', 'units': 20, 'source': 'garage'}, {'unit': 'kWh', 'units': 50, 'source': 'power'},
                             {'unit': 'm3', 'units': 7, 'source': 'water'}], row['meters']
    assert row['meterUnit'] is None and row['source'] is None, row
    assert [(offer['id'], offer.get('subject')) for offer in row['actions']] == [
        ('read', 'kWh · garage'), ('read', 'kWh · power'), ('read', 'm3 · water'), ('rate', None)], row['actions']
    shop.run(row['actions'][2], {'quantity': 3})
    units = shop.req(f'{COMMERCE}/usage/units', headers=shop.owner)
    counted = {one['meterUnit']: one['units'] for one in units['elements']}
    assert units['nextCursor'] is None and counted.get('m3', 0) in (0, 10), units
    bill = shop.run(period()['actions'][3])
    assert [(line['unit'], line['units'], line['totalMinor']) for line in bill['positions']] == [('kWh', 70, 220), ('m3', 10, 700)], bill
    assert 'rated' not in bill and bill['kernelTotalMinor'] == 920, bill
    billed = period()
    assert billed['totalMinor'] == 920 and [line['totalMinor'] for line in billed['positions']] == [220, 700], billed
    assert read('p3', 'power', 'kWh', 1, expected=409)['errors'][0]['detail'] == 'This period is closed and billed; it takes no more readings'
    seen = shop.records('usage', headers=shop.key('orders.read'), query='house')['elements'][0]
    assert seen['positions'] is None and seen['meters'] == billed['meters'], seen
    check('Several sources and units of one period count separately and are billed by their tariff lines; a unit without a line is refused')


def verify_access_and_usage(shop, order, model, now):
    """Access rights and metered periods in their lists, from the first step to the last."""
    def access(name):
        return shop.records('entitlements', query=name)['elements'][0]
    shop.post('/entitlements', {'id': 'pass', 'orderId': order, 'subjectId': 'manual', 'holderId': 'holder', 'paid': False, 'maxUses': 1})
    assert offered(access('pass')) == ['activate', 'renew', 'revoke'] and access('pass')['model']['id'] == model
    shop.run(access('pass')['actions'][0])
    assert offered(access('pass')) == ['redeem', 'renew', 'suspend', 'revoke']
    shop.run(access('pass')['actions'][0])
    assert offered(access('pass')) == ['renew', 'suspend', 'revoke'], 'the only use is taken'
    renew = access('pass')['actions'][0]
    shop.run(renew, {'newValidUntil': now - 1})
    assert access('pass')['state'] == 'expired' and offered(access('pass')) == ['renew', 'revoke']
    assert shop.records('entitlements', state='active')['total'] == 0 and shop.records('entitlements', state='expired')['total'] == 1
    shop.run(access('pass')['actions'][0], {'newValidUntil': now + 3600})
    assert access('pass')['state'] == 'active'

    for n, units in enumerate((40, 2)):
        shop.post('/metering/record', {'subscriptionId': order, 'externalEventId': f'read-{n}', 'source': 'gateway', 'meterUnit': 'kWh', 'quantity': units, 'periodKey': '2026-11'})
    reading = {'unit': 'kWh', 'minorPerUnit': 2}
    usage_agreement(shop.call, shop.owner, 'loose', reading)
    shop.post('/metering/record', {'subscriptionId': 'loose', 'externalEventId': 'read', 'source': 'gateway', 'meterUnit': 'kWh', 'quantity': 7, 'periodKey': '2026-12'})
    listed = pages(shop, 'usage', 1)
    assert [(row['periodKey'], row['subscriptionId'], row['totalUnits']) for row in listed] == [('2026-12', 'loose', 7), ('2026-11', order, 42)], listed
    assert shop.records('usage', model=model)['total'] == 1 == shop.records('usage', order=order)['total']
    period = shop.records('usage', order=order)['elements'][0]
    assert offered(period) == ['read'] and period['state'] == 'open' and not period['priced'], period
    for _ in range(2):
        shop.run(period['actions'][0], {'quantity': 8})
    assert shop.records('usage', order=order)['elements'][0]['totalUnits'] == 50, 'one offered reading counts once'


def verify_payouts(shop, sql, order, model, clerk, check):
    """Only a provider the server finds releases a share."""
    parties = {'seller': 7000, 'platform': 2000, 'installer': 1000}
    shares = [{'partyId': party, 'role': 'executor', 'obligationId': party, 'shareMinor': minor, 'providerVerified': True} for party, minor in parties.items()]
    split = shop.post('/splits', {'orderId': order, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 10000, 'shares': shares}})
    assert [share['providerVerified'] for share in split['shares']] == [False] * 3, split

    # The dashboard counts a payout for the active model of its order, whichever active model promises payouts.
    chosen = shop.req('/api/merchant/commerce', headers=shop.owner)['data']['activeBusinessModels']
    for active, here in ((['marketplace', model], 3), (['marketplace'], 0)):
        shop.activate(*active)
        due = shop.req('/api/merchant/reports/business', headers=shop.owner)['duePayouts']
        assert (due['shares'], due['elsewhere']) == (here, 3 - here), (active, due)
        assert shop.records('splits', model='active', state='open')['total'] == here // 3
    shop.activate(*(one['id'] for one in chosen))

    def listed():
        page = shop.records('splits', state='open')
        row = page['elements'][0]
        return page['payoutProvider'], row, {share['partyId']: offered(share) for share in row['shares']}

    def release(party, revision, expected=200, headers=None):
        return shop.post('/splits/release', {'orderId': order, 'partyId': party, 'revision': revision}, headers=headers, expected=expected)
    for connect in (None, {'ready': False}, {'pays_out': False}, {'pays_out': None}):
        if connect:
            connect_payout_provider(sql, shop.id, **connect)
        assert listed()[0] is False and listed()[2] == dict.fromkeys(parties, []), listed()
        refused = release('seller', split['revision'], expected=409)
        assert 'no verified payout provider' in refused['errors'][0]['detail'], refused
    connect_payout_provider(sql, shop.id)
    sql(shop.id, "UPDATE app_packages SET active=false WHERE tenant=:'shop' AND id='payout_fixture';")
    release('seller', split['revision'], expected=409)
    connect_payout_provider(sql, shop.id)
    provider, row, steps = listed()
    assert provider and steps == dict.fromkeys(parties, ['release']) and offered(row) == ['refund'], (provider, steps)
    release('seller', row['revision'], expected=403, headers=clerk)
    # Two members press the same button: the share is paid once.
    offer = row['shares'][0]['actions'][0]

    def press(_):
        try:
            return shop.run(offer)['releasedMinor']
        except AssertionError:
            return shop.run(offer, expected=409) and 0
    with ThreadPoolExecutor(max_workers=2) as pool:
        assert sorted(pool.map(press, range(2))) == [0, 7000]
    connect_payout_provider(sql, shop.id, ready=False)
    release('platform', row['revision'] + 1, expected=409)
    connect_payout_provider(sql, shop.id)
    for party in ('platform', 'installer'):
        shop.run(next(share for share in listed()[1]['shares'] if share['partyId'] == party)['actions'][0])
    done = shop.records('splits', state='released')
    assert done['total'] == 1 and shop.records('splits', state='open')['total'] == 0, done
    assert all(share['released'] and share['actions'] == [] for share in done['elements'][0]['shares']), done
    nodes = {node['nodeKey']: node['state'] for node in shop.req(f'{COMMERCE}/orders/{order}/obligations', headers=shop.owner)['obligations']}
    assert nodes.get('settlement_1_pay_out', 'satisfied') == 'satisfied', nodes
    check('A share is offered and paid once, only while the server finds a verified payout provider; the value a caller sends changes nothing')


def verify_duties(shop, order, reader, check):
    """What an order owes names state, party and next step, and ends when the offered steps are done."""
    path = f'{COMMERCE}/orders/{order}/obligations'

    def owed(headers=None):
        return shop.req(path, headers=headers or shop.owner)
    first = owed()
    assert first['agreed'] and first['orderId'] == order and first['open'] > 0, first
    assert first['open'] == sum(node['state'] in ('ready', 'pending') for node in first['obligations'])
    for node in first['obligations']:
        assert {node['debtor'], node['creditor']} == {'merchant', 'buyer'}, node
        assert bool(node['waitsFor']) == (node['state'] == 'pending'), node
        assert node['state'] == 'ready' or node['actions'] == [], node
    # The rental obligation is due when the rental starts, and after the handover when it has to be back.
    term = shop.records('rentals', order=order, query=order[:8].upper())['elements']
    window = next(row for row in term if row['allocationId'])
    duty = next(node for node in first['obligations'] if node['record'] and node['record']['id'] == window['id'])
    assert duty['dueAt'] == window['startsAt'], (duty, window)
    assert (duty['record']['name'], duty['record']['state']) == (window['resourceKey'], 'reserved'), duty
    seen = owed(reader)
    assert [node['state'] for node in seen['obligations']] == [node['state'] for node in first['obligations']]
    assert seen['create'] == [] and all(node['actions'] == [] for node in seen['obligations']), seen
    for _ in range(40):
        duty = next((node for node in owed()['obligations'] if node['actions']), None)
        if duty is None:
            break
        assert duty['record']['kind'] == 'rentals' and duty['record']['id'], duty
        order_of_steps = ['handover', 'return_clean', 'close']
        offer = min((one for one in duty['actions'] if one['id'] in order_of_steps), key=lambda one: order_of_steps.index(one['id']))
        shop.run(offer)
        if offer['id'] == 'handover' and duty['record']['id'] == window['id']:
            assert next(node for node in owed()['obligations'] if node['nodeKey'] == duty['nodeKey'])['dueAt'] == window['dueAt']
    last = owed()
    assert shop.records('rentals', order=order, state='closed')['total'] == 3
    left = {node['type'] for node in last['obligations'] if node['state'] in ('ready', 'pending')}
    assert not any('rental' in kind or 'loan' in kind for kind in left), left
    shop.req(f'{COMMERCE}/orders/no-such-order/obligations', headers=shop.owner, expected=404)
    shop.req(path, headers=shop.key('catalog.read'), expected=403)
    shop.req(path, headers=shop.public, expected=401)
    check('An order names what it still owes with state, party and next step; the offered steps end every rental obligation')


def verify_additions(shop, order, now, check):
    """An offered addition names its record: pressed twice, or sent again after a lost answer, it adds one."""
    def total(kind):
        return shop.records(kind)['total']
    pool = shop.records('pools')['elements'][0]
    window = next(one for one in pool['actions'] if one['id'] == 'reserve')
    before = total('reservations')
    terms = {'startsAt': now + 900 * 86400, 'endsAt': now + 901 * 86400, 'quantity': 1}
    booked = shop.run(window, terms)
    shop.run(window, terms, expected=409)
    assert total('reservations') == before + 1
    free = next(one for one in shop.records('reservations', query=booked['id'])['elements'] if one['id'] == booked['id'])
    assert offered(free) == ['free'] and free['state'] == 'committed', free
    shop.run(free['actions'][0])
    owed = shop.req(f'{COMMERCE}/orders/{order}/obligations', headers=shop.owner)
    rental = next((one for one in owed['create'] if one['id'] == 'createRental'), None)
    assert rental, owed
    before = total('rentals')
    shop.run(rental, {'resourceKey': pool['resourceKey'], 'depositMinor': 0})
    shop.run(rental, {'resourceKey': pool['resourceKey'], 'depositMinor': 0}, expected=409)
    assert total('rentals') == before + 1
    check('An offered booking or rental sent twice is recorded once')


def verify_agents(shop, model, reader, check):
    """Agents read the same page through the operation."""
    def call(headers, arguments):
        body = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': 'commerce.records.list', 'arguments': arguments}}
        return shop.req('/mcp', body, headers=headers)['result']
    answer = call(shop.owner, {'kind': 'rentals', 'model': model, 'limit': 5})
    assert not answer.get('isError'), answer
    page = answer['structuredContent']
    assert page['total'] == 30 and len(page['elements']) == 5 and page['nextCursor'], page
    assert all(row['actions'] == [] for row in call(reader, {'kind': 'rentals'})['structuredContent']['elements'])
    assert call(reader, {'kind': 'splits'}).get('isError'), 'splits need the payment right'
    assert call(shop.owner, {'kind': 'rentals', 'state': 'gone'}).get('isError')
    check('The operation commerce.records.list answers agents with the same totals, steps and rights')
