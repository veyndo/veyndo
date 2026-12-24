"""Nord Atelier while it sells: storefront, checkout, orders, customers, a register, buying companies, reports, visitors and a supplier."""
import secrets
import uuid
from concurrent.futures import ThreadPoolExecutor

from testing.handbook.people import BUYERS, COMPANY, Shopkeeper, address, mail

CATALOGUE = True
BASKETS = [[('coat', 1), ('scarf', 1)], [('knit-s', 1)], [('bag', 1)], [('shirt', 1), ('trousers', 1)], [('sneakers-39', 1)], [('dress', 1)],
           [('tee', 2), ('jeans', 1)], [('blazer', 1)], [('skirt', 1), ('knit', 1)], [('scarf', 1), ('tee-s', 1)], [('coat-l', 1)], [('bag', 1), ('shirt-s', 1)],
           [('jeans-l', 1)]]
# How many orders each week had, the current one first; the reports compare the last ninety days with the ninety before.
WEEKS = [5, 2, 3, 2, 3, 2, 2, 1, 2, 2, 1, 2, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 1, 1, 1]
# How a consenting visitor came, what they looked at and how far they went.
VISITS = [('desktop', 'Chrome', 'search.example.test', ['coat', 'blazer'], 'ordered'), ('mobile', 'Safari', 'magazine.example.test', ['knit'], 'viewed'),
          ('mobile', 'Safari', 'magazine.example.test', ['coat', 'scarf'], 'added'), ('desktop', 'Firefox', 'search.example.test', ['bag'], 'started'),
          ('mobile', 'Chrome', 'search.example.test', ['dress', 'coat'], 'viewed'), ('tablet', 'Safari', None, ['trousers', 'shirt'], 'started'),
          ('desktop', 'Edge', None, ['sneakers'], 'viewed'), ('mobile', 'Chrome', 'search.example.test', ['coat'], 'added'),
          ('desktop', 'Chrome', 'magazine.example.test', ['bag', 'scarf'], 'ordered'), ('mobile', 'Safari', None, ['tee', 'jeans'], 'started')]
BROWSERS = {'Chrome': 'Chrome/143 Safari/537', 'Safari': 'Version/26 Safari/605', 'Firefox': 'Firefox/146', 'Edge': 'Chrome/143 Safari/537 Edg/143'}


def names(english, german):
    return {'en-GB': english, 'de-DE': german}


def accounts(shop):
    """An account for every buyer, two of them for a company; the buyer of the demo catalogue gets a name of this story."""
    def one(number):
        person = BUYERS[number]
        home, login = address(person), {'email': mail(person), 'password': secrets.token_urlsafe(18)}
        shop.call('/store-api/account/register', {**login, **{key: home[key] for key in ('name', 'firstName', 'lastName')},
                                                  'billingAddress': home, 'shippingAddress': home}, shop.public)
        saved = shop.call('/api/merchant/customers/' + login['email'])
        company = {3: 'Brandt Interiors', 5: 'Meyer & Partner'}.get(number, '')
        profile = {**saved['profile'], 'phoneNumber': f'+49 30 23125 {number}42', 'birthday': f'19{84 + number}-0{number + 2}-1{number}'}
        shop.call('/api/merchant/customers/' + login['email'], {'revision': saved['revision'], 'profile': profile, 'company': company, 'active': True,
                                                                'customerGroup': 'business' if company else 'consumer'}, method='PUT')
        # An edit by the shop ends the sessions of the customer, so they sign in after it.
        visitor = {**shop.public, 'sw-context-token': shop.call('/store-api/checkout/cart', {}, shop.public)['token']}
        return login['email'], {**shop.public, 'x-customer-token': shop.call('/store-api/account/login', login, visitor)['customerToken']}
    with ThreadPoolExecutor(6) as pool:
        signed_in = dict(pool.map(one, range(len(BUYERS))))
    demo = shop.call('/api/merchant/customers/buyer@example.test')
    shop.call('/api/merchant/customers/buyer@example.test', {
        'revision': demo['revision'], 'profile': {**demo['profile'], 'firstName': 'Theo', 'lastName': 'Lindberg', 'name': 'Theo Lindberg'}, 'company': 'Lindberg Studio',
        'active': True, 'customerGroup': 'business'}, method='PUT')
    clara = BUYERS[0]
    office = {**address(clara), 'company': 'Winter Architects', 'street': 'Speicherweg 9', 'postalCode': '00110'}
    shop.call('/store-api/account/addresses', {'address': office}, signed_in[mail(clara)])
    return signed_in


