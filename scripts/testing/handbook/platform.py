"""An operator's installation: shops of different sizes that have been selling for two weeks, one that leaves and two that arrive from another installation."""
import copy
import hashlib
import itertools
import json
import math
import os
import random
import secrets
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta, timezone

from testing import published_sale
from testing.business_records import Shop
from testing.handbook.people import BUYERS, COMPANY, Shopkeeper, address, mail
from testing.installation import BINARY, Installation, until
from testing.moving_business import DAY, second_factor
from testing.runtime import ROOT

CATALOGUE = False
MOVES, ARRIVALS = '/api/shop-moves', '/api/platform/shop-moves'
# Shop, its owner, how many products it has in which categories, and what these products are called.
SHOPS = {
    'velo-brandt': ('Velo Brandt', 'Henrik Brandt', 148, ['City bikes', 'Touring bikes', 'Lights', 'Bags', 'Tools'],
                    ['City bike', 'Touring bike', 'Front light', 'Rear light', 'Pannier', 'Tool roll', 'Saddle'],
                    ['Black', 'Olive', 'Cream', 'Blue', 'Copper'], ['small', 'medium', 'large', 'extra large', 'junior']),
    'papierhaus-keller': ('Papierhaus Keller', 'Sofia Keller', 420, ['Notebooks', 'Paper', 'Pens', 'Envelopes', 'Calendars', 'Gift wrap', 'Art supplies'],
                          ['Notebook', 'Sketch pad', 'Envelope', 'Fountain pen', 'Letter paper', 'Calendar', 'Wrapping paper', 'Marker'],
                          ['Sand', 'Ink', 'Moss', 'Chalk', 'Clay', 'Rust', 'Slate', 'Plum'], ['A3', 'A4', 'A5', 'A6', 'square', 'wide', 'set of 5']),
    'roesterei-costa': ('Rösterei Costa', 'Elio Costa', 24, ['Espresso', 'Filter coffee', 'Accessories'],
                        ['Espresso', 'Filter coffee', 'Decaf'], ['Santos', 'Sidamo', 'Huila', 'Antigua'], ['250 g', '1 kg']),
}
BASKETS = [[('coat', 1), ('scarf', 1)], [('knit', 2)], [('bag', 1)], [('shirt', 1), ('trousers', 1)], [('sneakers', 1)], [('dress', 1), ('scarf', 2)]]
# Requests in the busiest hour of a shop, and on a whole day that is further back.
BUSY = {'nord-atelier': 40, 'papierhaus-keller': 34, 'velo-brandt': 25, 'roesterei-costa': 10}


def open_shop(host, answers):
    operator(host)
    elsewhere = Installation('pictures_elsewhere', '61' * 32)
    try:
        with ThreadPoolExecutor(2) as meanwhile:
            packed = meanwhile.submit(rentals, elsewhere, host.call(ARRIVALS, headers=host.operator)['targetKey'])
            atelier, outlet, *others = shops(host)
            decisions(host)
            deployed(host, answers, [atelier, outlet, *others])
            moved = meanwhile.submit(moves, host, elsewhere, outlet, packed)
            traffic(host, [atelier, *others])
            target = moved.result()
        # A database that has been running for a while has counted its rows; a new one does so only after a minute.
        host.sql('ANALYZE;')
    finally:
        elsewhere.remove()
    return {'id': atelier.id, 'members': {'owner': outlet.login}, 'elsewhere': target}


def shops(host):
    """Four shops with products, orders and customers, and the outlet that the owner of the first one also has."""
    outlet = Shopkeeper(host, 'nord-atelier-outlet', 'Nord Atelier Outlet', 'Mara Lindqvist')
    atelier = created(host, outlet, 'nord-atelier', 'Nord Atelier')
    atelier.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    atelier.person('Jonas Weber', 'admin')
    others = [Shopkeeper(host, key, name, owner) for key, (name, owner, *_) in SHOPS.items()]
    for shop in others:
        stock(shop, *SHOPS[shop.id][2:])
    stock(outlet, 18, ['Last pieces'], ['Coat', 'Knit', 'Dress'], ['Camel', 'Navy', 'Grey'], ['S', 'L'])
    made = [atelier, outlet, *others]
    with ThreadPoolExecutor(5) as pool:
        list(pool.map(sell, made))
    return made


