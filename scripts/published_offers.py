#!/usr/bin/env python3
"""What a shop sells is what it published, and what is held is held in the kernel: over HTTP, with two server processes on one database.

The versions of an offer in Studio, API and MCP, the lines a cart may state, quotes and agreements of an earlier version,
the holds of a cart and their limits, the last piece and the last window under parallel orders, stock in the kernel's books,
the rule that records are written on agreements only, internal errors and the address the standalone kernel server accepts.
Synthetic data only.
"""
from concurrent.futures import ThreadPoolExecutor
import copy
import json
import os
import re
import socket
import subprocess
import time
import urllib.error
import urllib.request
import uuid

from testing import composed_cart, published_sale
from testing.composed_cart import ALONE, CART, contents, held
from testing.kernel_ledger import query
from testing.kernel_replay import differences, rebuild
from testing.published_sale import ACCESS, COMMERCE, GOODS, HOLDS, LOAN, SERVICE, SLOT, USAGE
from testing.runtime import ROOT, artifact_path, await_ready, serve, stop

SUFFIX = uuid.uuid4().hex[:10]
SHOP, OTHER = 'published-' + SUFFIX, 'published-other-' + SUFFIX
PASSWORD = 'Synthetic-published-2026!'
MANUAL, SIMULATED = 'bank-transfer', 'demo-card'
ROOM, TOKEN = 'studio-room', 'synthetic-kernel-access-token-' + SUFFIX
CHANGED = 'This offer has changed since it was put in the cart; take it out and add it again'
DIFFERS = 'This item differs from the published offer; take it out of the cart and add the offer again'
WITHDRAWN = 'This offer is no longer sold; take it out of the cart'
TIMED = 'This product is sold for a time; choose the time in its offer'
IN_OFFER = 'This product is not sold on its own; choose it in its offer'
RESERVED = 'The time is reserved for the quantity in the cart; take the offer out and reserve the time for another quantity'
UNCOVERED = 'Nothing covers this record yet: place the order or bind an agreement with this reference first'
INCOMPLETE = 'Some records of this shop have no agreement yet; take them over first'
FULL = 'Insufficient capacity for requested time window'
ORDERS_ONLY = 'Goods are taken and given back by orders only; place or cancel an order instead'
AH, OTHERS = {'x-tenant': SHOP}, {'x-tenant': OTHER}
ADDRESS = {'name': 'Fixture Buyer', 'firstName': 'Fixture', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
           'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}


def free_port():
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


# Both processes serve the same database; a caller names the one it asks.
SERVERS = [f'http://127.0.0.1:{free_port()}' for _ in range(2)]


def answer(path, body=None, headers=None, method=None, at=0):
    request = urllib.request.Request(SERVERS[at] + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read() or 'null')
    except urllib.error.HTTPError as error:
        with error:
            raw = error.read()
            try:
                return error.code, json.loads(raw or 'null')
            except json.JSONDecodeError:
                # A body of the wrong shape is refused before any route sees it, in plain text.
                return error.code, {'errors': [{'detail': raw.decode(errors='replace')}]}


def call(path, body=None, headers=None, expected=200, method=None, at=0):
    status, value = answer(path, body, headers, method, at)
    assert status == expected, (path, status, expected, value)
    return value


def refused(status, text, path, body, headers, method=None, at=0):
    value = call(path, body, headers, status, method, at)
    said = value['errors'][0]['detail']
    assert said == text if isinstance(text, str) else text(said), (path, said)


def tool(name, arguments):
    result = call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, AH, at=1)['result']
    assert not result.get('isError'), result
    return result['structuredContent']


def pdf_text(path):
    """The rows of a receipt as one text; its font knows the characters of Windows only and it is not compressed."""
    with urllib.request.urlopen(urllib.request.Request(SERVERS[0] + path, headers=AH), timeout=60) as response:
        rows = [row[1:-len(b') Tj T*')] for row in response.read().split(b'\n') if row.endswith(b') Tj T*')]
    return re.sub(r'\s+', ' ', re.sub(r'\\(.)', r'\1', b' '.join(rows).decode('cp1252')))


def sql(statement, **values):
    return query(statement, shop=SHOP, **values)


def passed(text):
    print('PASS', text, flush=True)


def product(label, stock=50, price=25.0, number=None, headers=AH, german=None, alone=None, digital=False):
    sku = str(uuid.uuid4())
    texts = {'en': label, **({'de': german} if german else {})}
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': number or 'PUB-' + sku[:8], 'options': {}, 'categoryIds': []},
        'commerce': {'price': price, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                     'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {**({} if alone is None else {'soldAlone': alone}), **({'digital': True} if digital else {})}, 'translations': {locale: {'name': name, 'description': name} for locale, name in texts.items()}}, headers)
    return sku


class Buyer:
    """One visitor with one cart, who may ask either process. Every buyer has an address of its own unless one is named."""
    known, email = 0, 'buyer@example.test'

    def __init__(self, at=0, address=None):
        Buyer.known += 1
        self.at, self.headers = at, {'x-tenant': SHOP, 'x-forwarded-for': address or f'8.8.{Buyer.known // 200}.{1 + Buyer.known % 200}'}
        self.cart = call('/store-api/checkout/cart', {'session': uuid.uuid4().hex}, self.headers, at=at)
        self.headers['sw-context-token'] = self.cart['token']

    def __call__(self, path, body=None, headers=None, expected=200, method=None, at=None):
        return call(path, body, headers or self.headers, expected, method, self.at if at is None else at)

    def hold(self, window, resource=ROOM, quantity=1, expected=200):
        return published_sale.hold(self, self.headers, resource, window, quantity, expected)

    def free(self, held):
        return self(HOLDS + 'release', {'id': held})['released']

    def put(self, *items):
        self.cart = self('/store-api/checkout/cart/line-item', {'items': list(items)})
        return self

    def ready(self, method=MANUAL):
        """Everything but the order itself."""
        chosen = {**self.cart['checkout'], 'paymentMethodId': method, 'customerEmail': self.email, 'address': ADDRESS, 'billingAddress': ADDRESS}
        self('/store-api/checkout/context', {'revision': self.cart['revision'], 'checkout': chosen}, method='PUT')
        return self

    def order(self, at=None):
        return answer('/store-api/checkout/order', {}, {**self.headers, 'Idempotency-Key': uuid.uuid4().hex}, at=self.at if at is None else at)

    def bought(self, method=MANUAL):
        status, order = self.ready(method).order()
        assert status == 200, order
        return order['id']


def goods(sku, quantity=1):
    return {'referencedId': sku, 'quantity': quantity}


class Customer(Buyer):
    """A buyer with an account, who reads the shop in one language and the own records afterwards."""

    def __init__(self, locale):
        super().__init__()
        self.language = {'x-tenant': SHOP, 'x-commerce-locale': locale}
        self.email = f'reader-{uuid.uuid4().hex[:8]}@example.test'
        login = call('/store-api/account/register', {'email': self.email, 'name': 'Fixture Reader', 'password': PASSWORD}, self.language)
        self.account = {**self.language, 'x-customer-token': login['customerToken']}
        self.cart = call('/store-api/checkout/cart', {'session': uuid.uuid4().hex}, self.account)
        self.headers = {**self.account, 'sw-context-token': self.cart['token']}

    def records(self, kind):
        return call('/store-api/account/commerce', headers=self.account)[kind]


def offers(at=0):
    return {offer['id']: offer for offer in call(COMMERCE + 'offers', headers=AH, at=at)['offers']}


def agreement(order):
    return json.loads(sql("""SELECT jsonb_build_object('id', a.id, 'state', a.state, 'lock', a.model_lock_id,
        'obligations', (SELECT count(*) FROM kernel_obligations o WHERE o.tenant=a.tenant AND o.agreement_id=a.id))
        FROM kernel_agreements a WHERE a.tenant=:'shop' AND a.idempotency_key='checkout:order:'||:'order';""", order=order))


def at_once(tasks):
    """Run every task at the same moment and return what each answered."""
    with ThreadPoolExecutor(len(tasks)) as pool:
        return [done.result() for done in [pool.submit(task) for task in tasks]]


def only_what_can_be_bought():
    """Customers read which offers they can buy; the merchant reads what keeps the others from them."""
    def listed(model, headers, at=0):
        [one] = [one for one in call('/store-api/commerce/models', headers=headers, at=at)['models'] if one['id'] == model]
        return one

    def said(model):
        """The same answer for a visitor and the merchant; only the merchant reads what is missing."""
        visitor, own = listed(model, {'x-tenant': OTHER}), listed(model, OTHERS, at=1)
        assert visitor['buyable'] is own['buyable'] and 'missing' not in visitor, (visitor, own)
        return own['published'], own['buyable'], [(one['lineId'], one['lacks'], one['named']) for one in own.get('missing', [])]

    def active(number, state):
        query("UPDATE products SET active=:'state'::boolean WHERE tenant=:'shop' AND product_number=:'number';", shop=OTHER, number=number, state=state)

    line = published_sale.LINES[LOAN]
    assert said(LOAN) == (False, False, []), 'a model the shop does not run is no offer and lacks nothing'
    settings = call('/api/merchant/commerce', headers=OTHERS)
    settings['data']['activeBusinessModels'] = [{'id': LOAN, 'version': '1.0.0'}, {'id': GOODS, 'version': '1.0.0'}]
    call('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, OTHERS, method='PUT')
    # The shop runs both and has neither a product nor a thing to lend. The examples a new shop starts with are switched off.
    query("UPDATE products SET active=false WHERE tenant=:'shop';", shop=OTHER)
    assert said(LOAN) == (True, False, [(line, 'product', LOAN)]), said(LOAN)
    assert said(GOODS) == (True, False, [(published_sale.LINES[GOODS], 'product', None)]), said(GOODS)
    product('A machine by the day', number=LOAN, headers=OTHERS)
    assert said(GOODS) == (True, True, [])
    assert said(LOAN) == (True, False, [(line, 'place', LOAN)]), said(LOAN)
    call(COMMERCE + 'capacity/pools', {'resourceKey': LOAN, 'totalCapacity': 1, 'unit': 'machine'}, OTHERS)
    assert said(LOAN) == (True, True, []), said(LOAN)
    # An offer of the shop's own says it in the list of offers as well.
    product('A drill by the day', number='DRILL-DAY', headers=OTHERS)
    published_sale.publish(call, OTHERS, 'drill-day', [published_sale.part(LOAN, 'DRILL-DAY', 'drill')])
    own = f'{LOAN}:{line}'
    [offer] = call(COMMERCE + 'offers', headers=OTHERS)['offers']
    assert (offer['state'], offer['buyable'], offer['missing']) == ('on_sale', False, [{'lineId': own, 'lacks': 'place', 'named': 'drill'}]), offer
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'drill', 'totalCapacity': 1, 'unit': 'drill'}, OTHERS)
    assert said('drill-day') == (True, True, [])
    active('DRILL-DAY', 'false')
    assert said('drill-day') == (True, False, [(own, 'product', 'DRILL-DAY')]), said('drill-day')
    active('DRILL-DAY', 'true')
    assert said('drill-day') == (True, True, [])
    passed('customers read which offers they can buy; the merchant reads the product or the place that is missing')


