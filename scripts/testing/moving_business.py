"""A shop in the middle of its business, and how that business goes on after the shop has moved.

`Business` owes and holds one of everything: a rental with a deposit, a machine whose access, hours, inspection and partner share follow its loan, an open usage period, a partly paid order, a partner payout that is due and one whose answer was lost, a partner who still owes a part of what a refund took back,
a payment nobody knows the outcome of, a price rule in Wasm, an agreement whose tariff was changed, a personal agent and a purchasing unit with a part of their limits used,
an uploaded file and a generated page. All of it is made over HTTP; time alone is moved in the database, and the signed package a part of the business came from is
written there as a release records it.
"""
from datetime import datetime, timedelta, timezone
import hashlib
import hmac
import json
import os
import subprocess
import sys
import time
import urllib.request
import uuid

from testing import app_price_rules, published_sale
from testing.app_approval import consent
from testing.business_records import COMMERCE, Shop
from testing.installation import until
from testing.move_provider import DESK, TOKEN, payment_app
from testing.runtime import ROOT
from testing.spending import Desk, Shopper
from testing.usage_agreement import publish_tariff

PASSWORD = 'Synthetic-records-password-2026!'
METHOD = 'example-payments-wallet'
DAY = 86400
DEPOSIT, UNITS, DUG = 5000, 1300, 5
# What one pencil costs; the agent may spend three in a month, its unit four.
PENCIL = 2500
FIRST = {'unit': 'reading', 'baseMinor': 2900, 'includedUnits': 1000, 'minorPerUnit': 2}
SECOND = {**FIRST, 'baseMinor': 9900, 'minorPerUnit': 7}
# The parts of the hire: a day of the machine costs 20.00 with ten hours included, and 1.50 for each further one.
HIRED = published_sale.LOAN, published_sale.ACCESS, published_sale.USAGE, published_sale.SERVICE
HOURS = {'unit': 'reading', 'baseMinor': 2000, 'includedUnits': 10, 'minorPerUnit': 150}
GLASS = COMMERCE + '/glass/'


def totp(secret):
    """The code of an authenticator app for this moment (RFC 6238)."""
    import base64
    counter = int(time.time() // 30).to_bytes(8, 'big')
    digest = hmac.new(base64.b32decode(secret + '=' * (-len(secret) % 8)), counter, hashlib.sha1).digest()
    at = digest[-1] & 15
    return f"{(int.from_bytes(digest[at:at + 4], 'big') & 0x7FFFFFFF) % 1000000:06}"


def second_factor(host, headers, password=PASSWORD):
    """Turns the second factor on; returns the headers of the new session and the recovery codes."""
    begun = host.call('/api/auth/mfa/enroll', {'password': password}, headers)
    done = host.call('/api/auth/mfa/confirm', {'password': password, 'revision': begun['revision'], 'code': totp(begun['secret'])}, headers)
    return {**headers, 'Authorization': 'Bearer ' + done['session']['token']}, done['recoveryCodes']


def upload(host, headers, path, name, kind, content, fields=()):
    mark = uuid.uuid4().hex
    parts = [f'--{mark}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'.encode() for key, value in fields]
    parts += [f'--{mark}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {kind}\r\n\r\n'.encode(), content, f'\r\n--{mark}--\r\n'.encode()]
    request = urllib.request.Request(host.base + path, data=b''.join(parts), headers={**headers, 'Content-Type': f'multipart/form-data; boundary={mark}'})
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)


def measure(host, shop):
    """Lets the real quality runner build the waiting pages of one shop and look at them in a browser."""
    mounted = ROOT / 'target/tmp'
    mounted.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, 'GLASS_QA_SIGNING_KEY': host.env['GLASS_QA_SIGNING_KEY'], 'TMPDIR': str(mounted)}
    run = subprocess.run([sys.executable, str(ROOT / 'scripts/glass_qa_runner.py'), '--base', host.base, '--tenant', shop], env=env, capture_output=True, text=True, timeout=600)
    assert run.returncode == 0, run.stdout[-2000:] + run.stderr[-2000:]
    return {found['digest'] for line in run.stdout.splitlines() if line.startswith('{') and (found := json.loads(line))['event'] == 'measured' and found['passed']}