def move(shop, order, *steps):
    """Takes an order through steps of its workflow, each a kind and the state it reaches."""
    for kind, state in steps:
        parcel = {'trackingCode': 'NA-' + order['id'][:8].upper()} if state == 'shipped' else {}
        order = shop.call(f"/api/merchant/orders/{order['id']}/transition", {'revision': order['revision'], 'kind': kind, 'state': state, **parcel})


DONE = [('order', 'in_progress'), ('payment', 'paid'), ('delivery', 'shipped'), ('delivery', 'delivered'), ('order', 'completed')]


def sell(shop, signed_in):
    """Orders of half a year; the newest stand at different steps, the older ones are done. Returns each order with its age in hours."""
    due = [(week, turn) for week, count in enumerate(WEEKS) for turn in range(count)]

    def one(number):
        week, turn = due[number]
        person = BUYERS[(number * 5 + week) % len(BUYERS)]
        order = shop.order(person, BASKETS[(number * 3 + week) % len(BASKETS)], headers=signed_in[mail(person)])
        hours = week * 168 + turn * 21
        move(shop, order, *DONE[:len(DONE) if hours > 80 else (0, 2, 3, 4)[turn]])
        return order, hours
    with ThreadPoolExecutor(6) as pool:
        return list(pool.map(one, range(len(due))))


def spread(shop, placed):
    """Gives every order the age it has in the story; the API only places orders of this moment."""
    values = ','.join(f"('{order}',{hours})" for order, hours in placed)
    shop.host.sql(f"""UPDATE orders SET created_at=created_at-make_interval(hours=>moved.hours,mins=>moved.hours%47) FROM (VALUES {values}) moved(id,hours)
        WHERE orders.id=moved.id AND tenant=:'shop';""", shop=shop.id)


def give_back(shop, order, visitor):
    """A buyer withdraws from a delivered order and the goods arrive again."""
    buyer = order['orderCustomer']
    visitor = {**visitor, 'sw-context-token': shop.call('/store-api/checkout/cart', {}, visitor)['token']}
    request = shop.call('/store-api/legal/requests', {'kind': 'withdrawal', 'name': buyer['name'], 'email': buyer['email'], 'reference': order['orderNumber'],
                                                      'message': 'The size does not fit.', 'requestKey': uuid.uuid4().hex}, visitor)['id']
    shop.call('/api/merchant/legal/requests/' + request,
              {'revision': 1, 'state': 'completed', 'note': 'Return accepted', 'orderReference': order['id']}, method='PUT')
    now = shop.call('/api/merchant/orders/' + order['id'])
    shop.call(f"/api/merchant/orders/{order['id']}/transition", {'revision': now['revision'], 'kind': 'return', 'state': 'received', 'returnId': request})


def counter(shop):
    """A register in the atelier with three cash sales, the newest one last."""
    shop.call('/api/automation/channels/register', {'revision': 0, 'data': {
        'name': names('Atelier register', 'Kasse im Atelier'), 'kind': 'pos', 'active': True, 'locales': ['en-GB', 'de-DE', 'fr-FR', 'es-ES'], 'productIds': [],
        'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': names('Thank you for your visit', 'Danke für deinen Besuch')}}}, method='PUT')

    def sale(item, tender):
        cart = shop.call('/api/pos/register/create', {})['cart']
        cart = shop.call('/api/pos/register/replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': [{'id': item, 'quantity': 1}]})
        return shop.call('/api/pos/register/complete', {'cartToken': cart['token'], 'revision': cart['revision'], 'requestKey': 'sale-' + cart['id'],
                                                        'totalMinor': cart['price']['totalMinor'], 'tenderMinor': tender})['id']
    return [sale(item, tender) for item, tender in (('scarf', '6000'), ('tee', '5000'), ('bag', '17000'))]


def companies(shop):
    """Two companies that buy with an account, each with a purchasing unit and one employee."""
    for name, label, person in (('brandt', 'Brandt Interiors', BUYERS[3]), ('meyer', 'Meyer & Partner', BUYERS[5])):
        shop.call('/api/b2b/company.save', {'id': name, 'revision': 0, 'data': {'name': names(label, label), 'active': True, 'vatId': ''}})
        shop.call('/api/b2b/unit.save', {'id': name + '_unit', 'companyId': name, 'revision': 0, 'data': {
            'name': names('Purchasing', 'Einkauf'), 'active': True, 'currency': 'EUR', 'approvalAboveMinor': 100000, 'budgetMinor': 500000, 'budgetPeriod': 'month',
            'restrictedCatalog': False, 'requirePurchaseOrder': False, 'costCenter': 'STUDIO'}})
        customer = shop.call('/api/merchant/customers/' + mail(person))['id']
        shop.call('/api/b2b/member.save', {'unitId': name + '_unit', 'customerId': customer, 'revision': 0, 'data': {'active': True, 'permissions': ['buy', 'quotes']}})


