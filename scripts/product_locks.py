#!/usr/bin/env python3
"""Everything that writes a product, its texts or its stock waits for the others in one order, so no request ends in a server error because two of them wait for each other.

Buyers take several products in one cart while editors save the same products, a colleague counts them, prices are set in a second currency, translations
are applied, small catalogues are imported and a test environment releases texts into the shop. Afterwards the database has broken off no transaction for a deadlock, no request got a
server error, and orders and stock agree with what each client was told. Everything runs over HTTP at an installation of its own; synthetic data only.
"""
import argparse
import concurrent.futures
import itertools
import json
import random
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing.installation import Installation, until
from testing.selling_shop import SellingShop, told, troubles

# What is bought and changed the whole time. The vase is only translated, and the sign only changes in the test environment.
BUSY = ['basket', 'candle', 'drawer']
STOCK = {**{label: 100_000 for label in BUSY}, 'vase': 1_000, 'sign': 10}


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
    """What a person takes before the next step. Whoever changes the settings of a shop waits for a moment in which nobody buys or saves."""
    time.sleep(random.uniform(.1, .5))


class BusyShop(SellingShop):
    """The people of one shop who all work on the same few products."""

    def __init__(self, host, name):
        super().__init__(host, name, STOCK)
        self.marks, self.applied, self.released, self.priced, self.taken = itertools.count(1), 0, 0, 0, 0
        settings = host.call('/api/merchant/commerce', headers=self.owner)
        settings['data']['locales'].append('it-IT')
        currencies = settings['data']['currencies']
        currencies['definitions'].append({'code': 'USD', 'scale': 2, 'rate': '1.25', 'strategy': 'fixed'})
        currencies['enabled'].append('USD')
        host.call('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, self.owner, method='PUT')
        # The sign has its price in US dollars before the test environment starts, so no later run changes it and a release can go through.
        self.set_prices()
        self.trial = host.call('/api/environments', {'name': 'New texts'}, self.owner)['id']

    def buy_much(self):
        self.buy(different=random.randint(2, len(BUSY) + 1))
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

    def set_prices(self):
        """The missing prices in a second currency, set by the worker for prices, which locks every product."""
        settings = self.insist('settings', '/api/merchant/commerce')
        job = self.insist('price job', '/api/merchant/currencies/price-jobs',
                          {'currency': 'USD', 'revision': settings['revision'], 'overwrite': False})
        until('the prices', lambda: self.insist('price job', '/api/merchant/currencies/price-jobs/' + job['id'])['state'] == 'completed')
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
    host = Installation('product_locks', '44' * 32, DB_POOL_MAX='24', TENANT_CONCURRENCY='64', OLLAMA_URL=f'http://127.0.0.1:{model.server_port}')
    shop = None
    try:
        host.install()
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
        three_price_runs(host, shop)
        passed('Of eight price runs asked for at once three wait for the worker')
    finally:
        if shop:
            shop.done.set()
        host.remove()
        model.shutdown()


if __name__ == '__main__':
    main()
