"""One shop that sells the whole time: buyers, a merchant who edits, counts stock and books payments, and a visitor, each over HTTP; every request is measured.

A client here does what a real one does with an answer that is no answer (a server error, a refusal for load, a broken connection): it sends the
same request again, an order with the same idempotency key. An answer that says that a product, a cart or an order has changed in between is
looked at again and sent anew, as on any day. What stays without a good answer after that is lost, and the caller expects none.
"""
import collections
import itertools
import json
import random
import threading
import time
import uuid
from decimal import Decimal

AGAIN = 100
ADDRESS = {'name': 'Upgrade Buyer', 'firstName': 'Upgrade', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
           'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
Sample = collections.namedtuple('Sample', 'begun took kind status trouble')


class Lost(AssertionError):
    """A request that got no answer however often it was sent."""


class SellingShop:
    """The traffic of one shop on `host` (an `Installation`) and what its clients were told, for comparison with the database."""

    def __init__(self, host, name, stock=None):
        self.host, self.lock, self.done = host, threading.Lock(), threading.Event()
        made = host.call('/api/auth/register', {'workspaceId': name, 'workspaceName': 'Upgrade laboratory', 'name': 'Upgrade owner',
                                                'email': f'{name}@example.test', 'password': 'Synthetic-upgrade-fixture-2026!'})
        self.id = made['workspace']
        self.owner = {'x-tenant': self.id, 'Authorization': 'Bearer ' + made['token']}
        self.public = {'x-tenant': self.id}
        self.samples, self.lost = [], []
        self.waiting = {}
        self.orders, self.paid, self.unpaid = {}, set(), collections.deque()
        # Lamps are only sold, crates are only counted, the sign is only edited: a purchase and a stock change of the same product by the release
        # before the one lock order wait for each other in a circle, and each circle costs whoever stands behind it another second.
        self.stock = stock or {**{f'lamp {n}': 100_000 for n in range(6)}, **{f'crate {n}': 50_000 for n in range(3)}, 'sign': 10}
        self.sold, self.counted, self.price = collections.Counter(), collections.Counter(), None
        self.products = {label: self._product(label, stock) for label, stock in self.stock.items()}

    def _product(self, label, stock):
        sku = str(uuid.uuid4())
        self.host.call('/api/merchant/products', {
            'id': sku, 'revision': 0,
            'catalog': {'active': True, 'parentId': None, 'productNumber': f'UP-{label}-{sku[:8]}', 'options': {}, 'categoryIds': []},
            'commerce': {'price': 12.5, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {'en': {'name': label, 'description': 'Synthetic upgrade fixture'}}}, self.owner)
        return sku

    # Requests

    def ask(self, kind, path, body=None, headers=None, method=None):
        """Sends one request and measures how long its client waits."""
        begun = time.monotonic()
        self.waiting[threading.get_ident()] = begun
        try:
            status, _, raw = self.host.send(path, body, headers or self.owner, method)
        except OSError as error:
            status, raw = 0, str(error).encode()
        finally:
            self.waiting.pop(threading.get_ident())
        took = time.monotonic() - begun
        try:
            value = json.loads(raw)
        except json.JSONDecodeError:
            value = {'text': raw.decode(errors='replace')}
        with self.lock:
            self.samples.append(Sample(begun, took, kind, status, f'{kind}: {status} {reason(value)}' if unanswered(status) else None))
        return status, value

    def insist(self, kind, path, body=None, headers=None, method=None, **changed):
        """The answer to a request, sent again as long as there is none; `changed` when the server says that something changed in between."""
        for _ in range(AGAIN):
            status, value = self.ask(kind, path, body, headers, method)
            if status == 200:
                return value
            if status == 409 and changed:
                return changed['changed']
            if not unanswered(status):
                raise Lost(f'{kind} was refused: {status} {reason(value)}')
            time.sleep(.2)
        raise Lost(f'{kind} got no answer in {AGAIN} attempts: {status} {reason(value)}')

    # People

    def buy(self, different=1, method=None):
        """A cart with so many different products and its order; the client remembers what it was told it had bought. `method` pays it in another
        way than the shop suggests."""
        bought = {label: random.randint(1, 3) for label in random.sample([label for label in self.stock if not label.startswith(('crate', 'sign'))], different)}
        cart = self.insist('cart', '/store-api/checkout/cart', {}, self.public)
        buyer = {**self.public, 'sw-context-token': cart['token']}
        cart = self.insist('cart line', '/store-api/checkout/cart/line-item',
                           {'items': [{'referencedId': self.products[label], 'quantity': quantity} for label, quantity in bought.items()]}, buyer)
        tag = uuid.uuid4().hex
        selection = {**cart['checkout'], 'customerEmail': f'{tag}@example.test', 'address': ADDRESS, 'billingAddress': ADDRESS}
        selection['paymentMethodId'] = method or selection['paymentMethodId']
        self.insist('cart address', '/store-api/checkout/context', {'revision': cart['revision'], 'checkout': selection}, buyer, 'PUT')
        order = None
        while order is None:
            cart = self.insist('cart', '/store-api/checkout/cart', headers=buyer)
            total = int(Decimal(str(cart['price']['totalPrice'])) * 100)
            order = self.insist('order', '/store-api/checkout/order', {}, {
                **buyer, 'Idempotency-Key': 'upgrade-' + uuid.uuid4().hex, 'x-commerce-cart-revision': str(cart['revision']),
                'x-commerce-total-minor': str(total), 'x-commerce-currency': 'EUR'}, changed=None)
        with self.lock:
            assert order['id'] not in self.orders, order['id']
            self.orders[order['id']] = total
            self.sold.update(bought)
            self.unpaid.append(order['id'])

    def look(self):
        """A visitor who leaves the cart behind."""
        self.insist('listing', '/store-api/product', {}, self.public)
        cart = self.insist('cart', '/store-api/checkout/cart', {}, self.public)
        self.insist('cart line', '/store-api/checkout/cart/line-item', {'items': [{'referencedId': self.products['lamp 0'], 'quantity': 1}]},
                    {**self.public, 'sw-context-token': cart['token']})
        time.sleep(.05)

    def change(self, label, kind, marks, edit):
        """One change of a product: read, edit, save. A save that met another one, or got no answer, starts again from what is there now;
        the mark in the description tells whether it had been saved after all."""
        mark = f'{kind} {next(marks)}'
        for _ in range(AGAIN):
            product = self.insist('product', '/api/merchant/products/' + self.products[label])
            if product['translations']['en']['description'] == mark:
                return
            body = {key: json.loads(json.dumps(product[key])) for key in ('revision', 'contentRevision', 'catalog', 'commerce', 'extra', 'translations')
                    if key in product}
            body['translations']['en']['description'] = mark
            edit(body)
            status, value = self.ask(kind, '/api/merchant/products/' + self.products[label], body, self.owner, 'PUT')
            if status == 200:
                return
            if status != 409 and not unanswered(status):
                raise Lost(f'{kind} was refused: {status} {reason(value)}')
            time.sleep(.05)
        raise Lost(f'{kind} got no answer in {AGAIN} attempts: {status} {reason(value)}')

    def edit_product(self, marks=itertools.count(1)):
        price = round(random.uniform(5, 50), 2)

        def edit(product):
            product['commerce']['price'] = price
            product['commerce'].pop('stock')
        self.change('sign', 'product edit', marks, edit)
        self.price = price
        time.sleep(.05)

    def count_stock(self, marks=itertools.count(1)):
        """Seven pieces of a product arrive that nobody buys at the moment."""
        label = random.choice([label for label in self.stock if label.startswith('crate')])

        def edit(product):
            product['commerce']['stock'] += 7
        self.change(label, 'stock change', marks, edit)
        self.counted[label] += 7
        time.sleep(.1)

    def book_payment(self):
        """The merchant records the money of an order."""
        with self.lock:
            order = self.unpaid.popleft() if self.unpaid else None
        if order is None:
            time.sleep(.05)
            return
        for _ in range(AGAIN):
            seen = self.insist('merchant order', '/api/merchant/orders/' + order)
            if seen['payment']['state'] == 'paid':
                break
            status, value = self.ask('payment', f'/api/merchant/orders/{order}/transition',
                                     {'kind': 'payment', 'state': 'paid', 'revision': seen['revision']})
            if status == 200:
                break
            if status != 409 and not unanswered(status):
                raise Lost(f'payment was refused: {status} {reason(value)}')
        else:
            raise Lost('payment got no answer')
        self.paid.add(order)

    # The run

    def open(self, buyers=3, others=None):
        def work(person):
            while not self.done.is_set():
                try:
                    person()
                except Exception as error:  # noqa: BLE001 - a client that fails is a finding, not the end of the others
                    with self.lock:
                        self.lost.append(f'{type(error).__name__}: {error}')
                    time.sleep(.2)
        people = [self.buy] * buyers + (others or [self.look, self.edit_product, self.count_stock, self.book_payment])
        self.threads = [threading.Thread(target=work, args=(person,), daemon=True) for person in people]
        for thread in self.threads:
            thread.start()
        return self

    def close(self):
        """Lets every client finish what it began and books the payments that are left."""
        self.done.set()
        for thread in self.threads:
            thread.join(timeout=120)
            assert not thread.is_alive(), 'a client still waits for an answer'
        while self.unpaid:
            self.book_payment()

    def settled(self, seconds=30):
        """Every request that is on its way now has its answer, so that what follows does not count a wait from before."""
        now = time.monotonic()
        while any(begun <= now for begun in list(self.waiting.values())):
            assert time.monotonic() < now + seconds, 'a request still waits for its answer'
            time.sleep(.02)

    def between(self, begun, ended):
        """The requests that were on their way at some time of this span."""
        with self.lock:
            return [s for s in self.samples if s.begun < ended and s.begun + s.took > begun]


def unanswered(status):
    return status in (0, 429) or status >= 500


def reason(value):
    return (value.get('errors') or [{}])[0].get('detail') or value.get('error') or json.dumps(value)[:200]


def troubles(samples):
    """The answers that were none, by request and reason."""
    return collections.Counter(s.trouble for s in samples if s.trouble)


def told(samples):
    """What a reader learns about a span: how many requests, how many got no answer at first, and the longest wait by kind."""
    longest = {}
    for sample in samples:
        longest[sample.kind] = max(longest.get(sample.kind, 0), sample.took)
    ranked = sorted(longest.items(), key=lambda pair: -pair[1])
    failed, changed = sum(troubles(samples).values()), sum(s.status == 409 for s in samples)
    return (f'{len(samples)} requests, longest wait {ranked[0][1]:.2f} s ({ranked[0][0]}), {failed} answered with an error at first, '
            f'{changed} with "changed in between"; '
            + ', '.join(f'{kind} {took:.2f} s' for kind, took in ranked[1:5]))
