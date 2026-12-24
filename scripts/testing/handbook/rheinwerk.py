"""Rheinwerk, the workshop of the handbook: machines for rent, metered power, a course room and partners."""
import datetime
import json
import secrets
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from zoneinfo import ZoneInfo

from testing import published_sale as sale
from testing.app_approval import consent
from testing.handbook import repair_evening
from testing.handbook.people import BUYERS, COMPANY, Shopkeeper, address, mail
from testing.installation import until
from testing.runtime import ROOT
from testing.year_run import stated

# No fashion catalogue and no demo customer: the workshop starts empty.
CATALOGUE = False
COMMERCE, HOUR = '/api/merchant/commerce', 3600
BERLIN = ZoneInfo('Europe/Berlin')
CLARA, JONAS, AMIRA, FELIX, NOEMI, LUKAS = BUYERS
# Id, price, English and German name, English and German description.
PRODUCTS = [
    ('drill_set', 189, 'Cordless drill set, 18 V', 'Akku-Bohrschrauber-Set, 18 V', 'Drill, two batteries and a charger in a case.', 'Bohrschrauber, zwei Akkus und Ladegerät im Koffer.'),
    ('safety_helmet', 24.9, 'Safety helmet', 'Schutzhelm', 'Adjustable helmet with chin strap.', 'Verstellbarer Helm mit Kinnriemen.'),
    ('tool_case', 129, 'Tool case, 84 pieces', 'Werkzeugkoffer, 84-teilig', 'Sockets, spanners and bits, delivered by our partner.', 'Nüsse, Schlüssel und Bits, geliefert von unserem Partner.'),
    ('excavator_day', 240, 'Mini excavator, one day', 'Minibagger, ein Tag', '1.8 t, with two buckets.', '1,8 t, mit zwei Löffeln.'),
    ('engine_hours', 0, 'Engine hours', 'Betriebsstunden', 'Read from the hour meter and billed each month.', 'Am Stundenzähler abgelesen und monatlich abgerechnet.'),
    ('generator_day', 65, 'Generator 6 kVA, one day', 'Stromerzeuger 6 kVA, ein Tag', 'Petrol, three sockets.', 'Benzin, drei Steckdosen.'),
    ('compactor_day', 45, 'Plate compactor, one day', 'Rüttelplatte, ein Tag', '90 kg, for paving and gravel.', '90 kg, für Pflaster und Schotter.'),
    ('lift_day', 160, 'Scissor lift, one day', 'Scherenbühne, ein Tag', 'Working height 8 m.', 'Arbeitshöhe 8 m.'),
    ('mixer_day', 35, 'Concrete mixer, one day', 'Betonmischer, ein Tag', '140 l drum, 230 V.', '140-l-Trommel, 230 V.'),
    ('course_room_day', 120, 'Course room, one day', 'Kursraum, ein Tag', 'Twelve seats, a workbench and a screen.', 'Zwölf Plätze, Werkbank und Bildschirm.'),
    ('course_room_slot', 48, 'Course room, two hours', 'Kursraum, zwei Stunden', 'Twelve seats, workbench and screen.', 'Zwölf Plätze, Werkbank und Bildschirm.'),
    ('power_connection', 9.5, 'Power connection 400 V', 'Stromanschluss 400 V', 'The connection; the power itself is metered.', 'Der Anschluss; der Strom selbst wird gemessen.'),
    ('partner_handling', 6, 'Partner delivery', 'Lieferung durch den Partner', 'Our partner brings the goods to your site.', 'Unser Partner bringt die Ware auf die Baustelle.'),
    ('chipper_day', 95, 'Wood chipper, one day', 'Holzhäcksler, ein Tag', 'For branches up to 12 cm.', 'Für Äste bis 12 cm.'),
    ('chipper_briefing', 25, 'Briefing on the machine', 'Einweisung an der Maschine', 'Half an hour in our yard before you start.', 'Eine halbe Stunde auf unserem Hof, bevor du anfängst.'),
    ('visor_set', 24, 'Visor and gloves', 'Visier und Handschuhe', 'The least you need, to keep.', 'Das Nötigste, zum Behalten.'),
    ('protective_set', 79, 'Full protective clothing', 'Vollständige Schutzkleidung', 'Helmet, visor, gloves, jacket and boots, to keep.', 'Helm, Visier, Handschuhe, Jacke und Stiefel, zum Behalten.'),
    ('compactor_winter', 36, 'Plate compactor, one winter day', 'Rüttelplatte, ein Wintertag', '90 kg, from December to February.', '90 kg, von Dezember bis Februar.'),
]
# Each machine is an offer of its own: the model, the product that prices a day, the pool and how many there are.
HIRE = [('excavator-hire', 'excavator_day', 'Mini excavator', 1), ('generator-hire', 'generator_day', 'Generator 6 kVA', 3),
        ('compactor-hire', 'compactor_day', 'Plate compactor', 2), ('mixer-hire', 'mixer_day', 'Concrete mixer', 1)]