def visits(shop):
    """Visitors who allowed the shop to observe their visit. Returns the orders some of them placed."""
    def one(number):
        screen, browser, source, products, end = VISITS[number % len(VISITS)]
        visitor = {**shop.public, 'User-Agent': BROWSERS[browser]}
        visitor['sw-context-token'] = shop.call('/store-api/checkout/cart', {}, visitor)['token']
        policy = shop.call('/store-api/legal', headers=visitor)['policyVersion']
        shop.call('/store-api/privacy/consent', {'policyVersion': policy, 'choices': {'analytics': True}}, visitor, method='PUT')

        def seen(kind, product=None):
            shop.call('/store-api/behavior/events', {'eventId': uuid.uuid4().hex, 'kind': kind, 'productId': product, 'viewport': screen,
                                                     'surface': 'product' if product else 'collection', **({'referrerHost': source} if source else {})}, visitor)
        seen('page_view')
        for product in products:
            seen('product_view', product)
        if end == 'viewed':
            return
        cart = shop.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': products[0], 'quantity': 1}]}, visitor)
        seen('cart_add', products[0])
        if end == 'added':
            return
        seen('checkout_start')
        if end == 'ordered':
            person = BUYERS[number % len(BUYERS)]
            home = address(person)
            chosen = {**cart['checkout'], 'paymentMethodId': 'demo-card', 'customerEmail': mail(person), 'address': home, 'billingAddress': home}
            shop.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, visitor, method='PUT')
            order = shop.call('/store-api/checkout/order', {}, {**visitor, 'Idempotency-Key': uuid.uuid4().hex})
            move(shop, order, *DONE)
            return order['id']
    with ThreadPoolExecutor(6) as pool:
        return [order for order in pool.map(one, range(20)) if order]


def supplier(host, shop):
    """A second shop of the installation, also selling in francs, where Nord Atelier buys scarves and bags again when its stock is low."""
    mill = Shopkeeper(host, 'halden-textiles', 'Halden Textiles', 'Ingrid Halden')
    for item, price in (('scarf', 38.0), ('bag', 124.0)):
        product = mill.call('/api/merchant/products/' + item)
        product['commerce']['price'] = price
        mill.call('/api/merchant/products/' + item, product, method='PUT')

    def francs(data):
        data['currencies']['definitions'].append({'code': 'CHF', 'scale': 2, 'rate': '0.94000000', 'strategy': 'automatic'})
        data['currencies']['enabled'].append('CHF')
    mill.settings(francs)
    link = {'supplierShop': mill.id, 'reorderPoint': 25}
    shop.settings(lambda data: data.update(supply={'maxOrderMinor': 50000, 'links': [
        {**link, 'productId': 'scarf', 'supplierProductId': 'scarf', 'reorderQuantity': 12}, {**link, 'productId': 'bag', 'supplierProductId': 'bag', 'reorderQuantity': 5}]}))
    return mill.id


def reports(shop):
    """The overview the owner arranged for herself."""
    space = shop.call('/api/studio/workspace')
    kinds = [('revenue', 'line', 'full'), ('channels', 'bar', 'half'), ('products', 'table', 'half'), ('traffic', 'line', 'half'), ('conversion', 'line', 'half')]
    space['data']['todayReports'] = {
        'query': {'period': 'last90', 'interval': 'week', 'timezone': 'Europe/Berlin', 'channelType': 'all', 'compare': True},
        'widgets': [{'id': kind, 'kind': kind, 'view': view, 'width': width} for kind, view, width in kinds]}
    shop.call('/api/studio/workspace', {'revision': space['revision'], 'data': space['data']}, method='PUT')


def open_shop(host, answers):
    shop = Shopkeeper(host, 'nordatelier', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    signed_in = accounts(shop)
    placed = sell(shop, signed_in)
    returned = placed[4][0]
    give_back(shop, returned, signed_in[returned['orderCustomer']['email']])
    register = counter(shop)
    spread(shop, [*((order['id'], hours) for order, hours in placed), *zip(register, (100, 290, 3)),
                  *((order, 88 + 17 * number) for number, order in enumerate(visits(shop)))])
    companies(shop)
    mill = supplier(host, shop)
    reports(shop)
    shop.call('/api/environments', {'name': 'Spring collection'})
    return {'id': shop.id, 'members': {'owner': shop.login}, 'order': placed[0][0]['id'], 'registerSale': register[-1], 'customer': mail(BUYERS[0]), 'supplier': mill}
