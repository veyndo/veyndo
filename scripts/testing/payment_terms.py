"""Payment terms over HTTP: the shop's days, a company's own days, the date an order agrees on and the invoice that states it."""
import json
from datetime import datetime, timedelta, timezone
import secrets
import time
import urllib.request

METHODS = ('bank-transfer', 'invoice')


def day_after(days):
    """The date `days` after today, as the database counts it (UTC)."""
    return (datetime.now(timezone.utc) + timedelta(days=days)).date()


def end_of(day):
    return int(datetime(day.year, day.month, day.day, 23, 59, 59, tzinfo=timezone.utc).timestamp())


class Terms:
    """The settings, purchases and records of one shop that has payment terms."""

    def __init__(self, request, base, shop, sku):
        self.request, self.base, self.shop, self.sku = request, base, shop, sku

    def grant(self, days, methods=METHODS, expected=200):
        """Every named method grants `days`; `None` takes the term away."""
        settings = self.request('/api/merchant/commerce', headers=self.shop.auth)
        for method in settings['data']['payments']:
            if method['id'] in methods:
                method.pop('netDays', None)
                if days is not None:
                    method['netDays'] = days
        self.request('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, self.shop.auth, expected, 'PUT')

    def company(self, days, revision=0, expected=200):
        data = {'name': {'en-GB': 'Acme'}, 'active': True, 'vatId': 'DE-SYNTHETIC', **({} if days is None else {'paymentNetDays': days})}
        return self.request('/api/b2b/company.save', {'id': 'acme', 'revision': revision, 'data': data}, self.shop.auth, expected)

    def employee(self):
        """An employee who buys for the purchasing unit of the company."""
        password = 'Synthetic-' + secrets.token_hex(8) + '!'
        account = self.request('/store-api/account/register', {'name': 'Bea Buyer', 'email': f'bea-{self.shop.tenant}@example.test', 'password': password}, self.shop.public)
        buyer = {**self.shop.public, 'x-customer-token': account['customerToken']}
        customer = self.request('/store-api/account/profile', headers=buyer)['id']
        unit = {'name': {'en-GB': 'Purchasing'}, 'active': True, 'currency': 'EUR'}
        self.request('/api/b2b/unit.save', {'id': 'purchasing', 'companyId': 'acme', 'revision': 0, 'data': unit}, self.shop.auth)
        self.request('/api/b2b/member.save', {'unitId': 'purchasing', 'customerId': customer, 'revision': 0,
                                              'data': {'active': True, 'permissions': ['buy']}}, self.shop.auth)
        return buyer

    def buy(self, label, method, account=None):
        return self.shop.buy([{'referencedId': self.sku, 'quantity': 1}], label, payment=method, account=account)

    def due(self, order):
        """When the agreement of an order says its price is due, and when it was committed."""
        found = self.shop.projection(order['id'])
        return found['agreed']['dueDates']['capture_payment'], found

    def invoice(self, order, locale):
        """The printed text of the invoice of an order."""
        issued = self.request(f"/api/merchant/orders/{order['id']}/receipts", {
            'revision': self.request(f"/api/merchant/orders/{order['id']}", headers=self.shop.auth)['revision'],
            'kind': 'invoice', 'locale': locale, 'requestKey': f"invoice-{order['id']}"}, self.shop.auth)
        with urllib.request.urlopen(urllib.request.Request(self.base + issued['pdfPath'], headers=self.shop.auth), timeout=30) as answer:
            return answer.read().decode('latin-1')


def became_late(shop, sql, orders):
    """Move the due moment of each order `hours` into the past and return the orders the worker told the shop about."""
    owned = lambda order: (f"o.tenant='{shop.tenant}' AND o.node_key='capture_payment' AND o.agreement_id="
                           f"(SELECT id FROM kernel_agreements a WHERE a.tenant=o.tenant AND a.idempotency_key='checkout:order:{order}')")
    sql('BEGIN; SET LOCAL session_replication_role=replica; ' + ''.join(
        f"UPDATE kernel_obligations o SET due_at=now()-interval '{hours} hours' WHERE {owned(order)}; " for order, hours in orders.items()) + 'COMMIT')
    told = f"SELECT data->>'orderId' FROM outbox WHERE tenant='{shop.tenant}' AND kind='obligation.overdue' ORDER BY id"
    deadline = time.monotonic() + 60
    while not (found := sql(told).split()) and time.monotonic() < deadline:
        time.sleep(.5)
    time.sleep(3)  # The next passes of the worker find nothing new.
    assert sql(told).split() == found, found
    return found


def verify(request, base, shop, sku, sql, check):
    terms = Terms(request, base, shop, sku)
    for refused in (0, 366):
        terms.grant(refused, expected=400)
    terms.grant(30, ['demo-card'], expected=400)
    terms.grant(30)
    today, order = day_after(0), terms.buy('net-30', 'bank-transfer')
    last = day_after(30)
    if today != day_after(0):  # Midnight passed between the two reads.
        order, last = terms.buy('net-30-again', 'bank-transfer'), day_after(30)
    first = order
    assert order['cart']['paymentMethod']['netDays'] == 30, order['cart']['paymentMethod']
    assert order['cart']['paymentTerms'] == {'netDays': 30, 'dueDate': last.isoformat()}, order['cart']['paymentTerms']
    due, found = terms.due(order)
    assert due == end_of(last), (due, last)
    owed = request(f"/api/merchant/commerce/orders/{order['id']}/obligations", headers=shop.auth)
    [payment] = [step for step in owed['obligations'] if step['nodeKey'] == 'capture_payment']
    assert payment['dueAt'] == due and payment['state'] in ('ready', 'pending'), payment
    check('An order on 30 days net agrees on the end of the thirtieth day; a term of 0 or 366 days or for a payment that happens at once is refused')

    company = request('/api/merchant/receipts/settings', headers=shop.auth)
    request('/api/merchant/receipts/settings', {'revision': company['revision'], 'data': {'name': 'Terms Seller', 'address': 'Road 1', 'taxId': 'TEST-ONLY'}}, shop.auth, method='PUT')
    printed = terms.invoice(order, 'de')
    assert f'Zahlbar innerhalb von 30 Tagen, bis {last:%d.%m.%Y}' in printed, printed[:2000]

    terms.grant(14)
    assert terms.due(order)[1]['agreed'] == found['agreed']
    second = terms.buy('net-14', 'bank-transfer')
    due, _ = terms.due(second)
    assert due in (end_of(day_after(14)), end_of(day_after(13))), due
    paid = terms.buy('at-once', 'demo-card')
    assert 'paymentTerms' not in paid['cart'] and 'Payable' not in terms.invoice(paid, 'en')
    check('The invoice states the days and the last day; a new term of the shop holds for new orders and a payment that happens at once has none')

    terms.company(366, expected=400)
    saved = terms.company(60)
    buyer = terms.employee()
    order = terms.buy('company-60', 'invoice', buyer)
    due, _ = terms.due(order)
    assert order['cart']['paymentTerms']['netDays'] == 60 and due == end_of(datetime.fromisoformat(order['cart']['paymentTerms']['dueDate'])), order['cart']['paymentTerms']
    assert datetime.fromisoformat(order['cart']['paymentTerms']['dueDate']).date() in (day_after(60), day_after(59)), order['cart']['paymentTerms']
    terms.company(0, saved['revision'])
    at_once = terms.buy('company-0', 'invoice', buyer)
    due, found = terms.due(at_once)
    committed = int(sql(f"SELECT extract(epoch FROM created_at)::bigint FROM kernel_agreements WHERE tenant='{shop.tenant}' AND id='{found['agreement']['id']}'"))
    assert 'paymentTerms' not in at_once['cart'] and due == committed, (due, committed, json.dumps(at_once['cart'].get('paymentTerms')))
    terms.company(None, saved['revision'] + 1)
    assert terms.buy('company-shop', 'invoice', buyer)['cart']['paymentTerms']['netDays'] == 14
    terms.grant(None)
    check('A company pays by its own term, 0 days means with the order, and without one the term of the shop holds')

    assert became_late(shop, sql, {first['id']: 25, second['id']: 23}) == [first['id']]
    owed = request(f"/api/merchant/commerce/orders/{first['id']}/obligations", headers=shop.auth)
    [payment] = [step for step in owed['obligations'] if step['nodeKey'] == 'capture_payment']
    assert payment['overdueAt'] and payment['state'] == 'ready', payment
    check('A day after the last day to pay the worker tells once that the payment is late, and the order says so')