def only_with_a_time():
    """Nobody buys the price of a time as an article: every way into the cart and the order refuse it, and the shop leads to the offer."""
    in_offers = lambda: {one['id']: (one['model'], one['timed']) for one in call('/store-api/commerce/models', headers={'x-tenant': SHOP})['inOffers']}
    told_owner = lambda sku: next(({key: one[key] for key in ('offers', 'timed', 'soldAlone')} for one in call(COMMERCE + 'offers', headers=AH)['products'] if one['id'] == sku), None)
    day, lens, lamp = product('A camera by the day'), product('Its lens'), product('Never in an offer')
    ways = composed_cart.Ways(answer, SHOP, AH)
    early = Buyer().put(goods(day))
    assert day not in in_offers() and told_owner(day) is None
    hire = published_sale.publish(call, AH, 'camera-hire', [published_sale.part(LOAN, day, 'camera'), published_sale.part(GOODS, lens)])
    assert in_offers()[day] == (None, True), 'without a camera to lend no offer can be bought'
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'camera', 'totalCapacity': 2, 'unit': 'camera'}, AH)
    found = in_offers()
    assert found[day] == ('camera-hire', True) and lens not in found and lamp not in found, found
    assert told_owner(day) == {'offers': [hire['id']], 'timed': True, 'soldAlone': False}, told_owner(day)
    [offer] = [one for one in call(COMMERCE + 'offers', headers=AH)['offers'] if one['modelId'] == 'camera-hire']
    assert {line['product']: line['soldAlone'] for line in offer['lines']} == {day: False, lens: None}, offer['lines']
    refusals = {}
    for name in (*ways.STATING, *ways.NAMING):
        buyer = Buyer().put(goods(lamp))
        refusals[name] = getattr(ways, name)(buyer.headers, [goods(day)])
        assert contents(ways.cart(buyer.headers)) == [(lamp, None, 1)], name
        assert getattr(ways, name)(buyer.headers, [goods(lens)]) == (200, None), name
    till = composed_cart.Register(answer, AH)
    refusals['register'] = till.change('add', [goods(day)])
    # What a cart held before the shop lent the product stays in it until the order; there it can only be taken out.
    status, told = early.ready().order()
    refusals['order'] = status, told['errors'][0]['detail']
    assert set(refusals.values()) == {(409, TIMED)}, refusals
    early('/store-api/checkout/cart', {'revision': early('/store-api/checkout/cart')['revision'], 'items': []}, method='PUT')
    # With a time the same product is sold.
    window = (60_000, 61_000)
    renter = Buyer()
    renter.put(*studio(hire, renter, window)).bought()
    passed(f'the price of a time is no article: {len(refusals)} ways to buy it without one are refused in the same words, and the shop names the offer')

    # The merchant decides: this one is also sold, that one never on its own.
    both, never = product('Lent and sold', alone=True), product('Only in the set', alone=False)
    published_sale.publish(call, AH, 'both-hire', [published_sale.part(LOAN, both, 'camera'), published_sale.part(GOODS, never)])
    found = in_offers()
    assert both not in found and found[never] == ('both-hire', False), found
    assert ways.store_add(Buyer().headers, [goods(both)]) == (200, None)
    assert ways.store_add(Buyer().headers, [goods(never)]) == (409, IN_OFFER)
    # An offer that delivers the product says as well that it is sold.
    published_sale.publish(call, AH, 'camera-sale', [published_sale.part(GOODS, day), published_sale.part(ACCESS, product('Camera course'))])
    assert day not in in_offers() and told_owner(day)['soldAlone'] is True
    assert ways.store_add(Buyer().headers, [goods(day)]) == (200, None)
    passed('a product is lent and sold when the merchant says so or an offer delivers it, and one kept for its offer is refused on its own')


def keeps_its_quantity():
    """A reserved time is held for a quantity: a line with one is taken out, never changed, whichever way the edit comes."""
    shed, pass_ = product('A shed by the day'), product('Its key')
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'shed', 'totalCapacity': 5, 'unit': 'shed'}, AH)
    sold = published_sale.publish(call, AH, 'shed-day', [published_sale.part(LOAN, shed, 'shed'), published_sale.part(ACCESS, pass_)])
    ways, buyer = composed_cart.Ways(answer, SHOP, AH), Buyer()
    window = (62_000, 63_000)
    buyer.put(*studio(sold, buyer, window, quantity=2))
    [booked] = [line for line in buyer.cart['lineItems'] if line['id'] == shed]
    assert booked['offer']['time'] == {'startsAt': window[0], 'endsAt': window[1], 'reserved': True}, booked['offer']
    [key] = [line for line in buyer.cart['lineItems'] if line['id'] == pass_]
    assert 'time' not in key['offer'], key['offer']
    before = contents(buyer.cart)

    def whole(quantity):
        cart = ways.cart(buyer.headers)
        return composed_cart.told(*answer(CART, {'revision': cart['revision'], 'items': [{**line, 'quantity': quantity} for line in held(cart)]}, buyer.headers, 'PUT'))

    for quantity in (1, 3):
        assert whole(quantity) == (409, RESERVED), quantity
        # Agents name every line of the cart with the quantity they want.
        lines = [{'item': {'id': sku}, 'quantity': quantity} for sku in (shed, pass_)]
        told = composed_cart.told(*answer('/ucp/v1/checkout-sessions/' + ways.cart(buyer.headers)['id'],
                                          {'buyer': {'email': 'buyer@example.test'}, 'line_items': lines}, buyer.headers, 'PUT'))
        assert told == (409, RESERVED), (quantity, told)
        assert contents(ways.cart(buyer.headers)) == before, quantity
    assert whole(2) == (200, None)
    # A reservation for another quantity than the lines state is refused as they come in, not only by the order.
    other = Buyer()
    lines = studio(sold, other, (63_000, 64_000), quantity=2)
    assert ways.store_add(other.headers, [{**line, 'quantity': 1} for line in lines]) == (409, RESERVED)
    assert ways.store_add(other.headers, lines) == (200, None)
    other('/store-api/checkout/cart', {'revision': ways.cart(other.headers)['revision'], 'items': []}, method='PUT')
    buyer.cart = ways.cart(buyer.headers)
    buyer.bought()
    passed('a reserved time keeps its quantity: more or less is refused at once with the way out, and the line can be taken out')


def says_what_was_agreed():
    """Cart and order state for every part its time, how often its price is due and what usage costs, so that every page and mail can say it."""
    loft, power = product('A loft by the day'), product('Its power', price=0)
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'loft', 'totalCapacity': 1, 'unit': 'loft'}, AH)
    tariff = {'unit': 'kWh', 'currency': 'EUR', 'taxBasis': 'gross', 'minorPerUnit': 42}
    sold = published_sale.publish(call, AH, 'loft-day', [published_sale.part(SLOT, loft, 'loft'), published_sale.part(USAGE, power, tariff=tariff)])
    window, buyer = (64_000, 65_000), Customer('de-DE')
    buyer.put(*studio(sold, buyer, window))

    def told(cart):
        return {line['id']: line['offer'] for line in cart['lineItems']}

    agreed = told(buyer.cart)
    assert (agreed[loft]['charge'], agreed[loft]['time']) == ('once', {'startsAt': window[0], 'endsAt': window[1], 'reserved': True}), agreed
    assert agreed[power]['charge'] == 'usage' and 'time' not in agreed[power], agreed
    assert agreed[power]['tariff'].items() >= tariff.items(), agreed
    buyer.ready().headers['x-commerce-time-zone'] = 'Europe/Berlin'
    status, order = buyer.order()
    assert status == 200 and order['cart']['timeZone'] == 'Europe/Berlin', order
    assert told(order['cart']) == agreed
    # The customer reads the same terms on the order page later, whatever the shop sells by then.
    call(COMMERCE + 'offers/withdraw', {'offerId': sold['id'], 'expectedVersion': 1}, AH)
    kept = buyer('/store-api/account/orders/' + order['id'], method='GET')
    assert told(kept['cart']) == agreed, kept
    passed('cart, order and order page state the booked time of a part and the price rule of its usage as published')


def sends_only_what_travels():
    """A day in the studio is no parcel; a hired machine is there when its time begins, and what is bought beside it leaves now."""
    room, light, power = product('A day in the studio'), product('A lighting technician'), product('Studio power', price=0)
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'set', 'totalCapacity': 5, 'unit': 'studio'}, AH)
    tariff = {'unit': 'kWh', 'currency': 'EUR', 'taxBasis': 'gross', 'minorPerUnit': 42}
    day = published_sale.publish(call, AH, 'filming-day', [
        published_sale.part(SLOT, room, 'set'), published_sale.part(SERVICE, light), published_sale.part(USAGE, power, tariff=tariff)])
    # Friday, 20 August 2027, from nine to six in Berlin.
    window = (1_818_745_200, 1_818_777_600)
    booked, buyer = {'startsAt': window[0], 'endsAt': window[1]}, Customer('de-DE')
    cart = buyer.put(*studio(day, buyer, window)).cart
    assert cart['requiresShipping'] is False, cart
    assert cart['deliveries'] == cart['availableShippingMethods'] == cart['shippingMethodOptions'] == [], cart
    assert cart['shippingCosts']['totalPrice'] == 0 and cart['price']['totalPrice'] == cart['price']['positionPrice'], cart
    # The work is done in the time the studio is booked for, although only the studio holds a place.
    times = {line['id']: line['offer'].get('time') for line in cart['lineItems']}
    assert times == {room: {**booked, 'reserved': True}, light: {**booked, 'reserved': False}, power: None}, times
    buyer.ready().headers['x-commerce-time-zone'] = 'Europe/Berlin'
    status, order = buyer.order()
    assert status == 200 and order['deliveries'] == [] and order['cart']['requiresShipping'] is False, order
    page = buyer('/store-api/account/orders/' + order['id'], method='GET')
    assert page['deliveries'] == [] and {line['id']: line['offer'].get('time') for line in page['cart']['lineItems']} == times, page
    steps = {step['nodeKey']: step['dueAt'] for step in call(f"{COMMERCE}orders/{order['id']}/obligations", headers=AH)['obligations']}
    assert [due for key, due in steps.items() if published_sale.LINES[SERVICE] in key and 'accept' not in key] == [window[0]], steps
    receipts = f"/api/merchant/orders/{order['id']}/receipts"
    now = call('/api/merchant/orders/' + order['id'], headers=AH)
    paper = call(receipts, {'revision': now['revision'], 'kind': 'invoice', 'locale': 'de', 'requestKey': 'day-' + order['id']}, AH)
    written = pdf_text(paper['pdfPath'])
    assert written.count('Freitag, 20. August 2027, 9 bis 18 Uhr') == 2 and '0,42 € je kWh' in written and 'Versand' not in written, written
    issued_receipts(order['id'], receipts, paper, written)

    machine, lens = product('A hired camera'), product('Its lens')
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'rented-camera', 'totalCapacity': 5, 'unit': 'camera'}, AH)
    hire = published_sale.publish(call, AH, 'filming-camera', [published_sale.part(LOAN, machine, 'rented-camera'), published_sale.part(GOODS, lens)])
    buyer = Customer('de-DE')
    cart = buyer.put(*studio(hire, buyer, window)).cart
    assert cart['requiresShipping'] is True and cart['availableShippingMethods'], cart
    assert [one['deliveryDate'] for one in cart['deliveries']] == [
        {'earliest': '2027-08-20', 'latest': '2027-08-20', 'basis': 'booked-start', 'startsAt': window[0]}], cart['deliveries']
    buyer.ready().headers['x-commerce-time-zone'] = 'Europe/Berlin'
    status, order = buyer.order()
    assert status == 200 and [one['deliveryDate']['startsAt'] for one in order['deliveries']] == [window[0]], order
    not_before_it_can_be_there(hire, machine)
    # Goods for no time are counted from today, as ever.
    alone = Buyer().put(goods(product('A mug'))).cart
    assert alone['requiresShipping'] is True and alone['deliveries'][0]['deliveryDate']['basis'] == 'calendar-days', alone
    earlier_orders(buyer, order, machine, window)
    parcels()
    one_address(day)
    passed('a booked day asks for no shipping and names its time for studio, technician, receipt and step; hired goods arrive when their time begins')