# What buyers read of each offer: English and German name and description.
OFFERS = {
    'excavator-hire': ('Mini excavator by the day', 'Minibagger für Tage', 'Eight engine hours a month are included; further hours are billed.', 'Acht Betriebsstunden im Monat sind enthalten; weitere werden abgerechnet.'),
    'generator-hire': ('Generator by the day', 'Stromerzeuger für Tage', 'Collected and returned at our yard.', 'Abholung und Rückgabe auf unserem Hof.'),
    'compactor-hire': ('Plate compactor by the day', 'Rüttelplatte für Tage', 'Collected and returned at our yard.', 'Abholung und Rückgabe auf unserem Hof.'),
    'mixer-hire': ('Concrete mixer by the day', 'Betonmischer für Tage', 'Collected and returned at our yard.', 'Abholung und Rückgabe auf unserem Hof.'),
    'course-room': ('Course room', 'Kursraum', 'Twelve seats, a workbench and a screen.', 'Zwölf Plätze, eine Werkbank und ein Bildschirm.'),
    'workshop-power': ('Power for your unit', 'Strom für deine Einheit', 'Read every month and billed by the kilowatt hour.', 'Monatlich abgelesen und nach Kilowattstunden abgerechnet.'),
    'garden-day': ('Garden day', 'Gartentag', 'A wood chipper for the day, a briefing and what you wear for it.', 'Ein Holzhäcksler für den Tag, eine Einweisung und was du dafür anziehst.'),
    'chipper-hire': ('Wood chipper with clothing', 'Holzhäcksler mit Schutzkleidung', 'The machine for some days and what you wear for it.', 'Die Maschine für einige Tage und was du dafür anziehst.'),
    'workshop-day': ('A day in our workshop', 'Ein Tag in unserer Werkstatt', 'Lift, course room, power and a tool case to keep, brought to your place by a partner.', 'Scherenbühne, Kursraum, Strom und ein Werkzeugkoffer zum Behalten, von einem Partner zu dir gebracht.')}
# The two sets the buyer of a garden day chooses from: each is a model of its own, with its product and its English and German name.
CHOICE = {'visor-and-gloves': ('visor_set', 'Visor and gloves', 'Visier und Handschuhe'),
          'protective-clothing': ('protective_set', 'Full protective clothing', 'Vollständige Schutzkleidung')}
UNITS = [('Workshop unit 3', (388, 412)), ('Workshop unit 7', (84, 96)), ('Workshop unit 12', (960, 1050))]
POWER = {'unit': 'kWh', 'baseMinor': 500, 'includedUnits': 20, 'minorPerUnit': 38, 'capMinor': 25000}
NEIGHBOUR = '''<!doctype html><html lang="en-GB"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Harbour Quarter</title>
<style>body{margin:0;font:17px/1.6 Georgia,serif;color:#2b2a26;background:#fbf7ef}body>header{background:#23463c;color:#fff;padding:20px 48px;display:flex;gap:32px;align-items:baseline}
body>header b{font-size:26px}body>header span{font:15px system-ui;opacity:.85}main{max-width:900px;margin:36px auto;padding:0 24px}body>main>h1{font-size:38px;line-height:1.2;margin:0 0 8px}</style>
<header><b>Harbour Quarter</b><span>Neighbours</span><span>Calendar</span><span>Places</span></header>
<main><h1>A room for your repair evening</h1><p>The Rheinwerk workshop lends its course room to clubs and neighbours: twelve seats, a workbench and a screen. Choose a time and book it here.</p>OFFER</main></html>'''


