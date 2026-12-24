#!/usr/bin/env python3
"""Everything that writes a product, its texts or its stock waits for the others in one order, so no request ends in a server error because two of them wait for each other.

Buyers take several products in one cart while editors save the same products, a colleague counts them, prices are set in a second currency, translations
are applied, small catalogues are imported and a test environment releases texts into the shop. Afterwards the database has broken off no transaction for a deadlock, no request got a
server error, and orders and stock agree with what each client was told. Then single meetings are arranged: an order that a payment provider settles
beside a price run, a cancellation and an edit, a change of the settings beside purchases, an order of an access right whose product changes, and a
release beside the products a company may buy. Everything runs over HTTP at an installation of its own; synthetic data only.
"""
import argparse
import concurrent.futures
import itertools
import json
import os
import random
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing import published_sale
from testing.app_approval import consent
from testing.held_lock import Held
from testing.installation import Installation, until
from testing.move_provider import Provider, payment_app
from testing.selling_shop import ADDRESS, SellingShop, told, troubles

# What is bought and changed the whole time. The vase is only translated, and the sign only changes in the test environment.
BUSY = ['basket', 'candle', 'drawer']
STOCK = {**{label: 100_000 for label in BUSY}, 'vase': 1_000, 'sign': 10}
# A provider settles this payment method: such an order reserves its products for the payment before it takes their stock.
WALLET = 'example-payments-wallet'


def passed(text):
    print('PASS', text, flush=True)


class Model(BaseHTTPRequestHandler):
    """A local model that translates by putting `IT` in front, and gives every text the same vector."""

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path == '/api/embed':
            answer = {'embeddings': [[1.0] + [0.0] * 1023 for _ in body['input']]}
        else:
            texts = json.loads(body['messages'][-1]['content'])['texts']
            said = {'translations': [{'path': text['path'], 'text': 'IT ' + text['text']} for text in texts]}
            answer = {'message': {'content': json.dumps(said)}, 'done_reason': 'stop'}
        raw = json.dumps(answer).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.end_headers()
        self.wfile.write(raw)


def think():
    """What a person takes before the next step."""
    time.sleep(random.uniform(.1, .5))