def issued_receipts(order, receipts, paper, written):
    """An issued invoice says the same whenever it is read. One without a mark for its rules was issued by an earlier release, and
    its cancellation takes back what it said."""
    cancel = lambda turn: call(receipts, {'revision': call('/api/merchant/orders/' + order, headers=AH)['revision'], 'kind': 'cancellation', 'locale': 'de',
                                          'referenceId': paper['id'], 'requestKey': f'back-{turn}-{order}'}, AH)
    back = pdf_text(cancel(1)['pdfPath'])
    assert '0,42 € je kWh' in back and 'Versand' not in back, back
    sql("""DELETE FROM order_receipts WHERE tenant=:'shop' AND order_id=:'order' AND kind='cancellation';""", order=order)
    sql("""UPDATE order_receipts SET snapshot=snapshot-'print' WHERE tenant=:'shop' AND id::text=:'paper';""", paper=paper['id'])
    earlier = pdf_text(paper['pdfPath'])
    assert earlier != written, earlier
    for text in (earlier, pdf_text(cancel(2)['pdfPath'])):
        assert 'Uhr' not in text and '0,42' not in text and 'Versand: ' in text and '0.00 EUR' in text, text


def not_before_it_can_be_there(hire, machine):
    """Goods hired from tomorrow on are promised for the days the method needs, unless the buyer collects them."""
    tomorrow = int(time.time()) // 86_400 * 86_400 + 86_400 + 8 * 3600
    window = (tomorrow, tomorrow + 9 * 3600)
    day = lambda after: time.strftime('%Y-%m-%d', time.gmtime(tomorrow + after * 86_400))
    buyer = Buyer()
    buyer.put(*studio(hire, buyer, window)).ready()
    by = lambda method: buyer('/store-api/checkout/context', {'revision': buyer('/store-api/checkout/cart')['revision'], 'checkout': {
        **buyer('/store-api/checkout/cart')['checkout'], 'shippingMethodId': method}}, method='PUT')['deliveries']
    assert [one['deliveryDate'] for one in by('pickup')] == [{'earliest': day(0), 'latest': day(0), 'basis': 'booked-start', 'startsAt': window[0]}]
    sent = {'earliest': day(1), 'latest': day(3), 'basis': 'calendar-days'}
    assert [one['deliveryDate'] for one in by('standard')] == [sent]
    status, order = buyer.order()
    assert status == 200 and [one['deliveryDate'] for one in order['deliveries']] == [sent], order
    steps = call(f"{COMMERCE}orders/{order['id']}/obligations", headers=AH)['obligations']
    due = {step['nodeKey']: step['dueAt'] for step in steps if published_sale.LINES[GOODS] in step['nodeKey']}
    assert due and set(due.values()) == {(tomorrow // 86_400 + 4) * 86_400 - 1}, steps


def parcels():
    """One camera hired for two days leaves in two parcels; the note of each names what is in it and its own day."""
    windows = (1_818_745_200, 1_818_777_600), (1_819_350_000, 1_819_382_400)
    hired = [published_sale.builtin_line(SHOP, LOAN, CARRIERS[LOAN], window=window) for window in windows]
    for item, name in zip(hired, ('first', 'second')):
        item['offer']['lineId'] += '-' + name
    order = Buyer().put(*hired).bought()
    kept = call('/api/merchant/orders/' + order, headers=AH)
    assert [len(one['positions']) for one in kept['deliveries']] == [1, 1], kept['deliveries']
    for index, told in enumerate(('Friday 20 August 2027', 'Friday 27 August 2027')):
        note = call(f'/api/merchant/orders/{order}/receipts', {'revision': kept['revision'], 'kind': 'delivery_note', 'locale': 'en',
                                                              'deliveryIndex': index, 'requestKey': f'note-{index}-{order}'}, AH)
        written = pdf_text(note['pdfPath'])
        assert written.count('1 x Sold as') == 1 and written.count('August 2027') == 1 and told in written, written
    passed('the note of a parcel lists the line it was packed for, and an issued receipt keeps the rules it was issued under')


def one_address(day):
    """When nothing travels, the address of the invoice counts alone; the one for deliveries waits until goods are in the cart."""
    vienna = {**ADDRESS, 'street': 'Ring 1', 'postalCode': '1010', 'city': 'Wien', 'country': 'AT'}
    abroad = {**ADDRESS, 'street': 'Seeweg 1', 'postalCode': '8001', 'city': 'Zürich', 'country': 'CH'}
    window, context = (1_818_831_600, 1_818_864_000), '/store-api/checkout/context'
    book, mug = product('A book to download', digital=True), product('A mug for the book')
    counts = lambda cart: (cart['checkout']['country'], cart['checkout']['address']['street'], cart['price']['totalPrice'], cart['selectionNeedsConfirmation'])
    home, elsewhere = ('DE', ADDRESS['street']), ('AT', vienna['street'])

    def signed_in(delivery, items, invoice=ADDRESS):
        """A guest with a full cart signs in to an account whose deliveries go to another country, or that has no address for them."""
        account, guest = Customer('de-DE'), Buyer()
        saves = '/store-api/account/addresses'
        for address, use in ((invoice, 'defaultBilling'), (delivery or ADDRESS, 'defaultShipping')):
            call(saves, {'address': address, use: True}, account.account)
        if not delivery:
            saved = call(saves, headers=account.account)
            entry = next(entry for entry in saved['elements'] if entry['id'] == saved['defaultShippingAddressId'])
            call(f'{saves}/{entry["id"]}', {'revision': entry['revision']}, account.account, method='DELETE')
        guest.put(*items(guest))
        guest.cart = guest('/store-api/account/login', {'email': account.email, 'password': PASSWORD})
        guest.headers.update({'sw-context-token': guest.cart['token'], 'x-customer-token': guest.cart['customerToken']})
        return guest

    booked = lambda guest: studio(day, guest, window)
    for delivery in (vienna, abroad):
        buyer = signed_in(vienna, booked)
        assert counts(buyer.cart) == (*home, 50.0, False), buyer.cart
        # The page of an earlier release sends the address it no longer has to show; the choice still counts for the invoice.
        chosen = {**buyer.cart['checkout'], 'paymentMethodId': MANUAL, 'address': delivery, 'shippingAddressId': None, 'country': delivery['country']}
        reviewed = buyer(context, {'revision': buyer.cart['revision'], 'checkout': chosen}, method='PUT')
        assert counts(reviewed) == (*home, 50.0, False), reviewed
        half = {**chosen, 'address': {**delivery, 'street': ''}}
        reviewed = buyer(context, {'revision': reviewed['revision'], 'checkout': half}, method='PUT')
        assert counts(reviewed) == (*home, 50.0, False), reviewed
        buyer.headers.update({'x-commerce-cart-revision': str(reviewed['revision']), 'x-commerce-total-minor': reviewed['price']['totalMinor']})
        status, order = buyer.order()
        assert status == 200 and order['cart']['price']['totalPrice'] == 50.0, order
        assert order['billingAddress'] == order['shippingAddress'] and order['shippingAddress']['country'] == 'DE', order
    # An order placed right after the sign-in counts like the cart that was shown.
    buyer = signed_in(vienna, booked)
    buyer.headers.update({'x-commerce-cart-revision': str(buyer.cart['revision']), 'x-commerce-total-minor': buyer.cart['price']['totalMinor']})
    status, order = buyer.order()
    assert status == 200 and order['cart']['checkout']['country'] == order['shippingAddress']['country'] == 'DE', order

    # The delivery address is kept for goods: it counts as soon as something travels, and no longer when that is taken out.
    buyer = signed_in(vienna, lambda _: [goods(book)])
    assert counts(buyer.cart) == (*home, 25.0, False), buyer.cart
    assert counts(buyer.put(goods(mug)).cart)[:2] == elsewhere, buyer.cart
    left = buyer('/store-api/checkout/cart', {'revision': buyer.cart['revision'], 'items': [{'id': book, 'quantity': 1}]}, method='PUT')
    assert counts(left) == (*home, 25.0, False), left
    # Nobody is left without an address or a country: one address is one for both, a country alone is a choice, and a buyer
    # whose invoice goes to a country the shop does not sell to keeps the country chosen.
    alone = Buyer().put(goods(book))
    say = lambda **said: alone(context, {'revision': alone('/store-api/checkout/cart')['revision'],
                                         'checkout': {**alone.cart['checkout'], 'address': None, 'billingAddress': None, **said}}, method='PUT')
    only = say(country='AT', address=vienna)
    assert counts(only)[:2] == elsewhere and only['checkout']['billingAddress'] == only['checkout']['address'], only
    assert counts(say(country='AT', address=vienna, billingAddress=abroad))[:2] == elsewhere
    assert say(country='AT')['price']['totalPrice'] == 25.21
    # The invoice decides without a delivery address too, over the choice of a country; the order then has no delivery address.
    invoiced = say(country='AT', billingAddress=ADDRESS, customerEmail=alone.email)
    assert invoiced['checkout']['country'] == 'DE' and invoiced['price']['totalPrice'] == 25.0, invoiced
    assert invoiced['checkout']['address'] is None and not invoiced['selectionNeedsConfirmation'], invoiced
    buyer = signed_in(None, booked, invoice=vienna)
    assert buyer.cart['checkout']['country'] == 'AT' and buyer.cart['price']['totalPrice'] == 50.42, buyer.cart
    buyer.headers.update({'x-commerce-cart-revision': str(buyer.cart['revision']), 'x-commerce-total-minor': buyer.cart['price']['totalMinor']})
    status, order = buyer.order()
    assert status == 200 and order['cart']['price']['totalPrice'] == 50.42 and order['cart']['checkout']['country'] == 'AT', order
    assert order['billingAddress']['country'] == 'AT' and order['shippingAddress'] is None and order['shippingAddressId'] is None, order
    passed('when nothing travels the address of the invoice counts for tax, methods and order; the delivery address waits for goods')
    next_week = tuple(moment + 7 * 86_400 for moment in window)
    shown_prices(signed_in, lambda guest: studio(day, guest, next_week), book, mug, vienna, window)


def shown_prices(signed_in, booked, book, mug, vienna, window):
    """The listing and the product page name the price the cart charges for a product, and the one it has in the other kind of purchase."""
    def shown(buyer, *ids):
        """What each product costs beside the cart, in an offer of which nothing travels and in one with a delivery."""
        listed = {p['id']: p for p in buyer('/store-api/product', {'ids': list(ids)})['elements']}
        unit = lambda p: p and p['calculated_price']['unitPrice']
        prices = lambda p: (unit(p), unit(p.get('withoutDelivery')), unit(p.get('withDelivery')))
        for one in ids:
            page = buyer(f'/store-api/product/{one}', method='GET')
            assert page['calculatedPrices'][0]['price']['unitPrice'] == unit(listed[one]) == round(listed[one]['price'], 2), page['calculatedPrices']
            assert prices({**page['product'], 'calculated_price': listed[one]['calculated_price']}) == prices(listed[one]), (page['product'], listed[one])
            assert page['variants'][0].get('withoutDelivery') == page['product'].get('withoutDelivery'), page['variants']
        return [prices(listed[one]) for one in ids]

    charged = lambda buyer: {line['referencedId']: line['price']['unitPrice'] for line in buyer.cart['lineItems'] if line['price']['unitPrice']}
    buyer = signed_in(vienna, booked)
    parts = list(charged(buyer))
    assert charged(buyer) == {part: 25.0 for part in parts}, buyer.cart['price']
    assert shown(buyer, *parts) == [(25.21, 25.0, None)] * len(parts), shown(buyer, *parts)
    # A download is sold by the address of the invoice as long as it stands alone; goods are not.
    buyer = signed_in(vienna, lambda _: [goods(book)])
    assert charged(buyer) == {book: 25.0} and shown(buyer, book, mug) == [(25.0, None, 25.21), (25.21, 25.0, None)], shown(buyer, book, mug)
    # Once goods are in the cart it charges everything where they go. An offer that is ordered on its own keeps its price.
    assert charged(buyer.put(goods(mug))) == {book: 25.21, mug: 25.21}, buyer.cart['price']
    assert shown(buyer, *parts, book, mug) == [(25.21, 25.0, None)] * (len(parts) + 2), shown(buyer, *parts, book, mug)
    second = call('/store-api/checkout/cart', {'session': 'second'}, buyer.headers)
    buyer.headers['sw-context-token'] = second['token']
    assert charged(buyer.put(*booked(buyer))) == {part: 25.0 for part in parts}, buyer.cart['price']
    # A download in an offer travels no more than the room it comes with. The shop says so before anything is in the cart.
    room, script = product('A room for a talk'), product('The talk to read', digital=True)
    talk = published_sale.publish(call, AH, 'talk-day', [published_sale.part(SLOT, room, 'set'), published_sale.part(GOODS, script)])
    [download] = [line['lineId'] for line in talk['offerPlan']['lines'] if line['commitment'] == 'deliver']
    buyer = signed_in(vienna, lambda guest: studio(talk, guest, tuple(moment + 14 * 86_400 for moment in window)))
    said = {model['id']: model.get('digitalLines') for model in buyer('/store-api/commerce/models', method='GET')['models']}
    assert said['talk-day'] == [download] and said['filming-day'] is None and said['filming-camera'] is None, said
    assert buyer.cart['requiresShipping'] is False and charged(buyer) == {room: 25.0, script: 25.0}, buyer.cart['price']
    assert shown(buyer, room) == [(25.21, 25.0, None)], shown(buyer, room)
    # Whoever has one country reads one price.
    assert shown(signed_in(ADDRESS, lambda _: [goods(book)]), *parts, book, mug) == [(25.0, None, None)] * (len(parts) + 2)
    passed('the listing and the product page name the price the cart will charge, for a purchase of which nothing travels too')


def earlier_orders(buyer, order, machine, window):
    """An order of an earlier release did not say time and price rule on its lines and counted its delivery from the day it was placed."""
    before = sql("""WITH o AS (UPDATE orders SET data = jsonb_set(jsonb_set(data, '{cart,lineItems}',
            (SELECT jsonb_agg(jsonb_set(l, '{offer}', (l->'offer') - 'time' - 'charge' - 'period' - 'tariff')) FROM jsonb_array_elements(data->'cart'->'lineItems') l)),
            '{deliveries,0,deliveryDate}', '{"earliest":"2026-12-27","latest":"2026-12-27","basis":"calendar-days"}')
        WHERE tenant=:'shop' AND id::text=:'order' RETURNING data) SELECT data->'deliveries'->0->'deliveryDate'->>'earliest' FROM o;""", order=order['id'])
    assert before.strip() == '2026-12-27', before
    page = buyer('/store-api/account/orders/' + order['id'], method='GET')
    assert page['deliveries'][0]['deliveryDate'] == {'earliest': '2027-08-20', 'latest': '2027-08-20', 'basis': 'booked-start', 'startsAt': window[0]}, page
    told = {line['id']: line['offer'].get('time') for line in page['cart']['lineItems']}
    assert told[machine] == {'startsAt': window[0], 'endsAt': window[1], 'reserved': True}, told
    seen = call('/api/merchant/orders/' + order['id'], headers=AH)
    assert seen['deliveries'][0]['deliveryDate']['startsAt'] == window[0], seen
    # The main release named the offer with the delivered positions only.
    bare = sql("""UPDATE orders SET data = jsonb_set(data, '{cart,lineItems}', (SELECT jsonb_agg(l - 'offer') FROM jsonb_array_elements(data->'cart'->'lineItems') l))
        WHERE tenant=:'shop' AND id::text=:'order' RETURNING data->'cart'->'lineItems' @> '[{"offer":{}}]';""", order=order['id'])
    assert bare.strip() == 'f', bare
    for seen in (buyer('/store-api/account/orders/' + order['id'], method='GET'), call('/api/merchant/orders/' + order['id'], headers=AH)):
        assert {line['id']: line['offer'].get('time') for line in seen['cart']['lineItems']} == told, seen


def studio(sold, buyer, window, version=1, quantity=1):
    return published_sale.cart_lines(buyer, buyer.headers, SHOP, sold, window, version, quantity)


def lines(sold):
    """A cart states the published line or it is refused, on the cart and before it is ordered."""
    buyer, window = Buyer(), (1000, 2000)
    room, access = studio(sold, buyer, window)
    line = '/store-api/checkout/cart/line-item'

    def differs(text, *changes, status=409):
        items = copy.deepcopy([room, access])
        for change in changes:
            change(items)
        refused(status, text, line, {'items': items}, buyer.headers)

    def offer(index, **fields):
        return lambda items: items[index]['offer'].update(fields)

    differs(CHANGED, offer(0, offerVersion=2))
    differs('This shop does not sell this offer', offer(1, offerId='offer:nobody'))
    differs(DIFFERS, offer(1, commitment={'kind': 'deliver'}))
    differs(DIFFERS, offer(1, charge={'kind': 'milestone', 'schedule': 'acceptance'}))
    differs(DIFFERS, offer(1, subject={**access['offer']['subject'], 'id': 'gold-member'}))
    differs('The shop sets how long this part of the offer runs; take the offer out of the cart and add it again',
            offer(1, term={'startEpochSecs': 0, 'endEpochSecs': 4102444800}))
    differs('This offer needs a time; choose one before adding it to the cart', lambda items: items[0]['offer'].pop('term'))
    differs('The product of this item does not belong to the published offer; take it out of the cart and add the offer again',
            lambda items: items[1].update(referencedId=room['referencedId']))
    # A price or a term in a spelling nobody reads is named, not ignored.
    for field in ('unit_minor', 'price_minor', 'tax_bps', 'unitMinor', 'access_terms'):
        differs(lambda said, field=field: field in said, offer(1, **{field: 1}), status=400)
    assert buyer('/store-api/checkout/cart')['lineItems'] == []

    # The order checks the purchase as a whole: every part, in one quantity, in the time that was reserved.
    part = Buyer()
    part.put(studio(sold, part, (2000, 3000))[1]).ready()
    status, value = part.order()
    assert (status, value['errors'][0]['detail']) == (409, 'This offer is sold as a whole; add all of its parts in the same quantity'), value
    moved = Buyer()
    room, access = studio(sold, moved, (3000, 4000))
    room['offer']['term']['endEpochSecs'] = 9000
    status, value = moved.put(room, access).ready().order()
    assert (status, value['errors'][0]['detail']) == (409, 'The time of this offer differs from the reserved one; reserve the time again'), value
    together = Buyer()
    refused(409, ALONE, line,
            {'items': [*studio(sold, together, (4000, 5000)), goods(product('Beside an offer'))]}, together.headers)
    assert sql("SELECT count(*) FROM orders WHERE tenant=:'shop';") == '0'
    passed('a cart line states offer, version, product, promise, charge, subject and time as published, or the buyer reads what differs')


def access(sold):
    """Access is given by the offer and starts with the payment, whatever a request says about it."""
    card, transfer = Buyer(), Buyer(1)
    paid = card.put(*studio(sold, card, (5000, 6000))).bought(SIMULATED)
    waiting = transfer.put(*studio(sold, transfer, (6000, 7000))).bought()
    rights = lambda order: json.loads(sql("SELECT jsonb_agg(jsonb_build_object('id',id,'state',state,'uses',max_uses,'days',round((valid_until-valid_from)/86400.0),'revision',revision)) FROM order_entitlements WHERE tenant=:'shop' AND order_id=:'order';", order=order))
    [own], [later] = rights(paid), rights(waiting)
    assert (own['state'], later['state']) == ('active', 'pending') and own['uses'] is None, (own, later)
    unpaid = 'This order is not paid yet; its access rights start with the payment'
    refused(409, unpaid, COMMERCE + 'entitlements', {'orderId': waiting, 'subjectId': 'extra', 'holderId': 'extra', 'paid': True}, AH)
    refused(409, unpaid, COMMERCE + 'entitlements/transition', {'id': later['id'], 'action': 'activate', 'revision': later['revision']}, AH)
    listed = lambda: {row['id']: row for row in call(COMMERCE + 'records/entitlements?limit=50', headers=AH)['elements']}
    assert 'activate' not in {step['id'] for step in listed()[later['id']]['actions']}, listed()[later['id']]
    revision = call('/api/merchant/orders/' + waiting, headers=AH)['revision']
    call(f'/api/merchant/orders/{waiting}/transition', {'kind': 'payment', 'state': 'paid', 'revision': revision}, AH)
    [started] = rights(waiting)
    assert started['state'] == 'active', started
    passed('an access right waits for the payment of its order; neither a request nor the merchant activates it before')


def several_units():
    """Whoever buys an offer three times gets three times its uses."""
    card = published_sale.publish(call, AH, 'course-card', [published_sale.part(ACCESS, product('Course card')), published_sale.part(GOODS, product('Course book'))])
    call(COMMERCE + 'offers/revise', {'offerId': card['id'], 'expectedVersion': 1, 'accessTerms': {access_line(card): {'days': 30, 'maxUses': 10}}}, AH)
    buyer = Buyer()
    order = buyer.put(*studio(card, buyer, None, version=2, quantity=3)).bought(SIMULATED)
    right = json.loads(sql("SELECT jsonb_agg(jsonb_build_object('state',state,'uses',max_uses,'days',(valid_until-valid_from)/86400)) FROM order_entitlements WHERE tenant=:'shop' AND order_id=:'order';", order=order))
    assert right == [{'state': 'active', 'uses': 30, 'days': 30}], right
    passed('an access right counts the uses of every unit bought')


def on_its_own():
    """The cart that results from an edit is what the shop checks: the order of lines and requests changes nothing."""
    sold = published_sale.publish(call, AH, 'course-bundle', [published_sale.part(ACCESS, product('Bundle access')), published_sale.part(GOODS, product('Bundle book'))])
    offered, lamp = (lambda **more: published_sale.cart_lines(None, None, SHOP, sold, **more)), goods(product('Beside the bundle'))
    ways = composed_cart.Ways(answer, SHOP, AH)
    for order in ([*offered(), lamp], [lamp, *offered()]):
        assert ways.store_add(Buyer().headers, order) == (409, ALONE), order
    refusals = {}
    for name in (*ways.STATING, *ways.NAMING):
        with_offer = Buyer().put(*offered())
        before = contents(ways.cart(with_offer.headers))
        refusals[name, 'an article beside the offer'] = getattr(ways, name)(with_offer.headers, [lamp])
        assert contents(ways.cart(with_offer.headers)) == before and len(before) == 2, (name, before)
        # Without the offer the same article is welcome, so it is the offer that refuses it.
        assert getattr(ways, name)(Buyer().headers, [lamp]) == (200, None), name
    for name in ways.STATING:
        with_article = Buyer().put(lamp)
        refusals[name, 'the offer beside an article'] = getattr(ways, name)(with_article.headers, offered())
        assert contents(ways.cart(with_article.headers)) == [(lamp['referencedId'], None, 1)], name
    account = call('/store-api/account/register', {'name': 'Fixture Buyer', 'email': f'{SHOP}-buyer@example.test', 'password': PASSWORD}, {'x-tenant': SHOP})
    customer = call('/store-api/account/profile', headers={'x-tenant': SHOP, 'x-customer-token': account['customerToken']})['id']
    delivery = {'country': 'DE', 'shippingMethodId': 'standard', 'paymentMethodId': MANUAL, 'customerEmail': 'buyer@example.test', 'address': ADDRESS, 'billingAddress': ADDRESS}
    refusals['assisted', 'both'] = ways.assisted(customer, [*offered(), lamp], delivery)
    alone = ways.assisted(customer, offered(), delivery)
    assert alone == (200, None), alone
    composed_cart.open_register(answer, AH)
    for first, then in ((offered(), [lamp]), ([lamp], offered())):
        till = composed_cart.Register(answer, AH)
        assert till.change('add', first) == (200, None)
        for how in ('add', 'items'):
            refusals['register', how, len(first)] = till.change(how, then)
        assert len(till.sale['lineItems']) == len(first)
    assert set(refusals.values()) == {(409, ALONE)}, refusals
    passed(f'an offer of several parts is ordered on its own: {len(refusals)} ways to put it beside an article are refused in the same words, and the cart keeps what it held')
    fewer(sold, offered, lamp, ways)


def fewer(sold, offered, lamp, ways):
    """Taking out and lowering always works, also after the offer changed; the same product is told apart by its part."""
    book = offered()[1]['referencedId']
    part, whole = Buyer().put(*offered(quantity=3)), Buyer().put(*offered(quantity=2))
    # The product of a part is an article as well: beside the offer it is refused, alone it is sold.
    assert ways.store_add(part.headers, [goods(book)]) == (409, ALONE)
    call(COMMERCE + 'offers/revise', {'offerId': sold['id'], 'expectedVersion': 1, 'accessTerms': {access_line(sold): {'days': 30, 'maxUses': 1}}}, AH)
    assert ways.store_add(whole.headers, [lamp]) == (409, CHANGED)

    def keep(buyer, change):
        cart = ways.cart(buyer.headers)
        items = [{**line, 'quantity': int(change(line))} for line in held(cart)]
        return composed_cart.told(*answer(CART, {'revision': cart['revision'], 'items': [line for line in items if line['quantity']]}, buyer.headers, 'PUT'))

    assert keep(part, lambda line: 4) == (409, CHANGED)
    assert keep(part, lambda line: 1) == (200, None)
    assert keep(part, lambda line: line['id'] == book) == (200, None)
    assert contents(ways.cart(part.headers)) == [(book, sold['id'], 1)]
    assert keep(part, lambda line: 0) == (200, None) and ways.cart(part.headers)['lineItems'] == []
    assert ways.store_add(part.headers, [lamp]) == (200, None)
    # A cart that already holds both, stored before they were kept apart, can still be reduced to either.
    for kept in (True, False):
        mixed = Buyer().put(*offered(version=2))
        sql("""UPDATE carts SET data=jsonb_set(data,'{items}',data->'items'||jsonb_build_array(jsonb_build_object('id',:'sku','quantity',1))) WHERE tenant=:'shop' AND token=:'token';""",
            sku=lamp['referencedId'], token=mixed.headers['sw-context-token'])
        assert keep(mixed, lambda line: line['quantity'] + 1) == (409, ALONE)
        assert keep(mixed, lambda line: bool(line.get('offer')) is kept) == (200, None)
        assert {bool(offer) for _, offer, _ in contents(ways.cart(mixed.headers))} == {kept}
    # A line that names a part the cart does not hold states an offer without a price, so nobody guesses it.
    empty = Buyer()
    refused(409, 'The cart does not hold this part of an offer; reload the cart', CART,
            {'revision': 0, 'items': [{'id': book, 'quantity': 1, 'offer': {'lineId': 'physical-goods:goods-delivery', 'offerId': sold['id'], 'offerVersion': 2}}]}, empty.headers, 'PUT')
    passed('lines are taken out and lowered at any time, also after the offer changed; the cart tells a product from the part of an offer that is sold as it')


def named_by_protocols(sold):
    """An agent protocol names products and quantities only. What the cart holds as a part of an offer stays that part, with its time."""
    def ucp(buyer, items):
        return answer('/ucp/v1/checkout-sessions/' + buyer.cart['id'], {'buyer': {'email': 'buyer@example.test'},
                      'line_items': [{'item': {'id': item['referencedId']}, 'quantity': item['quantity']} for item in items]}, buyer.headers, method='PUT')

    def acp(buyer, items):
        return answer('/store-api/acp/checkout_sessions/cs_' + buyer.headers['sw-context-token'],
                      {'line_items': [{'id': item['referencedId'], 'quantity': item['quantity']} for item in items]},
                      {**buyer.headers, 'Idempotency-Key': uuid.uuid4().hex})

    for at, send in enumerate((ucp, acp)):
        buyer = Buyer()
        items = studio(sold, buyer, (7000 + at * 100, 7100 + at * 100))
        held = items[0]['offer']['subject']['id'].removeprefix('alloc:')
        buyer.put(*items)
        status, value = send(buyer, items)
        assert status == 200, value
        kept = json.loads(sql("SELECT data->'items' FROM carts WHERE tenant=:'shop' AND token=:'token';", token=buyer.headers['sw-context-token']))
        assert [(line.get('offer') or {}).get('offerId') for line in kept] == [sold['id']] * 2, kept
        assert (allocation(held)['row'], allocation(held)['kernel']) == ('committed', 'held'), allocation(held)
        buyer.cart = buyer('/store-api/checkout/cart')
        order = buyer.bought(SIMULATED)
        assert allocation(held)['order'] == order and agreement(order)['obligations'] == 2, (allocation(held), agreement(order))
    passed('a cart that an agent protocol changes keeps its offer, its time and its version')


def versions(sold):
    """A change makes the next version, in Studio, over the API and over MCP; whoever has the earlier one keeps it."""
    offer = sold['id']
    before = offers()[offer]
    assert (before['state'], before['version'], before['composition']) == ('on_sale', 1, True), before
    listed = {one['id']: one for one in tool('commerce.offers.list', {})['offers']}
    assert listed == offers(1), 'the tool and the route read the same offers'
    old = Buyer()
    old.put(*studio(sold, old, (10_000, 11_000)))
    running = Buyer()
    ordered = running.put(*studio(sold, running, (11_000, 12_000))).bought(SIMULATED)
    terms = agreement(ordered)

    # Two processes, two prices, one expected version: one of them is the next version.
    body = {'offerId': offer, 'expectedVersion': 1, 'taxBps': 1900, 'currency': 'EUR', 'accessTerms': {access_line(sold): {'days': 30, 'maxUses': 5}}}
    answers = at_once([lambda at=at: answer(COMMERCE + 'offers/revise', {**body, 'unitMinor': NET}, AH, at=at) for at in (0, 1)])
    assert sorted(status for status, _ in answers) == [200, 409], answers
    now = offers(1)[offer]
    assert (now['version'], now['unitMinor'], [one['onSale'] for one in now['versions']]) == (2, NET, [True, False]), now
    refused(409, 'This offer has changed; reload it first', COMMERCE + 'offers/revise', body, AH)
    refused(422, lambda said: 'unit_minor' in said, COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 2, 'unit_minor': 1}, AH)
    refused(400, 'The new version changes nothing', COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 2}, AH)

    # The storefront shows the new version; a cart with the earlier one reads why it cannot be ordered.
    shown = {one['id']: one for one in call('/store-api/commerce/models', headers={'x-tenant': SHOP}, at=1)['models']}
    assert shown[sold['modelId']]['offer'] == {'id': offer, 'version': 2}, shown[sold['modelId']].get('offer')
    status, value = old.ready().order(at=1)
    assert (status, value['errors'][0]['detail']) == (409, CHANGED), value
    assert agreement(ordered) == terms
    fresh = Buyer(1)
    fresh_order = fresh.put(*studio(sold, fresh, (12_000, 13_000), version=2)).bought(SIMULATED)
    right = json.loads(sql("SELECT jsonb_build_object('uses',max_uses,'days',(valid_until-valid_from)/86400) FROM order_entitlements WHERE tenant=:'shop' AND order_id=:'order';", order=fresh_order))
    assert right == {'uses': 5, 'days': 30}, right
    passed('a new price or term is the next version, decided once between two processes; carts read that they are outdated and agreements stay')
    return offer