class Workshop(Shopkeeper):
    """The shop with its machines, the offers it publishes and the customers who take them."""

    def __init__(self, host, shop, name, owner, numbers='RW'):
        super().__init__(host, shop, name, owner)
        self.numbers, self.products = numbers, []

    def post(self, path, body, headers=None):
        return self.call(COMMERCE + path, body, headers)

    def product(self, key, price, en, de, about, about_de):
        self.call('/api/merchant/products', {
            'id': key, 'revision': 0, 'extra': {}, 'translations': {'en': {'name': en, 'description': about}, 'de': {'name': de, 'description': about_de}},
            'catalog': {'active': True, 'parentId': None, 'productNumber': f'{self.numbers}-{100 + len(self.products)}', 'options': {}, 'categoryIds': []},
            'commerce': {'price': price, 'taxRate': 19, 'stock': 40, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                         'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}})
        self.products.append(key)

    def describe(self, key, headers=None, **texts):
        """Another description of a product in the languages of `texts`, as its editor saves it."""
        path = f'/api/merchant/products/{key}'
        product = self.call(path, headers=headers)
        product['commerce'].pop('stock')
        for language, text in texts.items():
            product['translations'][language]['description'] = text
        self.call(path, product, headers, method='PUT')

    def publish(self, model, *parts, version='1.0.0', headers=None, relations=()):
        name, name_de, about, about_de = OFFERS[model]
        texts = {'en-GB': {'name': name, 'description': about}, 'de-DE': {'name': name_de, 'description': about_de}}
        return sale.publish(self.call, headers or self.owner, model, parts, version, relations, texts)

    def visitor(self, login=None):
        """An open cart, of a guest or of a customer who signed in."""
        visitor = {**self.public, 'sw-context-token': self.call('/store-api/checkout/cart', {}, self.public)['token']}
        if login:
            session = self.call('/store-api/account/login', login, visitor)
            visitor.update({'sw-context-token': session['token'], 'x-customer-token': session['customerToken']})
        return visitor

    def customer(self, person):
        """An account of the storefront with its address; the password is generated."""
        login, home = {'email': mail(person), 'password': secrets.token_urlsafe(18)}, address(person)
        made = self.call('/store-api/account/register', {**login, **{key: home[key] for key in ('name', 'firstName', 'lastName')},
                                                         'billingAddress': home, 'shippingAddress': home}, self.public)
        profile = self.call('/store-api/account/profile', headers={**self.public, 'x-customer-token': made['customerToken']})
        return {**login, 'id': profile['id']}

    def fill(self, sold, term=None, login=None, taken=()):
        """A cart with a published offer for a time, or with plain products; `taken` are the parts the buyer chose."""
        visitor = self.visitor(login)
        items = sold if isinstance(sold, list) else sale.cart_lines(self.call, visitor, self.id, sold, term, taken=taken)
        return visitor, self.call('/store-api/checkout/cart/line-item', {'items': items}, visitor)

    def take(self, person, sold, term=None, login=None, taken=()):
        """Orders the way the storefront does."""
        (visitor, cart), home = self.fill(sold, term, login, taken), address(person)
        chosen = {**cart['checkout'], 'paymentMethodId': 'demo-card', 'customerEmail': mail(person), 'address': home, 'billingAddress': home}
        self.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, visitor, method='PUT')
        return self.call('/store-api/checkout/order', {}, {**visitor, 'Idempotency-Key': uuid.uuid4().hex})

    def paid(self, order):
        """The payment provider reports the money of an order."""
        path = f'/api/merchant/orders/{order}'
        self.call(f'{path}/transition', {'kind': 'payment', 'state': 'paid', 'revision': self.call(path)['revision'], 'requestKey': uuid.uuid4().hex})

    def step(self, order, *steps):
        """Moves the rental of an order on, step by step, as its list offers it."""
        for step in steps:
            row = self.call(f'{COMMERCE}/records/rentals?order={order}')['elements'][0]
            self.post('/rentals/transition', next(one for one in row['actions'] if one['id'] == step)['arguments'])


def moment(days, hour):
    """That hour of the day `days` from now, in the time zone of the workshop."""
    day = datetime.datetime.now(BERLIN).replace(hour=hour, minute=0, second=0, microsecond=0) + datetime.timedelta(days=days)
    return int(day.timestamp())


def recent():
    """The last full half hour of today."""
    now, midnight = int(time.time()), moment(0, 0)
    return max(midnight, (now - 60) // 1800 * 1800)


def month(back):
    """The key of the month `back` months ago."""
    today = datetime.datetime.now(BERLIN)
    count = today.year * 12 + today.month - 1 - back
    return f'{count // 12}-{count % 12 + 1:02}'


def hire(shop, model, product, machine, version='1.0.0', headers=None, hour=950):
    """The offer of one machine; the engine hours of the excavator are billed each month."""
    parts = [sale.part(sale.LOAN, product, machine)]
    if model == 'excavator-hire':
        tariff = {'unit': 'hour', 'includedUnits': 8, 'minorPerUnit': hour}
        parts.append({**sale.part(sale.USAGE, 'engine_hours', tariff=tariff), 'billingPeriods': {'usage-meter': 'month'}})
    return shop.publish(model, *parts, version=version, headers=headers)


def on_sale(shop, versions, headers=None):
    """The settings name the version of each model the shop sells."""
    saved = shop.call(COMMERCE, headers=headers)
    saved['data']['activeBusinessModels'] = [{'id': name, 'version': version} for name, version in versions.items()]
    shop.call(COMMERCE, saved, headers, method='PUT')


def garden_day(shop):
    """A wood chipper with what belongs to it: a briefing in the time of the machine, one of two sets to wear, and engine hours from the handover
    to the return. Without the machine there is no briefing and nothing to measure."""
    machine = 'Wood chipper'
    shop.post('/capacity/pools', {'resourceKey': machine, 'totalCapacity': 2, 'unit': 'pcs'})
    hours = {**sale.part(sale.USAGE, 'engine_hours', tariff={'unit': 'h', 'includedUnits': 6, 'minorPerUnit': 800}), 'billingPeriods': {'usage-meter': 'month'}}
    parts = [sale.part(sale.LOAN, 'chipper_day', machine), sale.part(sale.SLOT, 'chipper_briefing', machine), hours]
    for model, (product, name, name_de) in CHOICE.items():
        sale.one_line_model(shop.call, shop.owner, sale.GOODS, model, {'en-GB': {'name': name}, 'de-DE': {'name': name_de}})
        parts.append(sale.named_part(model, sale.GOODS, product))

    def says(kind, first, then, **more):
        return {'kind': kind, 'from': first, 'to': then, **more}
    return shop.publish('garden-day', *parts, relations=[
        says('shared_resource', sale.LOAN, sale.SLOT, resourceKey=machine), says('alternative', *CHOICE),
        says('temporal_coupling', sale.LOAN, sale.USAGE, temporalAnchor='after_start', offsetSecs=0),
        says('compensates_with', sale.LOAN, sale.USAGE, compensationPolicy='terminate'),
        says('compensates_with', sale.LOAN, sale.SLOT, compensationPolicy='cascade')])


def publish_offers(shop):
    offers = {'garden-day': garden_day(shop)}
    for model, product, machine, count in HIRE:
        shop.post('/capacity/pools', {'resourceKey': machine, 'totalCapacity': count, 'unit': 'pcs'})
        offers[model] = hire(shop, model, product, machine)
    for place, count in (('Scissor lift', 3), ('Course room', 1)):
        shop.post('/capacity/pools', {'resourceKey': place, 'totalCapacity': count, 'unit': 'pcs'})
    power = sale.part(sale.USAGE, 'power_connection', tariff=POWER)
    offers['course-room'] = shop.publish('course-room', sale.part(sale.SLOT, 'course_room_slot', 'Course room'))
    offers['workshop-power'] = shop.publish('workshop-power', power)
    offers['workshop-day'] = shop.publish('workshop-day', sale.part(sale.LOAN, 'lift_day', 'Scissor lift'), sale.part(sale.SLOT, 'course_room_day', 'Course room'),
                                         power, sale.shared_part('tool_case', 'partner_handling'))
    on_sale(shop, dict.fromkeys(['physical-goods', *offers], '1.0.0'))
    return offers


def take_orders(shop, offers, people):
    """Rentals in every state: overdue, due today, needed for the next booking, returned and still to come."""
    def out(person, model, start, end, *steps):
        order = shop.take(person, offers[model], (start, end))
        shop.step(order['id'], 'handover', *steps)
        return order['id']
    garden = shop.take(CLARA, offers['garden-day'], (moment(8, 8), moment(8, 17)), taken=('protective-clothing',))
    shop.paid(garden['id'])
    out(FELIX, 'compactor-hire', moment(-6, 8), moment(-5, 17), 'return_clean')
    shop.take(FELIX, offers['excavator-hire'], (moment(1, 8), moment(3, 17)))
    shop.take(JONAS, offers['mixer-hire'], (moment(1, 8), moment(2, 17)))
    shop.take(LUKAS, offers['course-room'], (moment(1, 18), moment(1, 20)))
    second = shop.take(LUKAS, offers['workshop-day'], (moment(6, 8), moment(6, 16)))
    tools = shop.take(NOEMI, [{'referencedId': 'drill_set', 'quantity': 1}, {'referencedId': 'safety_helmet', 'quantity': 2}])
    shop.post('/rentals', {'id': uuid.uuid4().hex, 'orderId': tools['id'], 'resourceKey': 'Plate compactor', 'depositMinor': 15000,
                           'startsAt': moment(2, 8), 'endsAt': moment(4, 17)})
    whole = shop.take(AMIRA, offers['workshop-day'], (moment(4, 9), moment(4, 17)), people['customer'])
    out(JONAS, 'generator-hire', moment(-1, 9), moment(2, 17))
    out(NOEMI, 'generator-hire', moment(-2, 8), recent())
    out(LUKAS, 'mixer-hire', moment(-1, 8), min(moment(0, 23), max(moment(0, 17), recent() + 2 * HOUR)))
    late = out(CLARA, 'excavator-hire', moment(-4, 8), moment(-1, 17))
    return {'late': late, 'whole': whole['id'], 'second': second['id'], 'garden': garden['id']}


def read_meter(shop, meter, period, unit, quantity):
    shop.post('/metering/record', {'subscriptionId': meter, 'periodKey': period, 'meterUnit': unit, 'externalEventId': f'{period} end', 'source': 'meter', 'quantity': quantity})


def colleagues(shop):
    """Three colleagues with a mandate each: one bills, one hands machines out, one approves larger amounts."""
    year_end = int(datetime.datetime(datetime.datetime.now(BERLIN).year + 1, 12, 31, 18, tzinfo=BERLIN).timestamp())
    rights = ['orders.read', 'orders.write', 'customers.read', 'catalog.read', 'payments.read']
    members = {'owner': shop.login}
    for role, english, german, more, person, limit, approval, actions in (
            ('office', 'Office', 'Büro', ['b2b.manage'], 'Lena Fischer', 500000, None, ['approve_mandate_action']),
            ('counter', 'Counter', 'Ausgabe', [], 'Marek Nowak', 20000, None, ['commit_agreement', 'reserve_allocation', 'record_meter_reading']),
            ('manager', 'Workshop manager', 'Werkstattleitung', [], 'Ida Sommer', 150000, 25000, ['close_billing_period', 'commit_agreement', 'propose_amendment'])):
        shop.call(f'/api/workspace/roles/{role}', {'revision': 0, 'data': {
            'name': {'en-GB': english, 'de-DE': german}, 'active': True, 'permissions': [*rights, *more]}}, method='PUT')
        members[role] = shop.person(person, role)
        holder = next(one['principalId'] for one in shop.call(COMMERCE + '/mandates')['holders'] if one['name'] == person)
        shop.call(f'{COMMERCE}/mandates/{role}', {
            'revision': 0, 'principalId': holder, 'allowedActions': actions, 'budgetCeilingMinor': limit, 'budgetUnit': 'EUR',
            'approvalThresholdMinor': approval, 'expiresAtEpochSecs': year_end, 'active': True}, method='PUT')
    return members


def bill_power(shop, sold, manager):
    """Three units of the workshop with metered power: two months are billed by the manager, the last reading waits."""
    session = shop.host.call('/api/auth/login', manager)
    hers = {'x-tenant': shop.id, 'Authorization': 'Bearer ' + session['token']}
    for unit, readings in UNITS:
        sale.bind(shop.call, shop.owner, unit, sold)
        for back, quantity in zip((2, 1), readings):
            read_meter(shop, unit, month(back), 'kWh', quantity)
    for unit, back in [(unit, 2) for unit, _ in UNITS] + [(unit, 1) for unit, _ in UNITS[:2]]:
        shop.post('/metering/rate', {'subscriptionId': unit, 'periodKey': month(back)}, hers)


def share(shop, partner, orders):
    """The tool service Costa delivers the tool case of a workshop day and gets its part of the price."""
    label = {'en-GB': 'Costa Tool Service', 'de-DE': 'Costa Werkzeugservice'}
    shop.call('/api/b2b/company.save', {'id': 'costa_tools', 'revision': 0, 'data': {'name': label, 'active': True, 'vatId': ''}})
    shop.call('/api/b2b/unit.save', {'id': 'costa_office', 'companyId': 'costa_tools', 'revision': 0, 'data': {
        'name': {'en-GB': 'Office', 'de-DE': 'Büro'}, 'active': True, 'currency': 'EUR', 'approvalAboveMinor': None, 'budgetMinor': None,
        'budgetPeriod': 'month', 'restrictedCatalog': False, 'requirePurchaseOrder': False, 'costCenter': ''}})
    shop.call('/api/b2b/member.save', {'unitId': 'costa_office', 'customerId': partner['id'], 'revision': 0, 'data': {'active': True, 'permissions': ['payouts']}})
    for order in orders:
        total = round(float(shop.call(f'/api/merchant/orders/{order}')['cart']['price']['totalPrice']) * 100)
        shares = [{'partyId': party, 'role': role, 'obligationId': party, 'shareMinor': minor}
                  for party, role, minor in (('costa_tools', 'executor', 12210), ('rheinwerk', 'platform', total - 12210))]
        shop.post('/splits', {'orderId': order, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': total, 'shares': shares}})


def sandbox(shop, name):
    return {**shop.owner, 'x-tenant': shop.call('/api/environments', {'name': name})['id']}


def release(shop, stage):
    """Releases every change of a sandbox, as the button under the comparison does."""
    changes = shop.call(f'/api/environments/{stage}/diff')['changes']
    shop.call(f'/api/environments/{stage}/release', {'approve': True, 'selections': [
        {'key': change['key'], 'digest': change['digest']} for change in changes]})


def winter_prices(shop, models):
    """A release the owner takes back later: a plate compactor for less, a code and a text. The shop worded that text once more after it, somebody
    hired the compactor at the new price and somebody else has it in the cart."""
    private = sandbox(shop, 'Winter prices')
    cheaper = shop.publish('compactor-hire', sale.part(sale.LOAN, 'compactor_winter', 'Plate compactor'), version='2.0.0', headers=private)
    on_sale(shop, {**models, 'compactor-hire': '2.0.0'}, private)
    shop.describe('safety_helmet', private, en='Adjustable helmet with chin strap and a warm lining.', de='Verstellbarer Helm mit Kinnriemen und warmem Futter.')
    shop.call('/api/automation/promotions/winter_tools', {'revision': 0, 'data': {
        'name': {'en-GB': 'Winter code for tools', 'de-DE': 'Wintercode für Werkzeug'}, 'active': True, 'code': 'WINTER10', 'kind': 'percentage', 'amount': 10,
        'rule': {'type': 'alwaysValid'}, 'exclusive': False, 'priority': 0, 'maxUses': None, 'start': None, 'end': None}}, private, method='PUT')
    release(shop, private['x-tenant'])
    shop.describe('safety_helmet', en='Adjustable helmet with chin strap. The warm lining can be washed.')
    shop.take(FELIX, cheaper, (moment(10, 8), moment(11, 17)))
    shop.fill(cheaper, (moment(12, 8), moment(12, 17)))


def new_power_price(shop, models):
    """Version 2 of the power tariff is released from a sandbox; the units that have an agreement keep version 1."""
    private = sandbox(shop, 'New power price')
    shop.publish('workshop-power', sale.part(sale.USAGE, 'power_connection', tariff={**POWER, 'minorPerUnit': 44}), version='2.0.0', headers=private)
    on_sale(shop, {**models, 'workshop-power': '2.0.0'}, private)
    release(shop, private['x-tenant'])


def spring_prices(shop, models):
    """A sandbox nobody released yet: engine hours of the excavator cost more."""
    private = sandbox(shop, 'Spring prices')
    hire(shop, 'excavator-hire', 'excavator_day', 'Mini excavator', '2.0.0', private, 1100)
    on_sale(shop, {**models, 'excavator-hire': '2.0.0'}, private)
    return private['x-tenant']


def offer_page(shop):
    """A sandbox whose shop designer has a page made of the parts of an offer."""
    private = sandbox(shop, 'Workshop page')
    shop.call('/api/apps', consent({'builtIn': 'site_builder'}), private)
    parts = [('offer-bundle', {'modelId': 'workshop-day'}), ('capacity-slot', {'modelId': 'workshop-day', 'lineId': 'booking-capacity:capacity-slot'}),
             ('usage-meter', {'modelId': 'workshop-day'})]
    blocks = [{'id': 'intro', 'kind': 'text', 'text': {'en-GB': 'A day in the workshop', 'de-DE': 'Ein Tag in der Werkstatt'}},
              *({'id': part.replace('-', '_'), 'kind': 'part', 'part': {'id': part, 'version': 1, 'config': config}} for part, config in parts)]
    shop.call('/api/apps/site_builder/actions/save_page', {'id': 'workshop-day', 'revision': 0, 'fields': {
        'channel': 'default', 'slug': 'workshop-day', 'title': {'en-GB': 'Workshop day', 'de-DE': 'Werkstatttag'}, 'kind': 'page', 'status': 'published',
        'starts_at': None, 'content': {'blocks': blocks}, 'theme': {}, 'seo': None, 'author': None, 'category': None}}, private)
    return private['x-tenant']


def next_march():
    """The first day of the simulated month."""
    return f'{datetime.datetime.now(BERLIN).year + 1}-03-01'


def begin_year(shop, name, machines):
    """A month of the excavator offer in a sandbox of its own; both sandboxes get the same customers."""
    private = sandbox(shop, name)
    shop.post('/capacity/pools', {'resourceKey': 'Mini excavator', 'totalCapacity': machines, 'unit': 'pcs'}, private)
    return simulated(shop, private, 'excavator-hire', {'customers': 7, 'bookingsPerCustomer': 2, 'bookedDays': 3, 'leadDays': 5})


def begin_choice(shop):
    """A month of an offer whose buyers choose what they wear, and whose machine is checked after it came back damaged."""
    private, machine, check = sandbox(shop, 'Choice of clothing'), 'Wood chipper', 'machine-check'
    shop.post('/capacity/pools', {'resourceKey': machine, 'totalCapacity': 1, 'unit': 'pcs'}, private)
    sale.one_line_model(shop.call, private, sale.SERVICE, check, {'en-GB': {'name': 'Check of the machine'}, 'de-DE': {'name': 'Prüfung der Maschine'}})
    clothing = [sale.named_part(model, sale.GOODS, product) for model, (product, *_) in CHOICE.items()]
    first, second = CHOICE
    shop.publish('chipper-hire', sale.part(sale.LOAN, 'chipper_day', machine), *clothing, sale.named_part(check, sale.SERVICE), headers=private,
                 relations=[{'kind': 'alternative', 'from': first, 'to': second}, {'kind': 'conditional', 'from': sale.LOAN, 'to': check, 'condition': 'damaged'}])
    on_sale(shop, dict.fromkeys(['physical-goods', 'chipper-hire'], '1.0.0'), private)
    people = {'customers': 9, 'bookingsPerCustomer': 2, 'bookedDays': 2, 'leadDays': 5, 'damagedReturns': 30}
    return simulated(shop, private, 'chipper-hire', people, {first: 65, second: 35})


def simulated(shop, private, model, people, shares=None):
    """Starts a March of an offer in a sandbox; `shares` says how many of a hundred buyers take each part of a choice."""
    plan = shop.call('/api/agent/scenario-years', headers=private)
    found = next(one for one in plan['offers'] if one['offer']['model'].startswith(f'{model}@'))
    offer = found['offer']
    sheet = stated([*plan['assumptions'], *found['assumptions']], people)
    taken = {'shares': stated(found['shares'], shares, 'part')} if shares else {}
    for line in [*sheet, *taken.get('shares', [])]:
        if line['source'].get('note') == 'Synthetic suite':
            line['source']['note'] = 'Order book of last March'
    year = shop.call('/api/agent/scenario-years', {'requestId': uuid.uuid4().hex, 'title': 'March', 'offer': offer['offer'], 'startDate': next_march(), **taken,
                                                   'days': 31, 'seed': 7, 'assumptions': sheet}, private)['id']
    return private, year


def finished(shop, private, year):
    """Waits until the simulation reached its last day."""
    until('the simulated month is over', lambda: shop.call(f'/api/agent/scenarios/{year}', headers=private)['runs'][0]['state'] == 'ready', 300)


def neighbour(shop):
    """The website of somebody else that shows the offer with the tag the shop hands out; returns its address."""
    tag = shop.call('/store-api/commerce/tasks/course-room', headers=shop.public)['embedTag']
    page = NEIGHBOUR.replace('OFFER', f'{tag}<script type="module" src="{shop.host.front.origin}/assets/elements.js"></script>').encode()

    class Website(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_GET(self):
            self.send_response(200)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Content-Length', str(len(page)))
            self.end_headers()
            self.wfile.write(page)
    server = ThreadingHTTPServer(('127.0.0.1', 0), Website)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return f'http://localhost:{server.server_port}/'


def todays_view(shop, answers):
    """The view a recorded model described for a sentence: the recording answers when the sentence is sent, and the view is saved and shared."""
    recorded = json.loads((ROOT / 'fixtures/saved-views/rentals-due-today.json').read_text())
    # Only the view is recorded. The reason a verdict must have is not, so no picture shows the text of the assistant.
    verdict = {'kind': 'use', 'reason': 'Not recorded.', 'entries': ['studio'], 'refusal': None, 'work': None}
    answers.says([recorded['sentence']], {'summary': 'Not recorded.', 'changes': [], 'experience': None, 'expected_experience_revision': None,
                                          'saved_view': recorded['described'], 'verdict': verdict})
    saved = {**recorded['described']['definition'], 'columns': ['machine', 'order', 'state', 'due', 'risk']}
    shop.call('/api/studio/views/rentals_today', {'revision': 0, 'definition': saved, 'sharedRole': 'counter',
                                                  'titles': {'en-GB': 'Today’s rentals at risk', 'de-DE': recorded['described']['title']}}, method='PUT')
    return recorded['sentence']


def open_shop(host, answers):
    shop = Workshop(host, 'rheinwerk', 'Rheinwerk', 'Tomas Berger')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': {**COMPANY, 'name': 'Rheinwerk GmbH', 'brandName': {'en-GB': 'Rheinwerk', 'de-DE': 'Rheinwerk'}}}, method='PUT')
    for product in PRODUCTS:
        shop.product(*product)
    offers = publish_offers(shop)
    # A sandbox offers the newest year of another one first, so the two that are compared come last.
    years = [begin_choice(shop), *(begin_year(shop, name, count) for name, count in (('One excavator', 1), ('Two excavators', 2)))]
    people = {'customer': shop.customer(AMIRA), 'partner': shop.customer(NOEMI)}
    orders = take_orders(shop, offers, people)
    members = colleagues(shop)
    bill_power(shop, offers['workshop-power'], members['manager'])
    read_meter(shop, orders['late'], month(0), 'hour', 31)
    read_meter(shop, orders['whole'], month(0), 'kWh', 64)
    share(shop, people['partner'], [orders['second'], orders['whole']])
    models = dict.fromkeys(['physical-goods', *offers], '1.0.0')
    new_power_price(shop, models)
    models['workshop-power'] = '2.0.0'
    winter_prices(shop, models)
    models['compactor-hire'] = '2.0.0'
    evening = repair_evening.taken_over(shop, sandbox(shop, repair_evening.TITLE), Workshop(host, 'studio-fjord-files', 'Studio Fjord', 'Ole Fjeld', 'SF'), host.publisher)
    stages = {'spring': spring_prices(shop, models), 'page': offer_page(shop), 'choice': years[0][0]['x-tenant'], 'year': years[1][0]['x-tenant']}
    sentence = todays_view(shop, answers)
    for private, year in years:
        finished(shop, private, year)
    return {'id': shop.id, 'members': members, 'people': people, 'orders': orders, 'stages': stages, 'neighbour': neighbour(shop), 'sentence': sentence, 'march': next_march(),
            'evening': evening}