def operator(host):
    """The operator gets the name and the address of a person instead of those of the installation."""
    known, person = host.operator_login['email'], 'ines.falk@example.test'
    host.sql("UPDATE merchant_users SET name='Ines Falk',email=:'person' WHERE email=:'known';", person=person, known=known)
    host.operator_login = {**host.operator_login, 'email': person}


def created(host, owner, key, name):
    """A shop with the fashion catalogue that the operator creates for somebody who has an account."""
    host.call('/api/platform/shops', {'id': key, 'name': name, 'seedCatalog': True, 'ownerEmail': owner.login['email']}, host.operator)
    shop = copy.copy(owner)
    shop.id, shop.name = key, name
    shop.owner, shop.public = {**owner.owner, 'x-tenant': key}, {'x-tenant': key}
    return shop


def stock(shop, count, shelves, things, looks, sizes):
    """Categories and products by the import of a file."""
    shelves = [shop.call('/api/merchant/categories', {'revision': None, 'parentId': None, 'position': place + 1, 'data': {
        'active': True, 'visible': True, 'type': 'page', 'translations': {'en': {'name': name, 'description': None, 'slug': None}}}})['id']
        for place, name in enumerate(shelves)]
    shop.goods = []
    rows = []
    for place, (size, look, thing) in enumerate(itertools.islice(itertools.product(sizes, looks, things), count)):
        name = f'{thing} {look}, {size}'
        shop.goods.append(name.lower().replace(',', '').replace(' ', '-'))
        rows.append({'id': shop.goods[-1], 'extra': {}, 'translations': {'en': {'name': name, 'description': f'{name} from the range of {shop.name}.'}},
                     'catalog': {'active': True, 'productNumber': f'{shop.name[:2].upper()}-{1000 + place}', 'categoryIds': [shelves[place % len(shelves)]]},
                     'commerce': {'price': 9 + place % 23, 'taxRate': 19, 'stock': 40, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                                  'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}})
    job = '/api/merchant/catalog-imports/' + shop.call('/api/merchant/catalog-imports', {'source': 'range.json'})['id']
    for at in range(0, len(rows), 200):
        shop.call(job + '/rows', {'offset': at, 'rows': rows[at:at + 200]})
    for step, body, state in (('validate', {}, 'prepared'), ('publish', {'approve': True}, 'published')):
        shop.call(f'{job}/{step}', body)
        until(f'{shop.id} {state}', lambda: shop.call(job)['state'] == state)


def sell(shop):
    baskets = [[(shop.goods[number * 3], 1), (shop.goods[number * 5 + 1], 2)] for number in range(2 + len(shop.goods) // 60)] if hasattr(shop, 'goods') else BASKETS
    for person, basket in zip(BUYERS, baskets):
        shop.order(person, basket)
        home = address(person)
        shop.call('/store-api/account/register', {**{key: home[key] for key in ('name', 'firstName', 'lastName')}, 'email': mail(person),
                                                  'password': secrets.token_urlsafe(18), 'billingAddress': home, 'shippingAddress': home}, shop.public)


def decisions(host):
    """What the operator has decided about the shops; every decision is in the activity log with its reason."""
    def at(shop, path=''):
        return f'/api/platform/shops/{shop}{path}'
    paper, coffee = 'papierhaus-keller', 'roesterei-costa'
    limits = host.call(at(paper, '/rate-limits'), headers=host.operator)
    host.call(at(paper, '/rate-limits'), {
        'plan': limits['plan'], 'revision': limits['revision'], 'reason': 'Catalogue mailing before the holidays',
        'overrides': {'store': {'rate': 400, 'burst': 800}}, 'overridesExpireAt': (datetime.now(timezone.utc) + timedelta(days=5)).isoformat()}, host.operator, method='PUT')
    quotas = host.call(at(paper, '/quotas'), headers=host.operator)
    host.call(at(paper, '/quotas'), {'dailyAi': 1500, 'importRows': 3_000_000, 'revision': quotas['revision'], 'reason': 'Moves its whole catalogue this month'}, host.operator, method='PUT')
    for shop, scope, reason in ((paper, 'lists', 'Old prices in the listing after the import'), ('velo-brandt', 'navigation', 'New categories were missing in the menu')):
        host.call(at(shop, '/cache/purge'), {'scope': scope, 'reason': reason, 'confirmShopId': shop}, host.operator)
    for status, reason in (('paused', 'The owner asked for a break during the stocktaking'), ('active', 'Stocktaking is finished')):
        revision = host.call(at(coffee), headers=host.operator)['statusRevision']
        host.call(at(coffee, '/status'), {'status': status, 'revision': revision, 'reason': reason}, host.operator)


def deployed(host, answers, shops):
    """Starts the server again as a release does, with the commit it was built from; until now it had been running for two weeks."""
    built = datetime.fromtimestamp(os.path.getmtime(BINARY)).astimezone().isoformat()
    commit = subprocess.check_output(['git', 'log', '-1', '--format=%H', '--before=' + built], cwd=ROOT, text=True).strip()
    host.env.update(NF_GIT_SHA=commit, HOSTNAME='veyndo-web-1', OLLAMA_URL='https://ollama.example.test', EMBEDDING_BASE_URL=answers.url)
    host.stop()
    mine = ','.join(f"('{shop.id}',{3 + 2 * place})" for place, shop in enumerate(shops))
    host.sql(f"""UPDATE platform_audit SET created_at=created_at-(SELECT count(*) FROM platform_audit later WHERE later.id>=platform_audit.id)*interval '2 days 7 minutes';
        UPDATE platform_capacity_samples SET hour=hour-interval '14 days';
        UPDATE tenants SET created_at=created_at-interval '15 days' FROM (VALUES {mine}) mine(shop,days) WHERE id=mine.shop;
        UPDATE channel_metrics_hourly SET hour=hour-make_interval(days=>mine.days,hours=>5) FROM (VALUES {mine}) mine(shop,days) WHERE tenant=mine.shop;""")
    host.start()
    # The recordings stay the model of all shops; the address in the environment is only what the form offers.
    saved = host.call('/api/platform/ai', headers=host.operator)
    saved['settings']['providers']['ollama']['endpoint'] = answers.url
    host.call('/api/platform/ai', {'revision': saved['revision'], 'settings': saved['settings'], 'keys': {}, 'clearKeys': {}}, host.operator, method='PUT')


def traffic(host, shops):
    """Requests of two weeks. Each is really sent and measured; only the hour it was counted in is moved back."""
    chance = random.Random(7)
    now = datetime.now().astimezone()

    def visit(shop):
        """One request of a visitor, a member, an agent or somebody who took a wrong turn."""
        product = chance.choice(getattr(shop, 'goods', None) or ['coat', 'scarf', 'knit', 'bag', 'shirt', 'dress', 'sneakers'])
        requests = [
            (26, shop.public, '/store-api/product/' + product, None), (16, shop.public, '/store-api/product', {'limit': 24}),
            (12, shop.public, '/store-api/navigation', None), (8, shop.public, '/store-api/context', None), (6, shop.public, '/store-api/countries', None),
            (5, shop.public, '/store-api/checkout/cart', {}), (3, shop.public, '/store-api/product/sold-out-last-year', None),
            (6, shop.public, '/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}), (5, shop.public, f'/ucp/v1/products/{product}/facts', None),
            (7, shop.owner, '/api/merchant/orders?limit=25', None), (6, shop.owner, '/api/merchant/products?limit=25', None)]
        _, headers, path, body = chance.choices(requests, [weight for weight, *_ in requests])[0]
        host.send(path, body, headers)

    def hour_of(shop, turn):
        """How many hours ago a turn of a shop was: the first shop shows half a day hour by hour, the others also the days before."""
        if shop is shops[0]:
            return turn
        return turn * 2 if turn < 3 else (1 + (turn + 5 * shops.index(shop)) % 12) * 24

    with ThreadPoolExecutor(4) as pool:
        for turn in range(14, -1, -1):
            for shop in shops:
                then = now - timedelta(hours=hour_of(shop, turn))
                share = .12 + .88 * math.exp(-((then.hour - 15) / 5.5) ** 2)
                if hour_of(shop, turn) >= 24:
                    share = .5 if then.weekday() > 4 else 1
                list(pool.map(visit, [shop] * max(2, round(BUSY[shop.id] * share * chance.uniform(.8, 1.15)))))
            if turn:
                # The server writes its counters once a second.
                time.sleep(1.1)
                moved = ','.join(f"('{shop.id}',{hour_of(shop, turn)})" for shop in shops)
                host.sql(f"""UPDATE channel_metrics_hourly m SET hour=m.hour-make_interval(hours=>moved.back) FROM (VALUES {moved}) moved(shop,back)
                    WHERE m.tenant=moved.shop AND m.hour=date_trunc('hour',now());""")


def ready(host, headers):
    def packed():
        found = host.call(MOVES, headers=headers)['moves'][0]
        assert found['state'] != 'failed', found
        return found if found['state'] == 'ready' else None
    return until('the archive is ready', packed, 90)


def leave(host, headers, password, key):
    """The owner freezes the shop with a code of the second factor and waits for the archive."""
    headers, codes = second_factor(host, headers, password)
    host.call(MOVES, {'targetKey': key, 'retentionDays': 30, 'code': codes[0]}, headers)
    return headers, ready(host, headers), codes


def rentals(other, here):
    """Two shops of another installation whose owner has packed them for this one."""
    other.install()
    packed = []
    for shop in (('nord-atelier-rental', 'Nord Atelier Rental', 'Mara Lindqvist'), ('toepferei-harms', 'Töpferei Harms', 'Greta Harms')):
        shop = rental(other, *shop)
        packed.append((shop, *leave(other, shop.owner, shop.login['password'], here)))
    return packed


def moves(host, other, outlet, packed):
    """The outlet leaves; the rental arrives and opens here; the pottery has arrived and waits for its opening code. The second factor of the owner is off again, so the browser signs in with the password."""
    target = other.call(ARRIVALS, headers=other.operator)['targetKey']
    password = outlet.login['password']
    headers, _, codes = leave(host, outlet.owner, password, target)
    headers = {**headers, 'x-tenant': 'nord-atelier'}
    account = host.call('/api/auth/mfa', headers=headers)
    host.call('/api/auth/mfa/disable', {'password': password, 'revision': account['revision'], 'code': codes[1]}, headers)
    rented, waiting = packed.result()
    arrive(host, other, *rented[:3], outlet.login['email'], opened=True)
    arrive(host, other, *waiting[:3], outlet.login['email'], opened=False)
    return target


def rental(other, key, name, person):
    """A shop that has sold goods and lent things for a deposit."""
    owner = Shopkeeper(other, key, name, person)
    shop = Shop(other.call, key, {'workspace': key, 'token': owner.token})
    shop.login = owner.login
    now = int(time.time())
    shop.post('/capacity/pools', {'resourceKey': 'loans', 'totalCapacity': 6, 'unit': 'device'})
    offer = shop.publish('lending', shop.product('Loan for a week'), 'loans')
    for number in range(3):
        times = (now - DAY + number * 3600, now + (5 + number) * DAY)
        order = shop.order(lambda buyer: published_sale.cart_lines(shop.call, buyer, key, offer, times), f'lent-for-a-week-{number}')
        shop.post('/rentals', {'id': f'lent-{number}', 'orderId': order, 'resourceKey': 'loans', 'depositMinor': 15000, 'startsAt': times[0], 'endsAt': times[1]})
    for number in range(4):
        shop.order([{'referencedId': shop.product(f'Repair kit {number + 1}'), 'quantity': 1}], f'sold-by-the-shop-{number}')
    other.call('/api/workspace/integrations', {'name': 'Bookkeeping export', 'permissions': ['settings.read'], 'expiresInDays': 90}, shop.owner)
    return shop


def arrive(host, other, shop, headers, packed, owner, opened):
    """Carries the archive of a shop over as its owner and the operator do; an opened shop has also got the code of its source."""
    file = other.send(f"{MOVES}/{packed['id']}/archive", headers=headers)[2]
    assert hashlib.sha256(file).hexdigest() == packed['digest']
    made = host.call(ARRIVALS, {'header': file[:file.index(b'\n') + 1].decode(), 'size': len(file), 'digest': packed['digest'], 'ownerEmail': owner}, host.operator)
    path, size = f"{ARRIVALS}/{made['shop']}/{made['id']}", made['pieceSize']
    for seq in range(math.ceil(len(file) / size)):
        status, _, raw = host.send(f'{path}/pieces/{seq}', file[seq * size:(seq + 1) * size], {**host.operator, 'Content-Type': 'application/octet-stream'}, 'PUT')
        assert status == 200, json.loads(raw)
    host.call(path + '/check', {}, host.operator)

    def checked():
        found = next(one for one in host.call(ARRIVALS, headers=host.operator)['moves'] if one['shop'] == shop.id)
        assert found['state'] != 'refused', found
        return found if found['state'] == 'arrived' else None
    arrived = until('the archive is checked', checked, 90)
    if opened:
        gone = other.call(f"{MOVES}/{packed['id']}/confirm", {'arrivalCode': arrived['arrivalCode']}, headers)
        host.call(path + '/open', {'openingCode': gone['openingCode']}, host.operator)