NAMED = 'bench-day'
TEXTS = {'en': {'name': 'Workshop day', 'description': 'A day at the bench'}, 'de': {'name': 'Werkstatttag'}, 'es': {'name': None, 'description': ''}}


def shown(model, locale, at=0):
    """What the storefront says about a model in a language."""
    listed = call('/store-api/commerce/models', headers={'x-tenant': SHOP, 'x-commerce-locale': locale}, at=at)['models']
    [one] = [one for one in listed if one['id'] == model]
    assert 'translations' not in one['parameters'], one['parameters']
    return one['title'], one['description']


def texts_refused(parts):
    """Texts nobody could read, and texts nobody reviewed, are not published."""
    body = {'rootId': NAMED, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': [], 'previewOnly': True}
    path = COMMERCE + 'models/compile'
    for texts, says in (
            ({'nl-NL': {'name': 'Werkdag'}}, 'in the content languages of the shop'), ({'en': {'name': ' '}}, 'cannot be empty'),
            ({'en': {'name': 'x' * 201}}, 'up to 200 characters'), ({'de': {'name': 'Werkstatttag'}}, 'main language'),
            ({'en': {'name': 'Ask anna@example.test'}}, 'no e-mail address'), ({'en': {'name': 'Day', 'description': '+49 30 1234567'}}, 'no telephone number')):
        refused(400, lambda said, says=says: says in said, path, {**body, 'translations': texts}, AH)
    long = {'en': {'name': 'ä' * 200, 'description': 'é' * 4000}}
    assert call(path, {**body, 'translations': long}, AH)['offerName'] == long['en']['name'], 'a letter is one character in every language'
    reviewed = call(path, {**body, 'translations': TEXTS}, AH)
    assert reviewed['offerName'] == 'Workshop day', reviewed
    final = {key: value for key, value in body.items() if key != 'previewOnly'} | {'reviewedDigest': reviewed['reviewedDigest']}
    other = {**TEXTS, 'de': {'name': 'Kurstag'}}
    for changed in ({}, {'translations': other}):
        refused(409, 'offer or surface changed; preview again', path, {**final, **changed}, AH)
    assert sql("SELECT count(*) FROM kernel_offers WHERE tenant=:'shop' AND id LIKE 'offer:bench-day@%';") == '0'


def named_offer():
    """An offer has a name and a description per content language; a sale keeps the name its buyer read."""
    parts = [published_sale.part(SLOT, product('Bench', german='Werkbank'), 'bench'), published_sale.part(ACCESS, product('Course access'))]
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'bench', 'totalCapacity': 1, 'unit': 'slot'}, AH)
    texts_refused(parts)
    sold = published_sale.publish(call, AH, NAMED, parts, texts=TEXTS)
    offer = sold['id']
    # The name belongs to the offer. The model has the digest it has without one, and the offer version covers its texts.
    plain = call(COMMERCE + 'models/compile', {'rootId': NAMED, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': [], 'previewOnly': True}, AH)
    assert (plain['digest'], plain['offerName']) == (sold['digest'], 'Workshop day'), plain
    stored = json.loads(sql("SELECT jsonb_build_object('model',(SELECT to_jsonb(l)::text FROM kernel_model_locks l WHERE l.tenant=o.tenant AND l.id=o.model_lock_id),'texts',o.parameters->'translations','digest',o.digest) FROM kernel_offers o WHERE o.tenant=:'shop' AND o.id=:'offer';", offer=offer))
    assert 'Workshop' not in stored['model'] and stored['texts']['de']['name'] == 'Werkstatttag' and stored['digest'] != sold['digest'], stored
    assert {locale: shown(NAMED, locale) for locale in ('en-GB', 'de-DE', 'es-ES', 'fr-FR')} == {
        'en-GB': ('Workshop day', 'A day at the bench'), 'de-DE': ('Werkstatttag', 'A day at the bench'),
        'es-ES': ('Workshop day', ''), 'fr-FR': ('Workshop day', 'A day at the bench')}

    # The cart, the order, its invoice and every record of it say what the buyer read, also after the offer has another name.
    german, late = Customer('de-DE'), Customer('de-DE')
    german.put(*studio(sold, german, (1_000, 2_000)))
    late.put(*studio(sold, late, (2_000, 3_000)))
    labels = ['Werkstatttag – Werkbank', 'Werkstatttag – Course access']
    assert [line['label'] for line in german.cart['lineItems']] == labels, german.cart['lineItems']
    order = german.bought(SIMULATED)
    terms = agreement(order)
    renamed = call(COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 1, 'translations': {'de': {'name': 'Tag an der Werkbank'}}}, {**AH, 'x-commerce-locale': 'de-DE'})['offer']
    assert (renamed['version'], renamed['name'], renamed['translations']['en']) == (2, 'Tag an der Werkbank', TEXTS['en']), renamed
    # The merchant reads what each line sells by the name of the product in their language, else in the main one.
    assert [line['productName'] for line in renamed['lines']] == ['Werkbank', 'Course access'], renamed['lines']
    for locale, names in (('en-GB', ['Bench', 'Course access']), ('de-DE', ['Werkbank', 'Course access']), ('fr-FR', ['Bench', 'Course access'])):
        [listed] = [one for one in call(COMMERCE + 'offers', headers={**AH, 'x-commerce-locale': locale})['offers'] if one['id'] == offer]
        assert [line['productName'] for line in listed['lines']] == names, (locale, listed['lines'])
    refused(400, 'The new version changes nothing', COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 2, 'translations': {'de': {'name': 'Tag an der Werkbank'}}}, AH)
    assert shown(NAMED, 'de-DE', at=1)[0] == 'Tag an der Werkbank'
    status, value = late.ready().order()
    assert (status, value['errors'][0]['detail']) == (409, CHANGED), value
    kept = call('/api/merchant/orders/' + order, headers=AH)
    assert [line['label'] for line in kept['lineItems']] == labels and agreement(order) == terms, kept['lineItems']
    invoice = call(f'/api/merchant/orders/{order}/receipts', {'revision': kept['revision'], 'kind': 'invoice', 'locale': 'de', 'requestKey': 'named-' + SUFFIX}, AH)
    with urllib.request.urlopen(urllib.request.Request(SERVERS[0] + invoice['pdfPath'], headers=AH), timeout=60) as response:
        printed = response.read()
    assert b'Werkstatttag' in printed and b'Tag an der Werkbank' not in printed, printed[:2000]
    # The team reads the version that was sold in its own language, not in the one of the buyer; the name it got since changes nothing.
    for locale, name in (('de-DE', 'Werkstatttag'), ('en-GB', TEXTS['en']['name']), ('es-ES', TEXTS['en']['name'])):
        reader = {**AH, 'x-commerce-locale': locale}
        listed = lambda kind: [row for row in call(COMMERCE + f'records/{kind}?limit=50&order={order}', headers=reader)['elements'] if row['orderId'] == order]
        names = {kind: [row['model']['title'] for row in listed(kind)] for kind in ('agreements', 'reservations', 'entitlements')}
        assert names == {kind: [name] for kind in names}, names
        owed = call(COMMERCE + f'orders/{order}/obligations', headers=reader)
        assert owed['model']['title'] == name, owed['model']
    # An access right goes by the line that grants it, for the account and for the token of the cart that bought it.
    held = call('/store-api/commerce/entitlements/' + german.cart['id'], headers=german.headers)['entitlements']
    assert [[row['title'] for row in rows] for rows in (german.records('entitlements'), held)] == [labels[1:]] * 2, held
    assert [[row['model']['title'] for row in german.records(kind)] for kind in ('agreements', 'reservations')] == [['Werkstatttag']] * 2

    # An agreement without an order goes by the offer version it was made on, in the language of the reader.
    call(COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 2, 'translations': {'de': {}, 'en': {'name': 'Bench day'}}}, AH)
    assert shown(NAMED, 'de-DE') == ('Bench day', None), shown(NAMED, 'de-DE')
    published_sale.bind(call, AH, 'by-hand-' + SUFFIX, sold)
    call(COMMERCE + 'offers/revise', {'offerId': offer, 'expectedVersion': 3, 'translations': {'en': {'name': 'Course day'}}}, AH)
    [row] = [row for row in call(COMMERCE + 'records/agreements?limit=50', headers=AH)['elements'] if row['agreementId'] == 'by-hand-' + SUFFIX]
    assert row['model']['title'] == 'Bench day', row

    # The next version of the composition keeps the name until somebody gives it another one, and a withdrawn offer gets none.
    following = published_sale.publish(call, AH, NAMED, parts, version='2.0.0')
    assert offers()[following['id']]['name'] == 'Course day', offers()[following['id']]
    tool('commerce.offers.withdraw', {'offerId': offer, 'expectedVersion': 4})
    refused(409, lambda said: 'withdrawn' in said, COMMERCE + 'models/compile', {
        'rootId': NAMED, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': [], 'translations': TEXTS,
        'reviewedDigest': call(COMMERCE + 'models/compile', {'rootId': NAMED, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': [], 'translations': TEXTS, 'previewOnly': True}, AH)['reviewedDigest']}, AH)
    passed('an offer has a name and a description per language that leave the model as it is; orders, invoices, records and portals keep the name of the sale')
    return following['id']


def named_for_agents(offer):
    """An agent and its client read the same name, in the language they ask in."""
    def ask(name, arguments):
        answer = call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}},
                      {**AH, 'x-commerce-locale': 'de-DE', 'Idempotency-Key': uuid.uuid4().hex})['result']
        assert not answer.get('isError'), answer
        return answer

    revised = ask('commerce.offers.revise', {'offerId': offer, 'expectedVersion': offers()[offer]['version'], 'translations': {'de-DE': {'name': 'Kurstag', 'description': 'Mit Anleitung'}}})
    assert (revised['structuredContent']['offer']['name'], revised['structuredContent']['offer']['description']) == ('Kurstag', 'Mit Anleitung'), revised
    [listed] = [one for one in ask('commerce.offers.list', {})['structuredContent']['offers'] if one['id'] == offer]
    assert listed['name'] == 'Kurstag', listed
    found = ask('eis.discover_offers', {})
    assert found['structuredContent']['result']['offerNames'][offer] == {'name': 'Kurstag', 'description': 'Mit Anleitung'}, found['structuredContent']['result'].get('offerNames')
    part = found['_meta']['ai.veyndo/part']
    assert 'Kurstag' in {one['title'] for one in part.get('items', [part.get('props')])}, part
    quoted = ask('eis.request_quote', {'offerId': offer, 'offerVersion': listed['version'], 'valuationInput': {'selectionKey': offer, 'quantity': 1, 'unitMinor': NET, 'taxBps': 1900, 'currency': 'EUR'}})
    assert quoted['_meta']['ai.veyndo/part']['props']['title'] == 'Kurstag', quoted['_meta']
    passed('an agent names an offer and reads its name in the list, in what the shop offers and in a quote')


def quotes(offer):
    """A quote binds the shop for its time, also after the offer was withdrawn, and not a second longer."""
    call(COMMERCE + 'eis/setup', {
        'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
        'mandates': [{'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}]}, AH)

    def act(verb, args, at=0):
        return answer(COMMERCE + 'eis/execute', {'verb': verb, 'args': args}, {**AH, 'Idempotency-Key': uuid.uuid4().hex}, at=at)

    ask = {'offerId': offer, 'offerVersion': 2, 'valuationInput': {'selectionKey': offer, 'quantity': 1, 'unitMinor': NET, 'taxBps': 1900, 'currency': 'EUR'}}

    def quote(**more):
        status, value = act('request_quote', {**ask, **more})
        assert status == 200, value
        return value['result']['quote']

    asked = time.monotonic()
    kept, lapsing = quote(), quote(ttlSeconds=3)
    assert (kept['totalMinor'], kept['currency']) == (5000, 'EUR'), kept
    tool('commerce.offers.withdraw', {'offerId': offer, 'expectedVersion': 2})
    assert offers()[offer]['state'] == 'withdrawn'
    assert sold_ids(1).isdisjoint({offer}), 'a withdrawn offer is not shown'
    for at in (0, 1):
        late = Buyer(at)
        refused(409, WITHDRAWN, '/store-api/checkout/cart/line-item', {'items': studio(SOLD, late, (13_000 + at * 500, 13_500 + at * 500), version=2)}, late.headers, at=at)
    status, value = act('request_quote', ask, at=1)
    assert status in (404, 409), (status, value)
    status, value = act('commit_agreement', {'quoteId': kept['id']}, at=1)
    assert status == 200 and value['result']['agreement']['state'] == 'active', (status, value)
    time.sleep(max(0, 4 - (time.monotonic() - asked)))
    status, value = act('commit_agreement', {'quoteId': lapsing['id']})
    assert status == 409 and 'expired' in json.dumps(value).lower(), (status, value)
    # Selling again is a new version as well: what was withdrawn stays what it was.
    back = call(COMMERCE + 'offers/revise', {'offerId': offer}, AH, at=1)['offer']
    assert (back['state'], back['version'], [one['onSale'] for one in back['versions']]) == ('on_sale', 3, [True, False, False]), back
    foreign = call(COMMERCE + 'offers', headers=OTHERS)['offers']
    assert offer not in {one['id'] for one in foreign}
    call(COMMERCE + 'offers/withdraw', {'offerId': offer, 'expectedVersion': 3}, OTHERS, expected=404)
    assert offers()[offer]['state'] == 'on_sale'
    passed('a withdrawn offer sells nothing new, its quotes hold until they lapse, and another shop neither sees nor ends it')


def sold_ids(at):
    return {one['offer']['id'] for one in call('/store-api/commerce/models', headers={'x-tenant': SHOP}, at=at)['models'] if one.get('offer')}


def allocation(held):
    return json.loads(sql("""SELECT jsonb_build_object('row', c.state, 'order', c.order_id, 'cart', c.cart_id IS NOT NULL, 'visitor', c.visitor IS NOT NULL,
        'kernel', (SELECT k.state FROM kernel_allocations k WHERE k.tenant=c.tenant AND k.id=c.id))
        FROM capacity_allocations c WHERE c.tenant=:'shop' AND c.id=:'held';""", held=held))


def holds(sold):
    """A hold belongs to one cart, becomes one order, has a limit and ends with the cart or its time."""
    window = (20_000, 21_000)
    mine, stranger = Buyer(), Buyer(1)
    room, right = studio(sold, mine, window, version=3)
    held = room['offer']['subject']['id'].removeprefix('alloc:')
    stranger.hold(window, expected=409)
    assert stranger.free(held) is False and allocation(held)['row'] == 'committed'
    status, value = stranger.put(room, right).ready().order()
    assert status == 409 and allocation(held) == {'row': 'committed', 'order': None, 'cart': True, 'visitor': True, 'kernel': 'held'}, (status, value)
    # The same cart ordered twice at the same moment, once per process.
    mine.put(room, right).ready(SIMULATED)
    results = at_once([lambda at=at: mine.order(at) for at in (0, 1, 0, 1)])
    placed = {value['id'] for status, value in results if status == 200}
    assert len(placed) == 1 and {status for status, _ in results} <= {200, 409}, results
    [order] = placed
    assert allocation(held) == {'row': 'committed', 'order': order, 'cart': True, 'visitor': False, 'kernel': 'committed'}, allocation(held)
    refused(409, 'This cart is not open any more; start a new one', HOLDS + 'release', {'id': held}, mine.headers)
    assert allocation(held)['order'] == order and allocation(held)['kernel'] == 'committed'

    # Taking the line out of the cart, and the end of the cart, free the window for the next visitor.
    window = (21_000, 22_000)
    first = Buyer()
    items = studio(sold, first, window, version=3)
    first.put(*items)
    first('/store-api/checkout/cart', {'revision': first.cart['revision'], 'items': []}, method='PUT')
    second = Buyer(1)
    items = studio(sold, second, window, version=3)
    held = items[0]['offer']['subject']['id'].removeprefix('alloc:')
    second(f"/ucp/v1/checkout-sessions/{second.cart['id']}/cancel", {})
    assert allocation(held)['row'] == allocation(held)['kernel'] == 'released', allocation(held)
    passed('a hold is ordered once and only by its cart; a visitor can neither use nor free the hold of another, and it ends with the cart')

    # One cart, and one visitor over all carts, hold a part of the shop's capacity only.
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'hall', 'totalCapacity': 5000, 'unit': 'place'}, AH)
    keen = [Buyer(at % 2, '9.9.9.9') for at in range(4)]
    for number in range(20):
        keen[0].hold((number, number + 1), 'hall')
    refused(409, lambda said: said.startswith('One cart or buyer can hold 20 reservations and 100 places'), HOLDS + 'reserve',
            {'resourceKey': 'hall', 'startsAt': 50, 'endsAt': 51, 'quantity': 1}, keen[0].headers)
    refused(409, lambda said: said.startswith('One cart or buyer'), HOLDS + 'reserve', {'resourceKey': 'hall', 'startsAt': 50, 'endsAt': 51, 'quantity': 101}, keen[1].headers)
    places = lambda: int(sql("SELECT coalesce(sum(quantity),0) FROM capacity_allocations WHERE tenant=:'shop' AND resource_key='hall' AND state<>'released';"))
    for buyer in keen[1:3]:
        buyer.hold((60, 61), 'hall', 100)
    left = 300 - places()
    assert left == 80, left
    refused(409, lambda said: said.startswith('One visitor can hold 60 reservations and 300 places'), HOLDS + 'reserve',
            {'resourceKey': 'hall', 'startsAt': 60, 'endsAt': 61, 'quantity': left + 1}, keen[3].headers)
    results = at_once([lambda n=n: answer(HOLDS + 'reserve', {'resourceKey': 'hall', 'startsAt': 70 + n, 'endsAt': 71 + n, 'quantity': left}, keen[3].headers, at=n % 2) for n in range(4)])
    assert sorted(status for status, _ in results) == [200, 409, 409, 409] and places() == 300, results
    passed('a cart holds at most 20 windows and 100 places, a visitor 60 and 300 over all carts, also when several requests come at once')

    # A time no calendar shows is refused in words, whichever end it is.
    for window in ((0, 2**63 - 1), (-2**63, 1), (-1, 1), (0, 253_402_300_800)):
        refused(400, 'A time must lie between the years 1970 and 9999, given in seconds', HOLDS + 'reserve',
                {'resourceKey': 'hall', 'startsAt': window[0], 'endsAt': window[1], 'quantity': 1}, Buyer().headers)

    # The time of a hold ends on every process at once; the worker frees the rest. One an earlier release stored ends as well.
    window = (22_000, 23_000)
    slow, waiting = Buyer(), Buyer(1)
    items = studio(sold, slow, window, version=3)
    slow.put(*items).ready()
    held = items[0]['offer']['subject']['id'].removeprefix('alloc:')
    waiting.hold(window, expected=409)
    sql("UPDATE capacity_allocations SET expires_at=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'held';", held=held)
    taken = waiting.hold(window)['id']
    assert allocation(held)['kernel'] == 'released' and allocation(taken)['kernel'] == 'held'
    status, value = slow.order()
    assert status == 409, value
    earlier = uuid.uuid4().hex
    sql("""INSERT INTO capacity_allocations(tenant,id,resource_key,order_id,starts_at,ends_at,quantity,state) VALUES(:'shop',:'earlier',:'room',NULL,30000,31000,1,'committed');""", earlier=earlier, room=ROOM)
    ends = float(sql("SELECT extract(epoch FROM expires_at-now()) FROM capacity_allocations WHERE tenant=:'shop' AND id=:'earlier';", earlier=earlier))
    assert 86_000 < ends <= 86_400, ends
    waiting.hold((30_000, 31_000), expected=409)
    sql("UPDATE capacity_allocations SET expires_at=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'earlier';", earlier=earlier)
    waiting.hold((30_000, 31_000))
    passed('a hold ends after a day on both processes, one stored by an earlier release too')


def left_alone():
    """A hold that is over on a resource nobody asks for again, behind one the worker cannot free: its ID belongs to goods of an order."""
    sku = product('Kept by its order')
    order = Buyer().put(goods(sku)).bought()
    sql("""INSERT INTO capacity_allocations(tenant,id,resource_key,starts_at,ends_at,quantity,state,expires_at)
        VALUES(:'shop',:'held','a-broken-room',1000,2000,1,'committed',now()-interval '1 second');""", held=f'stock:{order}:{sku}')
    call(COMMERCE + 'capacity/pools', {'resourceKey': 'quiet-room', 'totalCapacity': 1, 'unit': 'slot'}, AH)
    held = Buyer().hold((1000, 2000), 'quiet-room')['id']
    sql("UPDATE capacity_allocations SET expires_at=now()-interval '1 second' WHERE tenant=:'shop' AND id=:'held';", held=held)
    return held


def one_wins(buyers, text):
    results = at_once([buyer.order for buyer in buyers])
    won = [value for status, value in results if status == 200]
    lost = [(status, value['errors'][0]['detail']) for status, value in results if status != 200]
    assert len(won) == 1 and set(lost) == {(409, text)}, results
    return won[0]['id']


def last_ones(sold):
    """The last piece and the last window, wanted by eight buyers on two processes."""
    for turn in range(3):
        sku = product('Last piece', stock=1)
        buyers = [Buyer(at % 2).put(goods(sku)).ready() for at in range(8)]
        order = one_wins(buyers, 'Insufficient stock')
        assert stock(sku) == (0, 0, 1), (order, stock(sku))
    passed('eight parallel orders on two processes sell the last piece once; the product and the kernel agree on what is left')

    for turn in range(3):
        window = (40_000 + turn * 1000, 41_000 + turn * 1000)
        buyers = [Buyer(at % 2) for at in range(8)]
        results = at_once([lambda b=b: answer(HOLDS + 'reserve', {'resourceKey': ROOM, 'startsAt': window[0], 'endsAt': window[1], 'quantity': 1}, b.headers, at=b.at) for b in buyers])
        assert sorted(status for status, _ in results) == [200] + [409] * 7, results
        booked = [Buyer(at % 2).put(published_sale.builtin_line(SHOP, SLOT, CARRIERS[SLOT], window=window)).ready() for at in range(8)]
        order = one_wins(booked, FULL)
        assert sql("SELECT count(*) FROM kernel_allocations k JOIN capacity_allocations c ON c.tenant=k.tenant AND c.id=k.id WHERE k.tenant=:'shop' AND c.order_id=:'order' AND k.state='committed';", order=order) == '1'
    passed('the last window goes to one of eight carts that reserve it and to one of eight orders that book it')


def stock(sku):
    """What the product says is left, what the kernel's books say, and how many orders hold some."""
    counted = sql("""SELECT jsonb_build_array(p.stock, k.capacity-coalesce(sum(a.quantity),0), count(a.id))
        FROM products p JOIN kernel_resource_pools k ON k.tenant=p.tenant AND k.resource_id=p.id AND k.kind='product'
        LEFT JOIN kernel_allocations a ON a.tenant=k.tenant AND a.pool_id=k.id AND a.state<>'released'
        WHERE p.tenant=:'shop' AND p.id=:'sku' GROUP BY p.stock,k.capacity;""", sku=sku)
    assert counted, f'the kernel has no pool for product {sku}'
    return tuple(json.loads(counted))


def stock_books():
    """Every movement of a product's stock reaches the kernel; what an earlier release writes is found and taken over."""
    sku = product('Counted goods', stock=10)
    orders = [Buyer(at % 2).put(goods(sku, 2)).bought() for at in range(3)]
    assert stock(sku) == (4, 4, 3)
    cancel = lambda order: call(f'/api/merchant/orders/{order}/transition', {'kind': 'order', 'state': 'cancelled', 'revision': call('/api/merchant/orders/' + order, headers=AH)['revision']}, AH, at=1)
    cancel(orders[0])
    assert stock(sku) == (6, 6, 2)
    path = '/api/merchant/products/' + sku
    # A count by the merchant changes how much there is, not what orders hold, and needs the revision it was read at.
    counted = call(path, headers=AH)
    for shown in ('id', 'channels'):
        counted.pop(shown, None)
    counted['catalog']['salesChannelIds'] = ['default']
    texts = copy.deepcopy(counted)
    counted['commerce']['stock'] = 20
    call(path, counted, AH, method='PUT', at=1)
    assert stock(sku) == (20, 20, 2)
    call(path, counted, AH, expected=409, method='PUT')
    # An edit that names no stock keeps the one of now.
    del texts['commerce']['stock']
    texts['translations']['en']['description'] = 'Counted twice'
    saved = call(path, headers=AH)
    call(path, {**texts, 'revision': saved['revision'], 'contentRevision': saved['contentRevision']}, AH, method='PUT')
    assert stock(sku) == (20, 20, 2)
    state = call(COMMERCE + 'authority', headers=AH)
    assert state['stock']['differing'] == [] and state['stock']['compared'] >= 1, state['stock']

    # An earlier release takes and counts stock without the kernel.
    sql("UPDATE products SET stock=stock-3,revision=revision+1 WHERE tenant=:'shop' AND id=:'sku';", sku=sku)
    state = call(COMMERCE + 'authority', headers=AH)
    assert [one['product'] for one in state['stock']['differing']] == [sku] and state['complete'] is False, state
    assert [(one['kind'], one['examples']) for one in state['missing']] == [('stockLevels', [sku])], state['missing']
    after = call(COMMERCE + 'authority/take-over', {}, AH, at=1)
    assert (after['complete'], after['taken'], after['refused']) == (True, 1, []) and stock(sku) == (17, 17, 2), (after, stock(sku))
    cancel(orders[1])
    assert stock(sku) == (19, 19, 1)

    # It cancels an order of this release as well: the goods are back, but the kernel still holds them for the order.
    left = Buyer().put(goods(sku, 3)).bought()
    assert stock(sku) == (16, 16, 2)
    sql("""BEGIN; UPDATE order_inventory_reservations SET released_at=now() WHERE tenant=:'shop' AND order_id=:'left';
        UPDATE products SET stock=stock+3,revision=revision+1 WHERE tenant=:'shop' AND id=:'sku';
        UPDATE orders SET data=jsonb_set(data,'{state}','"cancelled"') WHERE tenant=:'shop' AND id=:'left'; COMMIT;""", left=left, sku=sku)
    settled([('stock', [left]), ('stockLevels', [sku])])
    assert stock(sku) == (19, 19, 1), stock(sku)
    # An allocation that is gone although its order still has the goods is taken again.
    sql("UPDATE kernel_allocations SET state='released' WHERE tenant=:'shop' AND id=:'held';", held=f'stock:{orders[2]}:{sku}')
    settled([('stock', [orders[2]]), ('stockLevels', [sku])])
    assert stock(sku) == (19, 19, 1), stock(sku)
    sql("UPDATE products SET stock=stock-1,revision=revision+1 WHERE tenant=:'shop' AND id=:'sku';", sku=sku)
    settled([('stockLevels', [sku])])
    cancel(orders[2])
    assert stock(sku) == (20, 20, 0), stock(sku)
    passed('orders, cancellations and counts move the product and the kernel together; a difference is listed and settled')


def settled(expected):
    """The list names exactly this, the rule stays off until it is taken over, and afterwards nothing is left."""
    path = COMMERCE + 'authority'
    state = call(path, headers=AH)
    assert [(one['kind'], one['examples']) for one in state['missing']] == expected and not state['complete'], state
    refused(409, INCOMPLETE, path, {'strict': True}, AH, 'PUT')
    after = call(path + '/take-over', {}, AH, at=1)
    assert (after['complete'], after['taken'], after['refused']) == (True, 1, []), after
    assert call(path, {'strict': True}, AH, method='PUT')['complete'] is True


def only_orders_take_goods():
    """The pool of a product follows its orders. Nobody reserves, frees or resizes it as if it were a room."""
    sku = product('Not for rent', stock=10)
    order = Buyer().put(goods(sku, 2)).bought()
    pool, held = 'stock:' + sku, f'stock:{order}:{sku}'
    call(COMMERCE + 'eis/setup', {
        'principals': [{'id': 'buyer', 'partyRef': 'guest-buyer', 'displayKind': 'guest', 'active': True}],
        'mandates': [{'id': 'm-guest', 'principalId': 'buyer', 'role': 'guest', 'allowedActions': ['reserve_allocation'], 'active': True}]}, AH)

    def reserve(route, headers, at=0, **more):
        return answer(route + 'eis/execute', {'verb': 'reserve_allocation', 'args': {'poolId': pool, 'quantity': 3, 'ttlSeconds': 600, **more}},
                      {**headers, 'Idempotency-Key': uuid.uuid4().hex}, at=at)

    guest = lambda **more: reserve('/store-api/commerce/', {'x-tenant': SHOP}, **more)
    for status, value in (guest(), reserve(COMMERCE, AH, at=1)):
        assert (status, value['errors'][0]['detail']) == (409, ORDERS_ONLY), (status, value)
    for at in (0, 1):
        refused(409, ORDERS_ONLY, COMMERCE + 'capacity/release', {'id': held}, AH, at=at)
    for one in ({'id': pool, 'owner': 'merchant', 'kind': 'room'}, {'id': 'pool:other', 'owner': 'catalog', 'kind': 'product'}):
        refused(409, ORDERS_ONLY, COMMERCE + 'eis/setup', {'pools': [{**one, 'resourceId': sku, 'capacity': 99, 'unit': 'unit'}]}, AH)
    assert stock(sku) == (8, 8, 1), stock(sku)
    offered = json.dumps(answer(COMMERCE + 'eis/execute', {'verb': 'inspect_action_space', 'args': {}}, {**AH, 'Idempotency-Key': uuid.uuid4().hex})[1])
    assert 'pool:hall' in offered and pool not in offered, 'the pools somebody can reserve from'
    passed('goods are taken and given back by orders only, whoever asks and whichever way')

    # Visitors without an account share one limit, also when they ask two processes at the same moment.
    many = at_once([lambda n=n: guest(at=n % 2, poolId='pool:hall', quantity=60, slotStartSecs=5000 + n, slotEndSecs=5001 + n) for n in range(12)])
    assert sorted(status for status, _ in many) == [200] * 5 + [409] * 7, many
    held = int(sql("SELECT sum(quantity) FROM kernel_allocations WHERE tenant=:'shop' AND holder_principal_id='buyer' AND state='held';"))
    assert held == 300, held
    status, value = guest(poolId='pool:hall', quantity=1, slotStartSecs=0, slotEndSecs=2**63 - 1)
    assert status == 400, (status, value)
    passed('visitors without an account hold at most 300 places together, also when several requests come at once')


def rule():
    """A new shop writes on agreements only; one that does not learns what is missing before it switches."""
    path, rental = COMMERCE + 'authority', {'id': 'lent-' + SUFFIX, 'orderId': 'by-phone-' + SUFFIX, 'resourceKey': LOAN, 'depositMinor': 5000}
    state = call(path, headers=AH)
    assert (state['strict'], state['forced'], state['complete'], state['missing']) == (True, False, True, []), state
    coming = int(time.time()) + 864_000
    writes = [
        (COMMERCE + 'rentals', rental),
        (COMMERCE + 'entitlements', {'orderId': rental['orderId'], 'subjectId': 'club', 'holderId': 'club', 'paid': False}),
        (COMMERCE + 'capacity/reserve', {'orderId': rental['orderId'], 'resourceKey': ROOM, 'startsAt': coming, 'endsAt': coming + 3600, 'quantity': 1}),
    ]
    for at in (0, 1):
        for target, body in writes:
            refused(409, UNCOVERED, target, body, AH, at=at)
    assert call(path, headers=AH) == state

    off = call(path, {'strict': False}, AH, method='PUT')
    assert off['strict'] is False
    for target, body in writes:
        call(target, body, AH, at=1)
    missing = tool('commerce.authority.check', {})
    assert {one['kind']: (one['count'], one['examples']) for one in missing['missing']} == dict.fromkeys(('rentals', 'access', 'reservations'), (1, [rental['orderId']])), missing
    refused(409, INCOMPLETE, path, {'strict': True}, AH, 'PUT')
    # Nothing the shop stored says what was agreed by phone, so taking over leaves it on the list.
    assert call(path + '/take-over', {}, AH)['complete'] is False
    published_sale.bind(lambda *a, **k: call(*a, **k), AH, rental['orderId'], SOLD)
    assert call(path + '/take-over', {}, AH)['complete'] is True
    assert call(path, {'strict': True}, AH, method='PUT', at=1)['strict'] is True
    refused(409, UNCOVERED, COMMERCE + 'rentals', {**rental, 'id': 'late-' + SUFFIX, 'orderId': 'nobody'}, AH)
    # A shop an earlier release registered has no agreements to rely on; it starts without the rule.
    query("INSERT INTO commerce_write_authority(tenant,strict) VALUES(:'other',false);", other=OTHER)
    assert call(path, headers=OTHERS)['strict'] is False and call(path, headers=AH)['strict'] is True
    passed('a new shop writes on agreements only; another one gets the list of what is missing, takes it over and then switches')


def failures():
    """An error of the server is one, with a text that tells the caller nothing about its inside."""
    sql("""CREATE FUNCTION fixture_fails() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'secret detail of the database'; END $$;
        CREATE TRIGGER fixture_fails BEFORE INSERT ON kernel_allocations FOR EACH ROW WHEN (NEW.tenant = '%s') EXECUTE FUNCTION fixture_fails();
        CREATE TRIGGER fixture_fails BEFORE INSERT ON kernel_offers FOR EACH ROW WHEN (NEW.tenant = '%s') EXECUTE FUNCTION fixture_fails();""" % (SHOP, SHOP))
    try:
        buyer = Buyer()
        tries = [(HOLDS + 'reserve', {'resourceKey': ROOM, 'startsAt': 60_000, 'endsAt': 61_000, 'quantity': 1}, buyer.headers),
                 (COMMERCE + 'capacity/reserve', {'resourceKey': ROOM, 'startsAt': 60_000, 'endsAt': 61_000, 'quantity': 1}, AH),
                 (COMMERCE + 'offers/revise', {'offerId': SOLD['id'], 'expectedVersion': 3, 'unitMinor': NET + 1}, AH)]
        for path, body, headers in tries:
            status, value = answer(path, body, headers)
            assert status == 500 and 'secret' not in json.dumps(value) and 'kernel_' not in json.dumps(value), (path, status, value)
            assert value['errors'][0]['detail'], value
    finally:
        sql("DROP TRIGGER fixture_fails ON kernel_allocations; DROP TRIGGER fixture_fails ON kernel_offers; DROP FUNCTION fixture_fails();")
    assert offers()[SOLD['id']]['version'] == 3
    call(COMMERCE + 'capacity/reserve', {'resourceKey': ROOM, 'startsAt': 9, 'endsAt': 8, 'quantity': 1}, AH, expected=400)
    passed('an internal error answers 500 without its cause, a conflict 409 and a wrong request 400')


def kernel_server():
    """The standalone kernel server trusts what a request says about itself, so others reach it only with its token."""
    binary = ROOT / 'target/debug/veyndo-kernel'
    env = {key: value for key, value in os.environ.items() if key != 'KERNEL_ACCESS_TOKEN'}

    def run(address, token=None):
        return subprocess.Popen([str(binary)], cwd=ROOT, env={**env, 'KERNEL_BIND_ADDR': address, **({'KERNEL_ACCESS_TOKEN': token} if token else {})},
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)

    for token in (None, 'short'):
        process = run(f'0.0.0.0:{free_port()}', token)
        try:
            _, said = process.communicate(timeout=30)
        except subprocess.TimeoutExpired:
            raise AssertionError(f'the kernel server serves an address others can reach with the token {token!r}') from None
        finally:
            stop(process)
        assert process.returncode == 2 and 'KERNEL_ACCESS_TOKEN' in said, (token, process.returncode, said)
    port = free_port()
    process = run(f'0.0.0.0:{port}', TOKEN)

    def asked(headers):
        try:
            with urllib.request.urlopen(urllib.request.Request(f'http://127.0.0.1:{port}/kernel/stats', headers=headers), timeout=5) as response:
                return response.status
        except urllib.error.HTTPError as error:
            error.close()
            return error.code
    try:
        await_ready(process, lambda: asked({}))
        status = asked({})
        assert status == 401 and asked({'Authorization': 'Bearer other'}) == 401, status
        assert asked({'Authorization': 'Bearer ' + TOKEN}) != 401
    finally:
        stop(process)
    passed('the standalone kernel server starts on an address others can reach only with a token and asks every request for it')


def access_line(sold):
    [line] = [one['lineId'] for one in sold['offerPlan']['lines'] if one['commitment'] == 'grant_access']
    return line


# The net price of the offer whose products cost 50.00 including 19 percent tax.
NET = 4202
SOLD, CARRIERS = {}, {}


def verify():
    for shop, headers in ((SHOP, AH), (OTHER, OTHERS)):
        owner = call('/api/auth/register', {'workspaceId': shop, 'workspaceName': 'Published offers', 'name': 'Owner', 'email': shop + '@example.test', 'password': PASSWORD})
        headers['Authorization'] = 'Bearer ' + owner['token']
    settings = call('/api/merchant/commerce', headers=AH)
    for method in settings['data']['payments']:
        if method['id'] in (MANUAL, SIMULATED):
            method['active'] = True
    call('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, AH, method='PUT')
    for resource in (ROOM, SLOT, LOAN):
        call(COMMERCE + 'capacity/pools', {'resourceKey': resource, 'totalCapacity': 1, 'unit': 'slot'}, AH)
    for profile in (SLOT, LOAN):
        CARRIERS[profile] = product('Sold as ' + profile, number=published_sale.number(profile))
    only_what_can_be_bought()
    SOLD.update(published_sale.publish(call, AH, 'studio-day', [
        published_sale.part(SLOT, product('A day in the studio'), ROOM), published_sale.part(ACCESS, product('Course access'))]))
    lines(SOLD)
    access(SOLD)
    several_units()
    on_its_own()
    only_with_a_time()
    keeps_its_quantity()
    says_what_was_agreed()
    # Receipts name the seller.
    call('/api/settings/master-data', {'revision': 0, 'data': {'name': 'Synthetic Seller', 'address': 'Seller Road 1', 'taxId': 'TEST', 'email': 'seller@example.test'}}, AH, method='PUT')
    sends_only_what_travels()
    named_by_protocols(SOLD)
    forgotten = left_alone()
    quotes(versions(SOLD))
    named_for_agents(named_offer())
    holds(SOLD)
    last_ones(SOLD)
    stock_books()
    only_orders_take_goods()
    rule()
    failures()
    kernel_server()
    deadline = time.monotonic() + 90
    while allocation(forgotten)['kernel'] != 'released':
        assert time.monotonic() < deadline, 'nobody freed the hold that is over'
        time.sleep(1)
    passed('a hold that is over is freed in the kernel without another request')
    history = rebuild(SHOP)
    assert not differences(history) and history['kernel_offers']['stored'] >= 3, differences(history)
    passed('the history of the shop rebuilds every kernel row, offers and stock included')


def main():
    logs = [artifact_path(f'published-offers-{at}.log').open('w') for at in (0, 1)]
    running = []
    try:
        for url, log in zip(SERVERS, logs):
            running.append(serve({**os.environ, 'TRUSTED_PROXY_IPS': '127.0.0.1', 'BASE_URL': url, 'BIND_ADDR': url.removeprefix('http://')}, url, log))
        verify()
    finally:
        for server in running:
            stop(server)
        for log in logs:
            log.close()


if __name__ == '__main__':
    main()