class BusyShop(SellingShop):
    """The people of one shop who all work on the same few products."""

    def __init__(self, host, name):
        super().__init__(host, name, STOCK)
        self.marks, self.applied, self.released, self.priced, self.taken = itertools.count(1), 0, 0, 0, 0
        host.call('/api/apps', consent({'manifest': payment_app()}), self.owner)
        host.call('/api/payment-providers/example_payments/onboarding',
                  {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True}, self.owner)
        settings = host.call('/api/merchant/commerce', headers=self.owner)
        next(method for method in settings['data']['payments'] if method['id'] == WALLET)['active'] = True
        settings['data']['locales'].append('it-IT')
        currencies = settings['data']['currencies']
        currencies['definitions'].append({'code': 'USD', 'scale': 2, 'rate': '1.25', 'strategy': 'fixed'})
        currencies['enabled'].append('USD')
        host.call('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, self.owner, method='PUT')
        # The sign has its price in US dollars before the test environment starts, so no later run changes it and a release can go through.
        self.set_prices()
        self.trial = host.call('/api/environments', {'name': 'New texts'}, self.owner)['id']

    def buy_much(self):
        self.buy(different=random.randint(2, len(BUSY) + 1), method=random.choice([None, WALLET]))
        think()

    def edit(self):
        """A new text and a new delivery time without a price in US dollars, which the next price run sets again; the stock stays what it is."""
        def change(product):
            product['commerce']['deliveryDays'] = random.randint(1, 9)
            product['commerce'].pop('stock')
            product['extra']['currencyPrices'] = {}
        self.change(random.choice(BUSY), 'text edit', self.marks, change)
        think()

    def count(self):
        label = random.choice(BUSY)

        def change(product):
            product['commerce']['stock'] += 7
        self.change(label, 'stock count', self.marks, change)
        with self.lock:
            self.counted[label] += 7
        think()

    def price_run(self):
        """Asks for the missing prices in a second currency; the worker for prices locks every product."""
        settings = self.insist('settings', '/api/merchant/commerce')
        return self.insist('price job', '/api/merchant/currencies/price-jobs', {'currency': 'USD', 'revision': settings['revision'], 'overwrite': False})['id']

    def prices_set(self, job):
        until('the prices', lambda: self.insist('price job', '/api/merchant/currencies/price-jobs/' + job)['state'] == 'completed')

    def set_prices(self):
        self.prices_set(self.price_run())
        self.priced += 1
        time.sleep(.2)

    def translate(self):
        """The Italian text of the vase, prepared by the model and applied; a vase that is sold in between keeps the text it has."""
        job = self.insist('translation', '/api/merchant/translations', {
            'targetLocale': 'it-IT', 'productIds': [self.products['vase']], 'overwrite': True,
            'inference': {'provider': 'ollama', 'model': 'translation-fixture'}})['id']
        until('the translation', lambda: self.insist('translation', '/api/merchant/translations/' + job)['job']['status'] == 'ready')
        self.applied += self.insist('translation applied', f'/api/merchant/translations/{job}/apply', {})['applied']

    def take_in(self):
        """A small catalogue of new products. They stay few, because a release takes longer with every product of the shop."""
        path, mark = '/api/merchant/catalog-imports', uuid.uuid4().hex[:8]
        job = self.insist('import', path, {'source': f'{mark}.csv'})['id']
        self.insist('import rows', f'{path}/{job}/rows', {'offset': 0, 'rows': [{
            'id': f'new-{mark}-{n}', 'catalog': {'active': True, 'productNumber': f'NEW-{mark}-{n}', 'categoryIds': []},
            'commerce': {'price': 5, 'taxRate': 19, 'stock': 3, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                         'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {'en': {'name': f'New {mark} {n}', 'description': 'Imported'}}} for n in range(2)]})

        def reaches(state):
            until('the import', lambda: self.insist('import', f'{path}/{job}')['state'] == state)
        self.insist('import', f'{path}/{job}/validate', {})
        reaches('prepared')
        self.insist('import', f'{path}/{job}/publish', {'approve': True})
        reaches('published')
        self.taken += 1
        time.sleep(1)

    def release(self):
        """A new text for the sign from the test environment. A release holds every product and text of the shop, whatever it changes."""
        path, there = '/api/merchant/products/' + self.products['sign'], {**self.owner, 'x-tenant': self.trial}
        product = self.insist('product there', path, headers=there)
        product['translations']['en']['description'] = f'release {next(self.marks)}'
        self.insist('product there', path, product, there, 'PUT')
        [change] = self.insist('comparison', f'/api/environments/{self.trial}/diff')['changes']
        self.insist('release', f'/api/environments/{self.trial}/release', {
            'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]})
        self.released += 1
        time.sleep(1)


def deadlocks(host):
    return int(host.sql('SELECT deadlocks FROM pg_stat_database WHERE datname=current_database()'))


def stands(host, shop):
    """Every order the clients were told of is there once, and the stock is what was sold and counted."""
    mine = f"tenant='{shop.id}'"
    orders = dict(line.split('|') for line in host.sql(f"SELECT id, data->>'totalMinor' FROM orders WHERE {mine}").splitlines())
    assert {id: int(total) for id, total in orders.items()} == shop.orders, (len(orders), len(shop.orders))
    stock = {label: int(host.sql(f"SELECT stock FROM products WHERE {mine} AND id='{sku}'")) for label, sku in shop.products.items()}
    expected = {label: count - shop.sold[label] + shop.counted[label] for label, count in shop.stock.items()}
    assert stock == expected, (stock, expected)


def ready_to_order(host, shop, lines, method=None, address=ADDRESS):
    """A cart with these lines, in this order, and the request that orders it."""
    cart = host.call('/store-api/checkout/cart', {}, shop.public)
    buyer = {**shop.public, 'sw-context-token': cart['token']}
    for line in lines:
        cart = host.call('/store-api/checkout/cart/line-item', {'items': [line]}, buyer)
    selection = {**cart['checkout'], 'customerEmail': f'{uuid.uuid4().hex}@example.test', 'address': address, 'billingAddress': address}
    selection['paymentMethodId'] = method or selection['paymentMethodId']
    cart = host.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': selection}, buyer, method='PUT')
    headers = {**buyer, 'Idempotency-Key': uuid.uuid4().hex, 'x-commerce-cart-revision': str(cart['revision']),
               'x-commerce-total-minor': str(round(cart['price']['totalPrice'] * 100)), 'x-commerce-currency': 'EUR'}
    return lambda: shop.ask('arranged order', '/store-api/checkout/order', {}, headers)


def waiting(host, sessions):
    """That many requests or workers wait for a row of the database."""
    until(f'{sessions} waiting sessions', lambda: int(host.sql(
        "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock'")) >= sessions, 30)


def beside_a_payment(host, shop, others):
    """An order that a provider settles reserves its products in the order of its cart, so not in the order of their IDs. Each of the others has the
    first product and waits for the second when the order comes; both are answered."""
    first, second = sorted(shop.products[label] for label in BUSY)[:2]
    # No price is missing from here on, so the run that is met locks the products and changes none of them.
    shop.set_prices()
    for name, begin in others.items():
        lines = [{'referencedId': sku, 'quantity': 1} for sku in (second, first)]
        order, act = ready_to_order(host, shop, lines, WALLET), begin(lines)
        before = deadlocks(host)
        held = Held(f"SELECT 1 FROM products WHERE tenant='{shop.id}' AND id='{second}' FOR NO KEY UPDATE")
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            try:
                other = pool.submit(act)
                waiting(host, 1)
                bought = pool.submit(order)
                waiting(host, 2)
            finally:
                held.release()
            status, value = bought.result(60)
            other.result(60)
        time.sleep(1)
        assert (status, deadlocks(host) - before) == (200, 0), (name, status, value, deadlocks(host) - before)
        passed(f'An order that a provider settles and {name} of the same products are both answered')


def cancellation(host, shop):
    """Takes an order of both products back, which puts both into the stock again."""
    def begin(lines):
        status, order = ready_to_order(host, shop, lines)()
        assert status == 200, order

        def act():
            status, value = shop.ask('cancellation', f"/api/merchant/orders/{order['id']}/transition",
                                     {'kind': 'order', 'state': 'cancelled', 'revision': order['revision']})
            assert status == 200, (status, value)
        return act
    return begin


def edit_between_payments(host, shop):
    """An edit waits for a product together with two purchases. One of them has reserved that product and waits for the other, which
    comes after the edit. A new text leaves the key of the product to that reservation; a new number has the shop to itself."""
    first, second = sorted(BUSY, key=shop.products.get)[:2]
    lines = [{'referencedId': shop.products[label], 'quantity': 1} for label in (second, first)]

    def text(product):
        product['commerce'].pop('stock')

    def number(product):
        text(product)
        product['catalog']['productNumber'] = 'NEW-' + uuid.uuid4().hex[:8]
    for name, change in {'a new text': text, 'a new number': number}.items():
        plain, reserved = ready_to_order(host, shop, lines), ready_to_order(host, shop, lines, WALLET)
        before = deadlocks(host)
        held = Held(f"SELECT 1 FROM products WHERE tenant='{shop.id}' AND id='{shop.products[second]}' FOR NO KEY UPDATE")
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            try:
                answers = []
                for there, act in enumerate((lambda: shop.change(second, 'text edit', shop.marks, change), plain, reserved), 1):
                    answers.append(pool.submit(act))
                    waiting(host, there)
            finally:
                held.release()
            answers[0].result(60)
            # The product is not the one the buyers saw, so they may be asked to look again.
            bought = [answer.result(60) for answer in answers[1:]]
        time.sleep(1)
        assert all(status in (200, 409) for status, _ in bought) and deadlocks(host) == before, (name, bought, deadlocks(host) - before)
        passed(f'An edit with {name} and two purchases of the same products are all answered')


def change_beside_sales(host, shop):
    """A change of the settings waits for the purchase that is under way. The next purchase lets it go first for a moment and then goes
    on, so a shop that sells without a pause can still be changed and nobody waits for a change that cannot begin."""
    slow, other = BUSY[:2]

    def line(label):
        return [{'referencedId': shop.products[label], 'quantity': 1}]

    def save():
        kept = shop.insist('settings', '/api/merchant/commerce')
        shop.insist('settings saved', '/api/merchant/commerce', {'data': kept['data'], 'revision': kept['revision']}, method='PUT')
        return time.monotonic()

    def buy(order):
        return order()[0], time.monotonic()
    for ends in (True, False):
        under_way, following = ready_to_order(host, shop, line(slow)), ready_to_order(host, shop, line(other))
        began = time.monotonic()
        held = Held(f"SELECT 1 FROM products WHERE tenant='{shop.id}' AND id='{shop.products[slow]}' FOR NO KEY UPDATE")
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            try:
                first = pool.submit(buy, under_way)
                waiting(host, 1)
                saved = pool.submit(save)
                waiting(host, 2)
                next_one = pool.submit(buy, following)
                passes = concurrent.futures.wait([next_one], 1).done
                assert not passes, 'a purchase went past the change that waits'
                if not ends:
                    status, _ = next_one.result(30)
                    assert status == 200 and not saved.done(), (status, saved.done())
            finally:
                held.release()
            # A purchase waits three seconds for a product. On a slow machine this check holds it for longer.
            too_long = time.monotonic() - began > 3
            status, _ = first.result(60)
            assert status == 200 or (status == 503 and too_long), (status, too_long)
            status, bought = next_one.result(60)
            assert status in (200, 409), status
            assert not ends or saved.result(60) < bought, 'the change came last'
            saved.result(60)
    passed('A change of the settings goes before the purchases that come after it, and they go on when it cannot begin')


def changed_access(host, shop):
    """An order takes no stock of an access right, and yet it does not go through at a price or under a name that its product has no more."""
    profile = published_sale.ACCESS
    sku, number = str(uuid.uuid4()), published_sale.number(profile)
    host.call('/api/merchant/products', {
        'id': sku, 'revision': 0, 'catalog': {'active': True, 'parentId': None, 'productNumber': number, 'options': {}, 'categoryIds': []},
        'commerce': {'price': 30, 'taxRate': 19, 'stock': 0, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 0,
                     'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'en': {'name': 'Course', 'description': 'Access'}}}, shop.owner)
    line = published_sale.builtin_line(shop.id, profile, sku)
    order = ready_to_order(host, shop, [line])
    held = Held(f"SELECT 1 FROM commerce_settings WHERE tenant='{shop.id}' FOR UPDATE")
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        try:
            bought = pool.submit(order)
            waiting(host, 1)
            # What the editor writes in one transaction, while the order has read the product and waits for the settings.
            host.sql(f"UPDATE products SET price_decimal=60,name='Longer course',revision=revision+1 WHERE tenant='{shop.id}' AND id='{sku}'")
        finally:
            held.release()
        status, value = bought.result(60)
    assert status == 409 and value['errors'][0]['detail'] == 'Product changed during checkout; review again', (status, value)
    status, value = ready_to_order(host, shop, [line])()
    assert status == 200 and value['cart']['price']['totalMinor'] == '6000', (status, value)
    passed('An access right whose product changes while it is ordered is looked at again, though the order takes no stock')


def company_catalogue(host, shop):
    """Which products a company may buy is saved while a release goes on. Both take the unit of the company first and its products after it, so whoever
    comes second waits at the unit and holds nothing the first one needs. The second product is held here, so each of them comes to a stand between two."""
    unit, products = 'purchasing', sorted(shop.products[label] for label in BUSY)[:2]
    name = {'name': {'en-GB': 'Acme'}, 'active': True}
    host.call('/api/b2b/company.save', {'id': 'acme', 'revision': 0, 'data': {**name, 'vatId': ''}}, shop.owner)
    saved = host.call('/api/b2b/unit.save', {'id': unit, 'companyId': 'acme', 'revision': 0, 'data': {
        **name, 'currency': 'EUR', 'restrictedCatalog': True, 'budgetPeriod': 'month'}}, shop.owner)
    revision = itertools.count(saved['revision'])

    def catalogue():
        status, value = shop.ask('company catalogue', '/api/b2b/catalog.save', {'unitId': unit, 'revision': next(revision), 'productIds': products})
        assert status == 200, (status, value)
    for order in ((shop.release, catalogue), (catalogue, shop.release)):
        before = deadlocks(host)
        held = Held(f"SELECT 1 FROM products WHERE tenant='{shop.id}' AND id='{products[1]}' FOR UPDATE")
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            try:
                answers = []
                for sessions, act in enumerate(order, 1):
                    answers.append(pool.submit(act))
                    waiting(host, sessions)
            finally:
                held.release()
            for answer in answers:
                answer.result(60)
        time.sleep(1)
        assert deadlocks(host) == before, (order, deadlocks(host) - before)
    passed('A release and the products a company may buy are saved beside each other, whichever comes first')


def three_price_runs(host, shop):
    """Of eight requests for a price run at once three are taken in while no worker runs, and the others are told that three wait.

    A change of the settings that is under way holds all eight up, so they go on in the same moment."""
    host.stop()
    host.start(PROCESS_ROLE='http')
    wanted = {'currency': 'USD', 'overwrite': False, 'revision': host.call('/api/merchant/commerce', headers=shop.owner)['revision']}
    with concurrent.futures.ThreadPoolExecutor(9) as pool:
        held = pool.submit(host.sql, f"BEGIN; SELECT 1 FROM commerce_settings WHERE tenant='{shop.id}' FOR UPDATE; SELECT pg_sleep(3); COMMIT")
        time.sleep(1)
        answers = list(pool.map(lambda _: shop.ask('price runs at once', '/api/merchant/currencies/price-jobs', wanted), range(8)))
        held.result()
    refused = [value['errors'][0]['detail'] for status, value in answers if status == 429]
    assert sorted(status for status, _ in answers) == [200] * 3 + [429] * 5 and set(refused) == {'Maximum three pending currency jobs'}, answers


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('--seconds', type=float, default=40)
    seconds = parser.parse_args().seconds
    model = ThreadingHTTPServer(('127.0.0.1', 0), Model)
    threading.Thread(target=model.serve_forever, daemon=True).start()
    provider = Provider()
    host = Installation('product_locks', '44' * 32, DB_POOL_MAX='24', TENANT_CONCURRENCY='64', OLLAMA_URL=f'http://127.0.0.1:{model.server_port}',
                        **provider.settings('shop'))
    shop = None
    try:
        host.install()
        os.environ['TEST_DATABASE'] = host.database
        shop = BusyShop(host, 'locks-' + uuid.uuid4().hex[:8])
        before, begun = deadlocks(host), time.monotonic()
        shop.open(buyers=0, others=[shop.buy_much] * 4 + [shop.edit] * 2 + [shop.count, shop.set_prices, shop.translate, shop.take_in, shop.release])
        time.sleep(seconds)
        shop.done.set()
        for thread in shop.threads:
            thread.join(timeout=180)
            assert not thread.is_alive(), 'a client still waits for an answer'
        samples = shop.between(begun, time.monotonic())
        print('MEASURED', told(samples), flush=True)
        time.sleep(1)
        broken = deadlocks(host) - before
        assert not troubles(samples) and not shop.lost, (broken, troubles(samples).most_common(8), shop.lost[:3])
        assert broken == 0, f'{broken} transactions were broken off for a deadlock'
        edits = sum(sample.kind in ('text edit', 'stock count') and sample.status == 200 for sample in samples)
        assert len(shop.orders) >= 10 and edits >= 10 and shop.priced and shop.applied and shop.taken and shop.released, (
            len(shop.orders), edits, shop.priced, shop.applied, shop.taken, shop.released)
        passed(f'{len(shop.orders)} orders of several products each beside {edits} saves of the same products, {shop.priced} price runs, {shop.applied} applied '
               f'translations, {shop.taken} imports and {shop.released} releases: no server error and no deadlock')
        stands(host, shop)
        passed(f'Every order is there once and the stock is what was sold and counted: {sum(shop.sold.values())} pieces out, {sum(shop.counted.values())} in')
        beside_a_payment(host, shop, {'a price run': lambda _: lambda: shop.prices_set(shop.price_run()), 'a cancellation': cancellation(host, shop)})
        edit_between_payments(host, shop)
        change_beside_sales(host, shop)
        changed_access(host, shop)
        company_catalogue(host, shop)
        three_price_runs(host, shop)
        passed('Of eight price runs asked for at once three wait for the worker')
    finally:
        if shop:
            shop.done.set()
        host.remove()
        provider.close()
        model.shutdown()


if __name__ == '__main__':
    main()