class Business:
    def __init__(self, host, provider, name):
        self.host, self.provider, self.name = host, provider, name
        self.shop = Shop(host.call, name)
        self.orders, self.attempts, self.buyers = {}, {}, {}

    @property
    def owner(self):
        return self.shop.owner

    def at(self, host, headers):
        """The same business, continued at another installation."""
        self.host, self.shop.req, self.shop.owner = host, host.call, {**headers, 'x-tenant': self.name}
        self.desk.base, self.desk.owner = host.base, self.shop.owner

    def run(self):
        """Everything the shop owes and holds when it leaves."""
        self.connect()
        self.lend()
        self.meter()
        self.hire()
        self.part_paid()
        self.unknown_payment()
        self.debt()
        self.partners()
        self.price_rule()
        self.change_terms()
        self.spend()
        self.try_out()
        self.attach_file()
        self.page = self.generate_page()
        self.origin = self.come_from_a_package()
        return self

    def connect(self):
        """The provider account with its payment method and the app that makes payouts."""
        for app in (payment_app(), DESK):
            self.host.call('/api/apps', consent({'manifest': app}), self.owner)
        self.onboard()
        settings = self.host.call('/api/merchant/commerce', headers=self.owner)
        next(method for method in settings['data']['payments'] if method['id'] == METHOD)['active'] = True
        self.host.call('/api/merchant/commerce', settings, self.owner, method='PUT')

    def onboard(self):
        self.host.call('/api/payment-providers/example_payments/onboarding',
                       {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True}, self.owner)

    def lend(self):
        """A rental that has been handed over and holds a deposit."""
        shop, now = self.shop, int(time.time())
        shop.post('/capacity/pools', {'resourceKey': 'drills', 'totalCapacity': 2, 'unit': 'device'})
        self.rental_offer = shop.publish('tools', shop.product('Drill for a week'), 'drills')
        order = self.orders['rental'] = shop.rent(self.rental_offer, (now - DAY, now + 6 * DAY))
        made = shop.post('/rentals', {'id': 'drill-1', 'orderId': order, 'resourceKey': 'drills', 'depositMinor': DEPOSIT, 'startsAt': now - DAY, 'endsAt': now + 6 * DAY})
        shop.post('/rentals/transition', {'id': 'drill-1', 'action': 'handover', 'revision': made['revision']})

    def rental(self):
        return next(row for row in self.shop.records('rentals', query='drill-1')['elements'] if row['id'] == 'drill-1')

    def meter(self):
        """An agreement on version 1 with readings in a period that has not been billed; the shop bills it by itself once the day is over."""
        call = self.host.call
        self.metered = publish_tariff(call, self.owner, 'readings', FIRST, period='day', texts={'en': {'name': 'Meter readings'}, 'de': {'name': 'Zählerstände'}})
        published_sale.bind(call, self.owner, 'meter-7', {**self.metered, 'modelId': 'readings'})
        self.period = (datetime.now(timezone.utc).date() - timedelta(days=2)).isoformat()
        self.host.sql(f"UPDATE kernel_billing_schedule SET period_key='{self.period}', close_at=now()+interval '1 hour', available_at=now()+interval '1 hour' WHERE tenant='{self.name}'")
        self.shop.post('/metering/record', {'subscriptionId': 'meter-7', 'externalEventId': 'reading-1', 'source': 'meter', 'meterUnit': 'reading',
                                            'quantity': UNITS, 'periodKey': self.period})

    def hire(self):
        """An offer whose parts belong together, paid and in use: access and hours began with the handover and end with the return."""
        shop, now, (loan, access, usage, check) = self.shop, int(time.time()), HIRED
        shop.post('/capacity/pools', {'resourceKey': 'diggers', 'totalCapacity': 1, 'unit': 'device'})
        named = lambda kind, other, **stated: {'kind': kind, 'from': loan, 'to': other, **stated}
        share = {'partyId': 'service-partner', 'role': 'service', 'shareBps': 1500}
        relations = [*(named('temporal_coupling', one, temporalAnchor='after_start', offsetSecs=0) for one in (access, usage)),
                     *(named('compensates_with', one, compensationPolicy='terminate') for one in (access, usage)), named('conditional', check, condition='damaged'),
                     named('shared_settlement', access, settlementGroup='order', shares=[share]), named('shared_settlement', usage, settlementGroup='order')]
        parts = [published_sale.part(loan, shop.product('Digger'), 'diggers'), published_sale.part(access, shop.product('Digger manual')),
                 {**published_sale.part(usage, shop.product('Digger hours'), tariff=HOURS), 'billingPeriods': {'usage-meter': 'day'}}, {'id': check, 'version': '1.0.0'}]
        sold = published_sale.publish(shop.call, self.owner, 'digger-hire', parts, relations=relations)
        order = self.orders['hire'] = shop.rent(sold, (now + DAY, now + 6 * DAY))
        self.transition('payment', 'paid')
        self.lent('handover')
        self.hired_until = self.host.sql(f"SELECT b.period_key FROM kernel_billing_schedule b JOIN kernel_agreements a ON a.tenant=b.tenant AND a.id=b.agreement_id "
                                         f"WHERE b.tenant='{self.name}' AND a.idempotency_key='checkout:order:{order}'")
        shop.post('/metering/record', {'subscriptionId': order, 'externalEventId': 'hours-1', 'source': 'meter', 'meterUnit': 'reading', 'quantity': DUG, 'periodKey': self.hired_until})
        assert self.hired() == (['active'], {'service-partner': 1125, 'merchant': 6375}), (order, self.hired())

    def transition(self, kind, state, **more):
        path = '/api/merchant/orders/' + self.orders['hire']
        now = self.host.call(path, headers=self.owner)['revision']
        return self.host.call(path + '/transition', {'kind': kind, 'state': state, 'revision': now, 'requestKey': uuid.uuid4().hex, **more}, self.owner)

    def lent(self, action, **more):
        """One step of the loan of the machine."""
        [rental] = self.shop.records('rentals', order=self.orders['hire'])['elements']
        return self.shop.post('/rentals/transition', {'id': rental['id'], 'action': action, 'revision': rental['revision'], **more})

    def hired(self):
        """The access of the hire, and what each party has of the money that was paid for it."""
        rights = [row['state'] for row in self.shop.records('entitlements', order=self.orders['hire'])['elements']]
        shares = {}
        for split in self.shop.records('splits', order=self.orders['hire'])['elements']:
            for one in split['shares']:
                shares[one['partyId']] = shares.get(one['partyId'], 0) + one['shareMinor'] - one['refundedMinor']
        return rights, shares

    def pay(self, label, product=None, subscriber=None):
        """An order whose payment the provider has authorized; a `subscriber` agrees that the payment method is charged again."""
        shop = self.shop
        buyer, cart = shop.fill([{'referencedId': product or shop.product(label), 'quantity': 2}])
        chosen = {'paymentMethodId': METHOD}
        if subscriber:
            cart = shop.req('/store-api/account/login', subscriber, headers=buyer)
            buyer = {**buyer, 'sw-context-token': cart['token'], 'x-customer-token': cart['customerToken']}
            chosen.update(customerEmail=subscriber['email'], paymentFunding={'save': True, 'offSession': True})
        cart = shop.req('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': {**cart['checkout'], **chosen}}, headers=buyer, method='PUT')
        order = shop.req('/store-api/checkout/order', {}, headers={
            **buyer, 'Idempotency-Key': label.replace(' ', '-') + '-order', 'x-commerce-cart-revision': str(cart['revision']),
            'x-commerce-total-minor': str(round(float(cart['price']['totalPrice']) * 100)), 'x-commerce-currency': 'EUR'})
        attempt = order['payment']['attemptId']
        self.orders[label], self.attempts[label], self.buyers[label] = order['id'], attempt, buyer
        self.wait(label, 'ready')
        self.provider.approved.add(attempt)
        shop.req(f'/store-api/payments/{attempt}/reconcile', {}, headers={**buyer, 'Idempotency-Key': uuid.uuid4().hex})
        self.wait(label, 'authorized')
        return attempt

    def payment(self, label):
        return self.shop.req(f'/store-api/payments/{self.attempts[label]}', headers=self.buyers[label])

    def wait(self, label, state):
        return until(f'{label} {state}', lambda: (found := self.payment(label))['state'] == state and found)

    def capture(self, label, **asked):
        return self.host.call(f'/api/payments/{self.attempts[label]}/capture', {'approve': True, **asked}, {**self.owner, 'Idempotency-Key': uuid.uuid4().hex})['jobId']

    def job(self, job):
        return self.host.call('/api/payments/jobs/' + job, headers=self.owner)

    def part_paid(self):
        self.pay('partly paid')
        self.first_part = self.capture('partly paid', amountMinor=1500, finalCapture=False)
        until('the first part', lambda: self.payment('partly paid')['capturedMinor'] == 1500)

    def unknown_payment(self):
        """The provider charges, and no answer about it reaches the source any more. The order is monthly; the plan of the product changes after it."""
        self.monthly = self.shop.product('unknown payment')
        plan = {'intervalUnit': 'month', 'intervalCount': 1}
        revision = self.plan({'revision': 0, 'plan': plan})
        attempt = self.pay('unknown payment', self.monthly, self.subscriber())
        self.plan({'revision': revision, 'plan': {**plan, 'intervalUnit': 'week'}})
        self.provider.lost.add(('source', attempt))
        self.unknown = self.capture('unknown payment')
        until('the lost answer', lambda: self.job(self.unknown)['state'] == 'uncertain')

    def plan(self, stated):
        return self.host.call('/api/payments/subscription-plans/' + self.monthly, stated, self.owner, method='PUT')['revision']

    def subscriber(self):
        """A customer with an account; what a sign-in needs."""
        person = {'email': f'{self.name}-subscriber@example.test', 'password': PASSWORD}
        address = {'firstName': 'Test', 'lastName': 'Subscriber', 'name': 'Test Subscriber', 'street': 'Hauptstr 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
        self.host.call('/store-api/account/register', {**person, **{key: address[key] for key in ('name', 'firstName', 'lastName')}, 'billingAddress': address, 'shippingAddress': address},
                       {'x-tenant': self.name})
        return person

    def debt(self):
        """A partner was paid before a refund, brought a part of it back and still owes the rest."""
        shop, order = self.shop, self.shop.shared()
        self.orders['debt'] = order
        share = {'partyId': 'hauler', 'role': 'executor', 'obligationId': 'hauler', 'shareMinor': 10000, 'providerVerified': True}
        made = shop.post('/splits', {'orderId': order, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 10000, 'shares': [share]}})
        shop.post('/splits/release', {'orderId': order, 'partyId': 'hauler', 'revision': made['revision']})
        until('the first payout reaches the provider', lambda: len(self.provider.payouts) == 1)
        shop.post('/splits/refund', {'orderId': order, 'refundMinor': 4000, 'revision': self.split('debt')['revision']})
        self.brought = {'id': 'back-1', 'orderId': order, 'partyId': 'hauler', 'amountMinor': 1500, 'reference': 'Statement 7', 'revision': self.split('debt')['revision']}
        assert shop.post('/splits/recover', self.brought)['owedMinor'] == 2500
        [one] = self.split('debt')['shares'][0]['repayments']
        self.recorder = one['recordedBy']
        assert one['recordedByName'], one

    def partners(self):
        """Two partners: the answer to the payout of one was lost, the payout of the other is due."""
        shop = self.shop
        self.orders['market'] = shop.shared()
        shares = [{'partyId': party, 'role': 'executor', 'obligationId': party, 'shareMinor': minor, 'providerVerified': True} for party, minor in (('fitter', 6000), ('carrier', 4000))]
        split = shop.post('/splits', {'orderId': self.orders['market'], 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 10000, 'shares': shares}})
        self.provider.lost.add(('payout', 'source'))
        shop.post('/splits/release', {'orderId': self.orders['market'], 'partyId': 'fitter', 'revision': split['revision']})
        until('the payout reaches the provider', lambda: len(self.provider.payouts) == 2)

    def split(self, order='market'):
        return next(row for row in self.shop.records('splits')['elements'] if row['orderId'] == self.orders[order])

    def price_rule(self):
        """An app with a price rule in Wasm: every tenth piece is free."""
        rule = app_price_rules.package('tenth')
        self.host.call('/api/apps', consent({'manifest': rule}), self.owner)
        self.authorize(**{
            'blueprints': [app_price_rules.DTC_BLUEPRINT],
            'offers': [{'id': 'offer-tenth', 'modelLockId': f"{app_price_rules.DTC_BLUEPRINT['modelId']}@{app_price_rules.DTC_BLUEPRINT['version']}", 'offerVersion': 1,
                        'parameters': {'unitMinor': 500}, 'active': True}]})
        assert self.quote() == 4500

    def authorize(self, mandate='m-op', **setup):
        """The owner may act for the shop; the mandate belongs to the account of the installation the shop is at."""
        self.host.call(COMMERCE + '/eis/setup', {
            'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
            'mandates': [{'id': mandate, 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}], **setup}, self.owner)

    def quote(self):
        """What ten pieces at 5.00 cost under the rule of the app."""
        value = {'selectionKey': 'mug', 'unitMinor': 500, 'quantity': 10, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR', 'timeEpochSecs': 1700000000}
        asked = {'verb': 'request_quote', 'args': {**app_price_rules.OFFER, 'valuationPortId': 'app.tenth.tenth_free@1.0.0', 'valuationInput': value}}
        return self.host.call(COMMERCE + '/eis/execute', asked, {**self.owner, 'Idempotency-Key': uuid.uuid4().hex})['result']['quote']['totalMinor']

    def change_terms(self):
        """An agreement whose tariff a change replaced that the customer accepted: the history holds the terms in force."""
        call, public = self.host.call, {'x-tenant': self.name}
        address = {'firstName': 'Test', 'lastName': 'Buyer', 'name': 'Test Buyer', 'street': 'Hauptstr 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
        made = call('/store-api/account/register', {**{key: address[key] for key in ('name', 'firstName', 'lastName')}, 'email': f'{self.name}-buyer@example.test',
                                                    'password': PASSWORD, 'billingAddress': address, 'shippingAddress': address}, public)
        buyer = {**public, 'x-customer-token': made['customerToken']}
        me = call('/store-api/commerce/eis/action-space', headers=buyer)['actor']
        step = {'nodeKey': 'serve', 'debtorParty': 'merchant', 'creditorParty': 'buyer', 'typeUri': 'veyndo:service:serve', 'payload': {}, 'state': 'ready', 'triggerKind': 'manual'}
        call(COMMERCE + '/eis/setup', {
            'principals': [{'id': me, 'partyRef': me.removeprefix('principal:'), 'displayKind': 'person', 'active': True}],
            'mandates': [{'id': 'm-buyer', 'principalId': me, 'role': 'buyer', 'allowedActions': ['request_quote', 'commit_agreement', 'accept_amendment'], 'active': True}],
            'blueprints': [{'modelId': 'service-plan', 'version': '1.0.0', 'requiredCapabilities': ['orders.manage'], 'pinnedPorts': {}, 'parameters': {}, 'values': {},
                            'obligations': [step], 'edges': [], 'submodels': [], 'crossEdges': [], 'exports': ['serve']}],
            'offers': [{'id': 'offer-service', 'modelLockId': 'service-plan@1.0.0', 'offerVersion': 1, 'parameters': {'priceMinor': 10000, 'taxBps': 0, 'currency': 'EUR'}, 'active': True}]}, self.owner)

        def run(who, verb, args):
            area = '/store-api/commerce' if who is buyer else COMMERCE
            return call(area + '/eis/execute', {'verb': verb, 'args': args}, {**who, 'Idempotency-Key': uuid.uuid4().hex})['result']
        quote = run(buyer, 'request_quote', {'offerId': 'offer-service', 'offerVersion': 1, 'valuationInput': {
            'selectionKey': 'offer-service', 'unitMinor': 10000, 'quantity': 1, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR'}})['quote']['id']
        agreement = run(buyer, 'commit_agreement', {'quoteId': quote})['agreement']['id']
        tariff = {'positions': [{'key': 'usage', 'taxBps': 1900, 'tariff': {'unit': 'call', 'minorPerUnit': 7}}]}
        change = run(self.owner, 'propose_amendment', {'agreementId': agreement, 'reason': 'new price', 'deltaDag': {'terms': tariff}})['amendment']
        run(buyer, 'accept_amendment', {'agreementId': agreement, 'amendmentId': change['id'], 'proposalDigest': change['digest']})
        assert self.changed_terms() == 1

    def changed_terms(self):
        """How often the history says that a change put its terms in force."""
        return int(self.host.sql(f"SELECT count(*) FROM kernel_state_events WHERE tenant='{self.name}' AND entity_kind='agreement_terms'"))

    def try_out(self):
        """A test environment with a clock of its own that has released something into the shop; it stays when the shop goes."""
        self.trial = self.host.call('/api/environments', {'name': 'Try-out'}, self.owner)['id']
        self.host.call(COMMERCE + '/capacity/pools', {'resourceKey': 'tried-out', 'totalCapacity': 2, 'unit': 'device'}, {**self.owner, 'x-tenant': self.trial})
        [change] = self.host.call(f'/api/environments/{self.trial}/diff', headers=self.owner)['changes']
        self.host.call(f'/api/environments/{self.trial}/release', {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}, self.owner)
        self.host.call('/api/agent/scenario-clock', {'at': int(time.time()) + DAY}, {**self.owner, 'x-tenant': self.trial})

    def spend(self):
        """The agent of a customer buys twice for the unit they work for; one of the orders is cancelled."""
        self.desk = Desk(self.host.base, self.owner)
        self.desk.register_agent()
        self.pencil, self.shopper = self.shop.product('Pencil'), Shopper(self.desk, 'ada')
        self.desk.unit('north', budgetMinor=4 * PENCIL)
        self.desk.employ('north', self.shopper)
        self.agent = self.shopper.link(approvalMode='never', periodLimitMinor=3 * PENCIL)
        cancelled, self.orders['spent'] = (self.agent.buy(self.agent.cart(self.pencil, unit='north')) for _ in range(2))
        self.desk.cancel(cancelled)

    def limits(self):
        """What the customer reads: bound and left of the agent, bound of the unit."""
        link = self.shopper.links()[self.agent.link]
        return link['spentMinor'], link['leftMinor'], self.shopper.cart(self.pencil, unit='north').company['spentMinor']

    def attach_file(self):
        self.content = b'%PDF-1.4\n% synthetic instructions ' + uuid.uuid4().hex.encode() + b'\n%%EOF\n'
        product = self.shop.product('Drill with instructions')
        title = json.dumps({locale: 'Instructions' for locale in ('en', 'de', 'fr', 'es')})
        self.file = upload(self.host, self.owner, f'/api/merchant/products/{product}/assets', 'instructions.pdf', 'application/pdf', self.content,
                           [('kind', 'attachment'), ('title', title)])
        self.host.call('/api/merchant/assets/' + self.file['id'], {'digest': self.file['digest'], 'public': True}, self.owner, method='PUT')

    def read_file(self):
        return self.host.send(f"/store-api/assets/{self.file['id']}?shop={self.name}")[2]

    def generate_page(self):
        """A generated storefront that is live after its own measurement."""
        lock = f"{app_price_rules.DTC_BLUEPRINT['modelId']}@{app_price_rules.DTC_BLUEPRINT['version']}"
        made = self.host.call(GLASS + 'runs', {'role': 'builder', 'modelLockId': lock, 'brandName': 'Leihwerk', 'directionId': 'utilitarian', 'surface': 'storefront'}, self.owner)
        return self.promote(made['artifact']['digest'])

    def promote(self, digest):
        assert digest in measure(self.host, self.name), digest
        live = self.host.call(GLASS + 'promote', {'role': 'operator', 'surface': 'storefront', 'expectedActiveDigest': None, 'candidateDigest': digest}, self.owner)
        assert live['deployment']['activeDigest'] == digest
        return digest

    def come_from_a_package(self):
        """The record of the signed package the shop took a part of its business over from."""
        head = json.dumps({'publisher': 'leihwerk-studio', 'name': 'tool-library', 'version': '1.2.0', 'units': {}}, separators=(',', ':'))
        self.host.sql(f"""INSERT INTO business_origins(tenant,publisher,name,version,digest,head,signature,actor)
            VALUES('{self.name}','leihwerk-studio','tool-library','1.2.0','{hashlib.sha256(head.encode()).hexdigest()}','{head}','{{"alg":"fixture"}}','merchant')""")
        return self.origins(self.host)

    def origins(self, host):
        return host.sql(f"SELECT publisher||' '||name||' '||version||' '||digest||' '||created_at FROM business_origins WHERE tenant='{self.name}'")

    def live_page(self):
        """The digest of the page visitors get."""
        assert self.host.call('/store-api/commerce/glass/active?surface=storefront', headers=self.shop.public)['active'] is True
        return self.host.call(GLASS + 'active?surface=storefront', headers=self.owner)['deployment']['activeDigest']

    def notice(self, label, event='late'):
        """A signed webhook of the provider: path, body and headers."""
        attempt = self.attempts[label]
        body = json.dumps({'apiVersion': '1', 'provider': 'example_payments', 'adapterVersion': '1.0.0', 'tenant': self.name, 'attemptId': attempt, 'environment': 'contract-fixture',
                           'accountRef': 'merchant-' + self.name, 'reference': 'REF-' + attempt, 'eventId': event}).encode()
        stamp = str(int(time.time()))
        signature = hmac.new(TOKEN.encode(), stamp.encode() + b'.' + body, hashlib.sha256).hexdigest()
        return '/store-api/payment-providers/example_payments/webhooks', body, {**self.shop.public, 'x-payment-timestamp': stamp, 'x-payment-signature': signature}
