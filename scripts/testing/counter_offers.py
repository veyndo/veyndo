"""A cashier sells a published offer at the counter: the register's own catalogue names its products, a time is held for the open sale, and the whole offer becomes one order on one agreement of the version on sale."""
import uuid

from testing import published_sale

COMMERCE = '/api/merchant/commerce/'
WINDOW = (1813312800, 1813341600)


def product(call, owner, label):
    """A product of its own at 25.00 with five pieces in stock."""
    sku = str(uuid.uuid4())
    call('/api/merchant/products', {
        'id': sku, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': f'C-{sku[:8]}', 'options': {}, 'categoryIds': []},
        'commerce': {'price': 25.0, 'taxRate': 19, 'stock': 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                     'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'en': {'name': label, 'description': label}}}, owner)
    return sku


def verify(call, command, owner, cashier, foreign):
    """`call(path, body, headers, status=)` and `command(operation, body, headers, status=)` belong to the suite; `cashier` may sell but not configure."""
    tenant, tag = owner['x-tenant'], uuid.uuid4().hex[:8]
    lift = f'lift-{tag}'

    call(COMMERCE + 'capacity/pools', {'resourceKey': lift, 'totalCapacity': 1, 'unit': 'device'}, owner)
    rented, access = product(call, owner, 'Lift for a day'), product(call, owner, 'Workshop access')
    sold = published_sale.publish(call, owner, f'day-{tag}', [
        published_sale.part(published_sale.LOAN, rented, lift), published_sale.part(published_sale.ACCESS, access)])

    def open_sale():
        return command('create', headers=cashier)['cart']

    def hold_for(cart, status=200):
        return lambda _call, _buyer, resource, window, quantity: call(COMMERCE + 'capacity/reserve', {
            'resourceKey': resource, 'startsAt': window[0], 'endsAt': window[1], 'quantity': quantity, 'cartId': cart['id']}, cashier, status=status)

    def lines(cart):
        """The lines of the offer as the register names them."""
        made = published_sale.cart_lines(call, None, tenant, sold, WINDOW, hold=hold_for(cart))
        return [{'id': line.pop('referencedId'), **line} for line in made]

    def complete(cart, status=200):
        total = cart['price']['totalMinor']
        return command('complete', {'cartToken': cart['token'], 'revision': cart['revision'], 'requestKey': f"offer-{tag}-{cart['revision']}",
                                    'totalMinor': total, 'tenderMinor': total}, cashier, status=status)

    cart = open_sale()
    # The products of the offer in the prices of this sale, and none that another shop asks for.
    wanted = {'cartToken': cart['token'], 'productIds': [rented, access]}
    assert {row['id'] for row in command('catalog', wanted, cashier)['elements']} == {rented, access}
    command('catalog', {'productIds': [rented]}, foreign, status=404)
    offer = lines(cart)
    # Half an offer is not for sale, at the counter as little as in the shop; the rest joins the same sale.
    cart = command('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'add': offer[:1]}, cashier)
    complete(cart, status=409)
    cart = command('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'add': offer[1:]}, cashier)
    assert {(line['offer']['offerId'], line['offer']['offerVersion']) for line in cart['lineItems']} == {(sold['id'], 1)}, cart['lineItems']
    assert len(cart['lineItems']) == 2 and cart['price']['totalMinor'] == '5000', cart['price']
    # The only lift is held for this sale; another sale of the same cashier cannot take the time.
    other = open_sale()
    hold_for(other, status=409)(None, None, lift, WINDOW, 1)
    # An offer composed of several models is a sale of its own. Goods beside it wait for the next sale, and this one keeps its lines.
    both = [{'id': line['referencedId'], 'quantity': 1} for line in cart['lineItems']]
    lamp = {'id': 'lamp', 'quantity': 1}
    for beside in ({'items': [*both, lamp]}, {'add': [lamp]}):
        refused = command('replace', {'cartToken': cart['token'], 'revision': cart['revision'], **beside}, cashier, status=409)
        assert 'ordered on its own' in refused['errors'][0]['detail'], refused
    held = command('cart', {'cartToken': cart['token']}, cashier)
    assert held['revision'] == cart['revision'] and held['lineItems'] == cart['lineItems'], held['lineItems']
    cart = command('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': both}, cashier)
    assert sum('offer' in line for line in cart['lineItems']) == 2 == len(cart['lineItems']), cart['lineItems']
    order = complete(cart)
    assert order['channel'] == 'pos' and order['payment']['state'] == 'paid', order['payment']

    # Its lift is handed over at the counter and its access is granted, so no step of the order is about a parcel.
    flow = call(f"/api/merchant/orders/{order['id']}", None, owner)['workflow']
    assert flow['atRegister'] and [step for step in flow['actions'] if step['kind'] == 'delivery'] == [], flow['actions']

    def records(kind):
        return call(f"{COMMERCE}records/{kind}?order={order['id']}", None, owner)['elements']
    agreements = records('agreements')
    assert [(a['modelId'], a['modelVersion'], a['status']) for a in agreements] == [(sold['modelId'], '1.0.0', 'open')], agreements
    assert [(r['resourceKey'], r['state'], r['startsAt'], r['dueAt']) for r in records('rentals')] == [(lift, 'reserved', *WINDOW)]
    # A sale at the counter is paid at once, so the access begins with it.
    assert [(e['orderId'], e['state']) for e in records('entitlements')] == [(order['id'], 'active')], records('entitlements')
    print('PASS a cashier sells a published offer with its held time and access right as one order on one agreement, whole or not at all')
