#!/usr/bin/env python3
"""Agreed terms over HTTP: an agreement keeps tariff, price rule and dates of its commit across a new model version and a server restart, a payment term of the shop or a company sets the due date and stands on the invoice, and the price code of a shop serves that shop alone; synthetic data only."""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from decimal import Decimal
import hashlib
import json
import os
import socket
import subprocess
import time
import urllib.error
import urllib.request
import uuid

from testing import payment_terms
from testing.database import psql, target
from testing.eis_contract_suite import make_wit_component_wat
from testing.runtime import ROOT, serve, stop
from testing.published_sale import COMMERCE
from testing.usage_agreement import bind, publish_tariff

SUFFIX = uuid.uuid4().hex[:10]
EIS = COMMERCE + 'eis/'
READING = {'unit': 'reading', 'baseMinor': 2900, 'includedUnits': 1000}
RULE = {'portId': 'house.rule', 'version': '1.0.0'}
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    PORT = probe.getsockname()[1]
BASE = f'http://127.0.0.1:{PORT}'
ENV = {**os.environ, 'BASE_URL': BASE, 'BIND_ADDR': f'127.0.0.1:{PORT}'}


def answer(path, body=None, headers=None, method=None):
    """The status and the body of a request, whatever they are."""
    call = urllib.request.Request(
        BASE + path, data=None if body is None else json.dumps(body).encode(),
        headers={'Content-Type': 'application/json', **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(call, timeout=45) as answered:
            status, raw = answered.status, answered.read()
    except urllib.error.HTTPError as error:
        status, raw = error.code, error.read()
    try:
        return status, json.loads(raw)
    except json.JSONDecodeError:
        return status, {'text': raw.decode(errors='replace')}


def request(path, body=None, headers=None, expected=200, method=None):
    status, value = answer(path, body, headers, method)
    assert status == expected, (path, status, expected, value)
    return value


def sql(statement, fails=False):
    container, user, database = target()
    run = subprocess.run(psql(container, user, database, '-XqtA', '-v', 'ON_ERROR_STOP=1', '-c', statement), text=True, capture_output=True)
    assert (run.returncode != 0) == fails, (statement, run.stdout, run.stderr)
    return run.stderr if fails else run.stdout.strip()


def minor(amount):
    return int(Decimal(str(amount)) * 100)


def check(text):
    print('PASS', text, flush=True)


class Server:
    """The process under test. A restart leaves it nothing but the database."""

    def __init__(self):
        self.log = (ROOT / 'artifacts/agreed-terms-server.log').open('w')
        self.process = serve(ENV, BASE, self.log)

    def restart(self):
        stop(self.process)
        self.process = serve(ENV, BASE, self.log)

    def close(self):
        stop(self.process)
        self.log.close()


class Shop:
    """A merchant with a shop of its own and the calls the checks below repeat."""

    def __init__(self, label):
        name = f'{label}-{SUFFIX}'
        made = request('/api/auth/register', {'name': 'Terms test', 'email': f'{name}@example.test', 'password': 'Synthetic-terms-2026!', 'workspaceId': name, 'workspaceName': label})
        self.tenant = made['workspace']
        self.public = {'x-tenant': self.tenant}
        self.auth = {**self.public, 'Authorization': 'Bearer ' + made['token']}
        self.calls = 0

    def execute(self, verb, args, expected=200):
        self.calls += 1
        return request(EIS + 'execute', {'verb': verb, 'args': args}, {**self.auth, 'Idempotency-Key': f'terms-{verb}-{self.calls}'}, expected)

    def setup(self, definitions):
        """Publish parties, models and offers of the shop."""
        return request(EIS + 'setup', definitions, self.auth)

    def measure(self, subscription, period, units):
        request(COMMERCE + 'metering/record', {'subscriptionId': subscription, 'externalEventId': f'{subscription}-{period}', 'source': 'meter-1',
                'meterUnit': 'reading', 'quantity': units, 'periodKey': period}, self.auth)

    def close(self, subscription, period, expected=200, **stated):
        return request(COMMERCE + 'metering/rate', {'subscriptionId': subscription, 'periodKey': period, **stated}, self.auth, expected)

    def bill(self, subscription, period, units=1300):
        self.measure(subscription, period, units)
        bill = self.close(subscription, period)
        assert bill['rated']['totalMinor'] == bill['kernelTotalMinor'], bill
        return bill['kernelTotalMinor']

    def projection(self, order):
        return request(f'/api/merchant/orders/{order}/projection', headers=self.auth)

    def rules(self):
        return {(e['portId'], e['version'], e['artifactDigest']) for e in request(EIS + 'evaluators', headers=self.auth)['evaluators']}

    def product(self, price, name='Meter plan'):
        sku = str(uuid.uuid4())
        request('/api/merchant/products', {
            'id': sku, 'revision': 0,
            'catalog': {'active': True, 'parentId': None, 'productNumber': f'T-{sku[:8]}', 'options': {}, 'categoryIds': []},
            'commerce': {'price': price, 'taxRate': 19, 'stock': 50, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                         'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {'en': {'name': name, 'description': 'Reading service'}}}, self.auth)
        return sku

    def buy(self, items, label, account=None, **chosen):
        """A guest buys the items in the shop, or the employee of a company with an `account`, with the choices the test
        states for the checkout. Items that need the cart of the buyer, such as a held time, are made for it."""
        return self.place(*self.fill(items, account, **chosen), label)

    def fill(self, items, account=None, **chosen):
        """The buyer and a cart that is ready to be ordered."""
        cart = request('/store-api/checkout/cart', {}, account or self.public)
        buyer = {**(account or self.public), 'sw-context-token': cart['token']}
        if account:
            request('/store-api/b2b/select', {'unitId': 'purchasing', 'revision': cart['revision']}, buyer)
        policy = request('/store-api/legal', headers=buyer)
        request('/store-api/privacy/consent', {'policyVersion': policy['policyVersion'], 'choices': {'analytics': False}}, buyer, method='PUT')
        cart = request('/store-api/checkout/cart/line-item', {'items': items(buyer) if callable(items) else items}, buyer)
        address = {'name': 'Terms Buyer', 'firstName': 'Terms', 'lastName': 'Buyer', 'street': 'Hauptstr 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
        guest = {} if account else {'customerEmail': f'buyer-{SUFFIX}@example.test'}
        chosen = {**cart['checkout'], **guest, 'address': address, 'billingAddress': address, **chosen}
        return buyer, request('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, buyer, method='PUT')

    def place(self, buyer, cart, label, expected=200):
        return request('/store-api/checkout/order', {}, {
            **buyer, 'Idempotency-Key': f'{label}-{SUFFIX}', 'x-commerce-cart-revision': str(cart['revision']),
            'x-commerce-total-minor': str(minor(cart['price']['totalPrice'])), 'x-commerce-currency': 'EUR'}, expected)


def metered_plan(shop, sku, plan, version, per_unit, period=None):
    """Publish a version of the plan, and the cart line that buys it."""
    publish_tariff(request, shop.auth, plan, {**READING, 'minorPerUnit': per_unit}, version, product=sku, period=period)
    return metered_line(shop, sku, plan, version)


def metered_line(shop, sku, plan, version='1.0.0'):
    return {'referencedId': sku, 'quantity': 1, 'offer': {
        'offerId': f'offer:{plan}@{version}', 'offerVersion': 1, 'lineId': 'usage-billing:usage-meter',
        'subject': {'tenant': shop.tenant, 'source': 'orders', 'resourceType': 'meter', 'id': f'meter-{plan}', 'version': '1'},
        'commitment': {'kind': 'process_usage'},
        'charge': {'kind': 'metered', 'unit': 'reading', 'included': 1000, 'timing': 'arrears'}}}


def tariff_of(agreed):
    return next(position['tariff'] for position in agreed['terms'][-1]['terms']['positions'] if 'tariff' in position)


def stored_terms(shop):
    return sql(f"SELECT id||terms::text FROM kernel_agreements WHERE tenant='{shop.tenant}' ORDER BY id")


def verify_order_price(shop, order, started):
    """The price rule of a checkout received the server's time and the cart's own tax."""
    agreed = shop.projection(order['id'])
    row = json.loads(sql(f"SELECT valuation_output FROM kernel_quotes WHERE tenant='{shop.tenant}' AND id='{agreed['agreement']['quoteId']}'"))
    total = minor(order['amountTotal'])
    tax = total - minor(order['amountNet'])
    rates = {part['taxRate'] for line in order['cart']['lineItems'] for part in line['price']['calculatedTaxes']}
    assert tax > 0 and rates == {19}, (tax, rates)
    assert started <= row['pricedAt'] <= time.time() + 1, (started, row)
    assert row['totalMinor'] == total and row['taxBasis'] == 'gross', row
    assert [(part['taxBps'], part['taxMinor'], part['baseMinor']) for part in row['taxBreakdown']] == [(1900, tax, total - tax)], row
    # The rule signs the input it was given: only this time and this tax lead to its digest.
    given = {'selectionKey': f"order:{order['id']}", 'unitMinor': total, 'quantity': 1, 'usageUnits': 0, 'taxBps': 1900, 'currency': 'EUR',
             'timeEpochSecs': row['pricedAt'], 'context': None}
    lock = agreed['agreement']['modelLockId']
    given['context'] = {'cartId': order['cart']['id'], 'itemCount': '1', 'modelId': lock, 'taxBasis': 'gross',
                        'taxes': json.dumps(row['taxBreakdown'], separators=(',', ':'), sort_keys=True)}

    def digest(value):
        return hashlib.sha256(json.dumps(value, separators=(',', ':'), ensure_ascii=False).encode()).hexdigest()

    assert digest(given) == row['inputDigest'], (given, row)
    assert digest({**given, 'timeEpochSecs': 1700000000}) != row['inputDigest']
    return agreed


def verify_due_dates(shop, sku):
    """A plain order is due as it promises: the payment at once, the goods by the last promised day."""
    order = shop.buy([{'referencedId': sku, 'quantity': 1}], 'goods')
    found = shop.projection(order['id'])
    due = json.loads(sql(f"SELECT jsonb_object_agg(node_key, extract(epoch FROM due_at)::bigint) FROM kernel_obligations WHERE tenant='{shop.tenant}' "
                         f"AND due_at IS NOT NULL AND agreement_id='{found['agreement']['id']}'"))
    committed = int(sql(f"SELECT extract(epoch FROM created_at)::bigint FROM kernel_agreements WHERE tenant='{shop.tenant}' AND id='{found['agreement']['id']}'"))
    last = max(datetime.fromisoformat(d['deliveryDate']['latest'].replace('Z', '+00:00')) for d in order['deliveries'])
    end = int(datetime(last.year, last.month, last.day, 23, 59, 59, tzinfo=timezone.utc).timestamp())
    assert end > committed and sorted(due.values()) == [committed, end, end], (due, committed, end)
    assert found['agreed']['dueDates'] == due, found['agreed']
    check('The payment of an order is due at its commit, dispatch and delivery on the last promised day')


def verify_plans(shop):
    """Version 1 is bought in the shop and bound by the merchant; version 2 of the same plan costs more per unit."""
    plan, sku = f'water-{SUFFIX}', shop.product(119.0)
    line = metered_plan(shop, sku, plan, '1.0.0', 2)
    started = int(time.time())
    first = shop.buy([line], 'first')
    order = verify_order_price(shop, first, started)
    agreed = order['agreed']
    terms = agreed['terms'][0]['terms']
    assert terms['model'] == {'id': plan, 'version': '1.0.0', 'digest': order['agreement']['modelLockDigest']}, terms
    assert terms['priceRule']['portId'] == 'veyndo.order.valuation' and len(terms['priceRule']['digest']) == 64, terms
    assert terms['currency'] == {'code': 'EUR', 'minorDigits': 2} and terms['taxBasis'] == 'gross', terms
    assert tariff_of(agreed)['minorPerUnit'] == 2, terms
    amounts = [(p['taxBps'], p['amount']['totalMinor'], p['amount']['taxMinor']) for p in terms['positions'] if 'amount' in p]
    assert amounts[0] == (1900, 11900, 1900) and sum(total for _, total, _ in amounts) == minor(first['amountTotal']), amounts
    check('The agreement of an order states model, price rule with digest, positions with the cart tax, tariff and currency; its price rule received the server time')
    verify_due_dates(shop, sku)
    payment_terms.verify(request, BASE, shop, sku, sql, check)

    published = publish_tariff(request, shop.auth, plan, {**READING, 'minorPerUnit': 2}, '1.0.0', product=sku)
    bind(request, shop.auth, f'bound-{SUFFIX}', plan, published)
    second = shop.buy([metered_plan(shop, sku, plan, '2.0.0', 5)], 'second')
    agreements = {first['id']: 3500, f'bound-{SUFFIX}': 3500, second['id']: 4400}
    before = stored_terms(shop)
    for agreement, amount in agreements.items():
        assert shop.bill(agreement, '2027-01') == amount, (agreement, amount)
    assert stored_terms(shop) == before
    check('With version 2 at another unit price, agreements of version 1 close their period with the old amount and those of version 2 with the new one')
    return agreements


def verify_no_own_tariff(shop, agreements):
    """No surface takes a price from the request."""
    agreement = next(iter(agreements))
    shop.measure(agreement, '2027-09', 1300)
    for stated in ({'tariff': {**READING, 'minorPerUnit': 1}}, {'tariffVersion': 'v9'}, {'currency': 'EUR'}, {'meterUnit': 'reading'}):
        refused = shop.close(agreement, '2027-09', 422, **stated)
        assert f'unknown field `{next(iter(stated))}`' in refused['text'], refused
    call = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {
        'name': 'commerce.metering.rate', 'arguments': {'subscriptionId': agreement, 'periodKey': '2027-09', 'tariff': {**READING, 'minorPerUnit': 1}}}}
    answer = request('/mcp', call, shop.auth)
    assert answer.get('error') or answer['result']['isError'], answer
    tools = {tool['name']: tool for tool in request('/mcp', {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/list'}, shop.auth)['result']['tools']}
    offered = tools['commerce.metering.rate']['inputSchema']
    assert set(offered['properties']) == {'subscriptionId', 'periodKey', 'approvalDigest'} and offered['additionalProperties'] is False, offered
    kernel = shop.projection(agreement)['agreement']['id']
    for stated in ({'unitMinorPerUnit': 1}, {'currency': 'EUR'}, {'valuationPortId': 'eval.linear@1.0.0'}):
        refused = shop.execute('close_billing_period', {'agreementId': kernel, 'periodKey': '2027-09', **stated}, 400)
        assert 'unknown field' in json.dumps(refused), refused
    assert shop.close(agreement, '2027-09')['kernelTotalMinor'] == agreements[agreement]
    check('A period close that states a tariff, a currency or a price rule is refused over HTTP, MCP and EIS; the agreement bills its own')


def metered_model(rule, per_unit, version='1.0.0'):
    """A model that pins a price rule of its shop and publishes a tariff."""
    return {
        'modelId': 'house-plan', 'version': version, 'requiredCapabilities': [], 'pinnedPorts': {'valuation': {**RULE, 'runtimeKind': 'wasmComponent', 'digest': rule}},
        'parameters': {}, 'values': {}, 'edges': [], 'submodels': [], 'crossEdges': [], 'exports': [],
        'obligations': [{'nodeKey': 'usage', 'debtorParty': 'buyer', 'creditorParty': 'merchant', 'typeUri': 'veyndo:usage:meter', 'state': 'ready',
                         'triggerKind': 'manual', 'payload': {'tariff': {'unit': 'reading', 'minorPerUnit': per_unit, 'taxBasis': 'net', 'currency': 'EUR'}}}]}


def open_house_plan(shop, wat):
    """Register the shop's rule, offer a model that pins it and commit an agreement on it."""
    rule = request(EIS + 'evaluators', {**RULE, 'sourceWat': wat, 'unitSchema': {}}, shop.auth)['evaluator']['artifactDigest']
    request(EIS + 'setup', {
        'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
        'mandates': [{'id': 'm-self', 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}],
        'blueprints': [metered_model(rule, 10)],
        'offers': [{'id': 'house', 'modelLockId': 'house-plan@1.0.0', 'offerVersion': 1, 'parameters': {'unitMinor': 1000, 'currency': 'EUR'}, 'active': True}],
    }, shop.auth)
    quoted = quote(shop)
    made = shop.execute('commit_agreement', {'quoteId': quoted['id']})['result']['agreement']['id']
    return {'rule': rule, 'price': quoted['totalMinor'], 'agreement': made}


def quote(shop, expected=200, **named):
    answer = shop.execute('request_quote', {'offerId': 'house', 'offerVersion': 1, **named, 'valuationInput': {
        'selectionKey': 'plan', 'unitMinor': 1000, 'quantity': 3, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR', 'timeEpochSecs': 1}}, expected)
    return answer['result']['quote'] if expected == 200 else answer


def house_bill(shop, plan, period, expected=200):
    shop.execute('record_meter_reading', {'agreementId': plan['agreement'], 'periodKey': period, 'meterKey': 'm', 'quantity': 40, 'unit': 'reading'})
    return shop.execute('close_billing_period', {'agreementId': plan['agreement'], 'periodKey': period}, expected)


def surcharge(minor):
    """A price rule: amount times quantity, plus a surcharge of its own."""
    return make_wit_component_wat(f'(i64.add (i64.mul (local.get $unit_minor) (local.get $total_units)) (i64.const {minor}))')


def verify_two_rules(one, two, third):
    """Two shops register different code under the same name in one process."""
    plans = {one: open_house_plan(one, surcharge(700)), two: open_house_plan(two, surcharge(50))}
    assert plans[one]['rule'] != plans[two]['rule']
    for _ in range(2):
        assert (quote(one)['totalMinor'], quote(two)['totalMinor']) == (3700, 3050)
        assert (quote(one, valuationPortId='house.rule')['totalMinor'], quote(two, valuationPortId='house.rule@1.0.0')['totalMinor']) == (3700, 3050)
    assert (plans[one]['price'], plans[two]['price']) == (3700, 3050)
    amounts = [house_bill(shop, plan, '2027-01')['result']['bill']['totalMinor'] for shop, plan in plans.items()]
    assert amounts == [40 * 10 + 700, 40 * 10 + 50], amounts
    named = {shop: {row for row in shop.rules() if row[0] == RULE['portId']} for shop in (one, two, third)}
    assert named == {one: {(*RULE.values(), plans[one]['rule'])}, two: {(*RULE.values(), plans[two]['rule'])}, third: set()}, named
    check('Two shops with an equally named price rule each quote and bill with their own code in one process, and neither sees the other')

    only = request(EIS + 'evaluators', {'portId': 'only.one', 'version': '1.0.0', 'sourceWat': surcharge(1), 'unitSchema': {}}, one.auth)['evaluator']
    refused = quote(two, 400, valuationPortId=only['id'])
    assert 'not registered' in json.dumps(refused), refused
    assert only['mcpToolName'] not in {tool['name'] for tool in request('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}, two.auth)['result']['tools']}
    foreign = metered_model(plans[one]['rule'], 10, '9.0.0')
    offers = [{'id': 'foreign', 'modelLockId': 'house-plan@9.0.0', 'offerVersion': 1, 'parameters': {'unitMinor': 1000, 'currency': 'EUR'}, 'active': True}]
    request(EIS + 'setup', {'blueprints': [foreign], 'offers': offers}, two.auth)
    missing = two.execute('request_quote', {'offerId': 'foreign', 'offerVersion': 1, 'valuationInput': {
        'selectionKey': 'plan', 'unitMinor': 1000, 'quantity': 3, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR', 'timeEpochSecs': 1}}, 409)
    assert plans[one]['rule'] in json.dumps(missing), missing
    check("A shop cannot use another shop's rule by name or by digest")

    for native in ('eval.linear', 'veyndo.linear.valuation', 'veyndo.order.valuation'):
        request(EIS + 'evaluators', {'portId': native, 'version': '7.0.0', 'sourceWat': surcharge(0), 'unitSchema': {}}, one.auth, 409)
    request(EIS + 'evaluators', {**RULE, 'sourceWat': surcharge(701), 'unitSchema': {}}, one.auth, 409)
    assert {row for row in one.rules() if row[0] == RULE['portId']} == named[one]
    check('A shop cannot take the name of a rule of the host, and other code under a stored name and version is refused')
    return plans


def verify_restart(server, shop, agreements, plans):
    """After a restart the same terms and the same code decide."""
    before = stored_terms(shop)
    for statement in (
        f"UPDATE kernel_agreements SET terms=jsonb_set(terms,'{{positions}}','[]') WHERE tenant='{shop.tenant}'",
        f"UPDATE kernel_obligations SET due_at=now() WHERE tenant='{shop.tenant}' AND due_at IS NOT NULL",
    ):
        sql(statement, fails=True)
    assert stored_terms(shop) == before
    check('The database refuses to change stored terms and due dates')

    server.restart()
    for agreement, amount in agreements.items():
        assert shop.bill(agreement, '2027-02') == amount, (agreement, amount)
    assert stored_terms(shop) == before
    check('After a server restart the next periods close with the agreed amounts of each version')
    # The shop that registered last is served first, so the order of loading decides nothing.
    amounts = [house_bill(owner, plan, '2027-02')['result']['bill']['totalMinor'] for owner, plan in reversed(plans.items())]
    assert amounts == [40 * 10 + 50, 40 * 10 + 700], amounts
    check('After a restart each shop loads its own code again')


def verify_missing_code(server, shop, other, plans):
    """Code that is gone is reported by its digest; no other rule takes its place."""
    rule = plans[shop]['rule']
    sql(f"DELETE FROM kernel_evaluator_registry WHERE tenant='{shop.tenant}' AND artifact_digest='{rule}'")
    ledger = f"SELECT count(*) FROM kernel_ledger_transactions WHERE tenant='{shop.tenant}'"
    posted = sql(ledger)
    server.restart()
    refused = house_bill(shop, plans[shop], '2027-03', 409)
    assert rule in json.dumps(refused) and sql(ledger) == posted, refused
    quote(shop, 409)
    assert house_bill(other, plans[other], '2027-03')['result']['bill']['totalMinor'] == 40 * 10 + 700
    again = request(EIS + 'evaluators', {**RULE, 'sourceWat': surcharge(50), 'unitSchema': {}}, shop.auth)
    assert again['evaluator']['artifactDigest'] == rule, again
    closed = shop.execute('close_billing_period', {'agreementId': plans[shop]['agreement'], 'periodKey': '2027-03'})
    assert closed['result']['bill']['totalMinor'] == 40 * 10 + 50 and sql(ledger) != posted, closed
    check('A period whose price code is missing fails with its digest and posts nothing; the same code registered again closes it')


def verify_moved_plan(source, target):
    """A plan handed over to another shop keeps its tariff there, also when only its definition was kept."""
    plan = f'moved-{SUFFIX}'
    published = {version: publish_tariff(request, source.auth, plan, {**READING, 'minorPerUnit': price}, version) for version, price in (('1.0.0', 2), ('2.0.0', 5))}
    bundle = request(COMMERCE + 'handover/export', {'profileId': 'usage-billing', 'operatorApproved': True}, source.auth)
    moved = [definition for definition in bundle['definitions'] if definition['id'] == plan]
    assert len(moved) == 2, bundle['definitions']
    handed = {'profile': bundle['profile'], 'definitions': moved}
    for definition in moved:
        broken = json.loads(json.dumps(definition))
        broken['values']['commitments'][0]['tariff']['minorPerUnit'] = -1
        request(COMMERCE + 'handover/import', {**handed, 'definitions': [broken]}, target.auth, 400)
        del broken['values']['composedOf']
        request(COMMERCE + 'handover/import', {**handed, 'definitions': [broken]}, target.auth, 400)
    for _ in range(2):
        request(COMMERCE + 'handover/import', handed, target.auth)
    offers = sql(f"SELECT string_agg(id, ',' ORDER BY id) FROM kernel_offers WHERE tenant='{target.tenant}' AND active")
    assert offers == f'offer:{plan}@1.0.0,offer:{plan}@2.0.0', offers
    # A shop that took the plan over earlier has the definition alone.
    sql(f"DELETE FROM kernel_offers WHERE tenant='{target.tenant}' AND model_lock_id='{plan}@2.0.0'; DELETE FROM kernel_model_locks WHERE tenant='{target.tenant}' AND id='{plan}@2.0.0'")
    for version, amount in (('1.0.0', 3500), ('2.0.0', 4400)):
        bind(request, target.auth, f'{plan}-{version}', plan, published[version], version)
        assert target.bill(f'{plan}-{version}', '2027-01') == amount, version
    locks = f"SELECT string_agg(id||digest, ',' ORDER BY id) FROM kernel_model_locks WHERE model_id='{plan}' AND tenant="
    assert sql(f"{locks}'{source.tenant}'") == sql(f"{locks}'{target.tenant}'")
    check('A plan handed over to another shop bills there with the tariff it was published with')


def verify_parallel_registration(shop):
    """The same rule registered at the same time is stored once and every call succeeds; other code under its name is refused."""
    def register(minor):
        call = {'portId': f'race.{SUFFIX}', 'version': '1.0.0', 'sourceWat': surcharge(minor), 'unitSchema': {}}
        try:
            return request(EIS + 'evaluators', call, shop.auth)['evaluator']['artifactDigest']
        except AssertionError as refused:
            return refused.args[0][1]
    with ThreadPoolExecutor(8) as pool:
        same = list(pool.map(register, [5] * 8))
        assert len(set(same)) == 1 and len(same[0]) == 64, same
        assert list(pool.map(register, range(6, 14))) == [409] * 8
    check('A price rule registered by several calls at once is stored once; other code under its name is refused')


def main():
    server = Server()
    try:
        one, two, third = (Shop(label) for label in ('terms-one', 'terms-two', 'terms-three'))
        agreements = verify_plans(one)
        verify_no_own_tariff(one, agreements)
        plans = verify_two_rules(one, two, third)
        verify_moved_plan(one, third)
        verify_parallel_registration(one)
        verify_restart(server, one, agreements, plans)
        verify_missing_code(server, two, one, plans)
    finally:
        server.close()
    print('PASS agreed terms: versions, restart, rules per shop, handover, refused prices')


if __name__ == '__main__':
    main()
