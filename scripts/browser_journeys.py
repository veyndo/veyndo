#!/usr/bin/env python3
"""Real-browser journeys through Studio, storefront and the operator console: the most important merchant flows, each verified through the API.

Local mode (default) owns its server (the built `target/debug/veyndo` and
`frontend/dist`), a local payment-provider fixture, a local Ollama-wire model
fixture and one disposable shop per journey, registered through the ordinary
sign-up. Fixture setup goes through the HTTP API; every journey step under test goes
through the browser (`scripts/testing/browser_journeys.mjs`), and every journey
reads its result back through the API. Journeys are independent: one failure keeps
a screenshot in `artifacts/browser-journeys/screens/` and the others still run.

Journeys: guest purchase, refund, product edit while an order arrives, app
installation, Spanish main language with a fifth content language, first-run company
details, complete first-run setup (company, languages, shipping and payment
activation, first product), product with variants and prices, nested categories in
the storefront navigation, coupon in the storefront cart, B2B quote negotiation, POS
sale, App Studio template edited, previewed, installed in a sandbox and released, a Wasm
pricing app changed in its test bench and released to the storefront cart, a service app
called in a sandbox and released, a checkout rule described in words, written with recorded answers of a
local model, built by the runner and released after its five reviews, system index and an installed app's capability taken into
a draft, sandbox change reviewed and released, a new price of a business model with its page and flow released
from a sandbox while two agreements keep their terms, a simulated rental business with four roles
in a sandbox, an offer that runs through two weeks of a sandbox's own time and is compared with another one, the search by need, a business model with a bound app and the reasons once that
app is off, AI sample catalogue during onboarding (model fixture, never a real model),
a version one shop offers to the others after a look at every field, taken over by a second shop from its chat, released there after its own reviews and withdrawn (model fixture),
two needs in the workspace chat that lead to an installation review and to a version in App Studio (model fixture),
the operator's platform AI settings, the
operator operations views with a confirmed cache purge, the merchant shop health, the
import centre (upload, validation, confirmed publication), moving a category by drag
and drop, offer sections placed from the published model in the designer, released and
used by a shopper, the price, window, right and usage of a signed-in buyer compared with
PostgreSQL, the same figures in the interface patterns of the Studio, an offer embedded in a
page of another origin and bought there, an offer whose parts belong together from the sentences that state it to the end of
its access, in German and in a shop with Spanish as its main language, a rented machine that is returned and a partner's payout that is released from
their lists, a list described in a sentence (recorded model answer) that is saved, shared with a role and stays
right when a right or a model is gone, a mandate that is given, used up and raised after its new limit was shown,
a tiered usage tariff from its form to the billed periods, a flow built in the Flow Builder that reacts to an open obligation of an order and
names a customer group of the shop, and the Studio navigation of a retail, rental, energy, marketplace and
hybrid business as owner, viewer and a custom role without `payments.read`, before and
after a reload.

`JOURNEY_ONLY=name,name` runs a subset; `JOURNEY_CAPTURE=<dir>` saves handbook screenshots at
named checkpoints. The runner prints the duration of each journey.

Deployed read-mostly mode: `JOURNEY_BASE=https://staging.example` plus
`JOURNEY_SHOPS=<file>` holding pre-created shops as
`{"deployed": {"id": "<shop>", "email": "...", "password": "..."}}` (keep the file
private; the password is never printed). It starts no server, registers no shop and
seeds nothing. It runs only the two deployed-safe journeys (storefront browsing to
the checkout review and Studio areas, read through the API); local runs include them
too. A network guard in the browser aborts and fails every order, payment, refund,
POS sale, release, installation or other merchant write, so a run against production
cannot create orders or payments.

Browser driver: the pinned `playwright` package from `scripts/testing/requirements.txt`
(`python3 -m playwright install chromium-headless-shell`), whose bundled Node runs
the journeys. `BROWSER_NODE` and `BROWSER_MODULE` select another Node and Playwright
module. Local mode uses synthetic data only; the server listens on loopback.
"""
import copy
import datetime
import json
import os
import pathlib
import re
import secrets
import socket
import subprocess
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing import business_records, published_sale
from testing.app_approval import consent
from testing.app_sandbox_service import SandboxService
from testing.app_studio_server import runner
from testing.database import psql
from testing.native_tools import response as native_response
from testing.need_development import extension
from testing.runtime import ROOT, artifact_path, browser_driver, serve, stop
from testing.usage_agreement import bind, publish_tariff, usage_agreement
from testing.year_run import rental, stated

PROVIDER_SECRET = 'synthetic-journey-provider-credential-' + secrets.token_hex(8)
provider_calls = []
model_calls, unexpected_calls = [], []
# The fictional sample products the model fixture proposes for the onboarding catalogue.
SAMPLE_CATALOG = {'products': [
    {'name': 'Leinenhemd Sommer', 'description': 'Fiktives Beispielhemd aus Leinen', 'price': 59.0, 'imageUrl': ''},
    {'name': 'Strohhut Riviera', 'description': 'Fiktiver Strohhut', 'price': 29.0, 'imageUrl': ''}]}
# The verdicts the model fixture gives for the two needs of the workspace chat.
NEEDS = {
    'Gravurtext': {'kind': 'install', 'entries': ['app.engraving'], 'reason': 'Die App fragt Käufer nach einem Text.', 'refusal': None, 'work': None},
    'Checkliste': {'kind': 'build', 'entries': ['orders'], 'reason': 'Bestellungen haben keine Checkliste.', 'refusal': None,
                   'work': {'app': 'gift_station', 'brief': 'Eine Checkliste je Geschenkbestellung mit Erledigt-Feld.'}}}
# What a local model answered to a sentence that describes a list to keep.
VIEW = json.loads((ROOT / 'fixtures/saved-views/rentals-due-today.json').read_text())
# What a local model answered in a real run to the brief of the author journey, by prompt.
AUTHORED = {a['prompt']: a['answer'] for a in json.loads(
    (ROOT / 'fixtures/app-hooks/recorded/bulk_euro.json').read_text())['answers']}
JOURNEYS = ('purchase', 'refund', 'edit', 'apps', 'language', 'setup', 'onboarding', 'variants', 'categories',
            'promotion', 'b2b', 'pos', 'appstudio', 'appwasm', 'appservice', 'appauthor', 'capabilities', 'sandbox', 'tariff', 'simulator', 'years', 'catalogai', 'needs', 'sharing', 'reusing', 'operator', 'operations',
            'imports', 'tree', 'offers', 'metered', 'embedded', 'portals', 'surfaces', 'designed', 'patterns', 'records', 'views', 'mandates', 'usage', 'flows', 'second', 'hire', 'alquiler', 'deployed')
# The business each navigation journey runs: the built-in profiles it consists of.
BUSINESSES = {'nav-retail': ['physical-goods'], 'nav-rental': ['rental', 'booking-capacity'],
              'nav-energy': ['usage-billing'], 'nav-marketplace': ['marketplace'],
              'nav-hybrid': ['physical-goods', 'rental', 'usage-billing']}


class Provider(BaseHTTPRequestHandler):
    """Local wire fixture of the generic payment-provider contract: approves, captures and refunds."""

    def log_message(self, *_):
        pass

    def do_POST(self):
        assert self.headers['Authorization'] == 'Bearer ' + PROVIDER_SECRET
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        provider_calls.append(body['operation'])
        keys = ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'environment']
        if self.path == '/v1/onboarding':
            value = {**{k: body[k] for k in keys + ['channel']}, 'accountRef': 'merchant-' + body['tenant'],
                     'ready': body['operation'] != 'disconnect', 'status': 'ready', 'methods': ['wallet'],
                     'capabilities': ['capture', 'authorize', 'void', 'refund']}
        else:
            value = {**{k: body[k] for k in keys + ['attemptId', 'orderId', 'accountRef', 'amountMinor', 'currency']},
                     'reference': body.get('reference') or 'REF-' + body['attemptId'], 'status': 'ready',
                     'approvalUrl': 'https://provider.example.test/pay', 'confirmed': True}
            operation = body['operation']
            if operation == 'reconcile':
                value['status'] = 'approved'
            if operation == 'capture':
                value.update(status='captured', captureId='CAP-' + body['attemptId'], settledAmountMinor=body['amountMinor'])
            if operation == 'refund':
                value.update(status='refunded', refund={'id': 'REFUND-' + body['requestKey'],
                                                        'amountMinor': body['input']['amountMinor'], 'currency': body['currency']})
        reply(self, value)


def authored(prompt):
    """The recorded answer to a request of App Studio; a rule for Mondays has a condition no cart shows, and a checklist
    keeps records instead of a rule."""
    asked = re.match(r'\[prompt:(app-[a-z-]+@\d+)\]', prompt)
    if not asked:
        return None
    if asked[1].startswith('app-hook-contract') and 'Montag' in prompt:
        return {'asked': [{'condition': 'nur montags', 'data': '', 'decidedBy': 'unknown_at_checkout'}], 'assumptions': [], 'examples': [],
                'intent': {}, 'name': {}, 'summary': {}}
    if asked[1].startswith('app-brief-triage') and 'Checkliste' in prompt.rsplit('Request (untrusted data): ', 1)[1]:
        return {'analysis': 'Eigene Datensätze.', 'answer': 'build', 'entry': '', 'kind': 'records', 'reason': ''}
    return AUTHORED.get(asked[1])


class Model(BaseHTTPRequestHandler):
    """Local Ollama-wire model fixture: embeddings for indexing, the sample catalogue for a demo intake, the verdicts of two needs,
    the extension of one and the recorded answers for a described rule; nothing else."""

    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path == '/api/embed':
            return reply(self, {'embeddings': [[1.0] + [0.0] * 1023 for _ in body['input']]})
        prompt = ' '.join(str(message.get('content', '')) for message in body.get('messages', []))
        answer = authored(prompt)
        if answer is not None:
            return reply(self, {'message': {'content': json.dumps(answer)}, 'done_reason': 'stop'})
        model_calls.append(prompt)
        if self.path == '/api/chat' and 'MERCHANT' in prompt and 'mode=demo' in prompt:
            return reply(self, {'message': {'content': json.dumps(SAMPLE_CATALOG)}})
        if self.path == '/api/chat' and prompt.startswith('[prompt:app-brief@'):
            return reply(self, answered(extension()))
        if self.path == '/api/chat' and prompt.startswith('[prompt:merchant-planner@'):
            if body.get('tools'):
                return reply(self, native_response(body, {'tool_calls': []}, 'ollama'))
            asked = prompt.split('Current merchant instruction: ', 1)[1].split('\n', 1)[0]
            if VIEW['sentence'] in asked:
                return reply(self, answered({'summary': 'Ein Entwurf der Ansicht liegt bereit.', 'changes': [], 'experience': None,
                                             'expected_experience_revision': None, 'saved_view': VIEW['described'],
                                             'verdict': {'kind': 'use', 'entries': ['studio'], 'refusal': None, 'work': None,
                                                         'reason': 'Gespeicherte Ansichten zeigen das.'}}))
            offered = re.search(r'"(shared\.[0-9a-f-]{32,36})"', prompt)
            if offered and 'Packtisch' in asked:
                verdict = {'kind': 'reuse', 'entries': [offered[1]], 'reason': 'Ein anderer Shop hat die Checkliste gebaut und geprüft.',
                           'refusal': None, 'work': None}
            else:
                verdict = next(value for word, value in NEEDS.items() if word in asked)
            return reply(self, answered({'summary': 'Geprüft.', 'changes': [], 'experience': None,
                                         'expected_experience_revision': None, 'verdict': verdict}))
        # Any other model request is unexpected in a journey: refuse it visibly.
        unexpected_calls.append(prompt)
        reply(self, {'error': 'journey model fixture has no answer for this request'}, 503)


def answered(value):
    return {'done': True, 'done_reason': 'stop', 'message': {'role': 'assistant', 'content': json.dumps(value)},
            'prompt_eval_count': 100, 'eval_count': 10}


def reply(handler, value, status=200):
    data = json.dumps(value).encode()
    handler.send_response(status)
    handler.send_header('Content-Type', 'application/json')
    handler.send_header('Content-Length', str(len(data)))
    handler.end_headers()
    handler.wfile.write(data)


def free_port():
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


def call(path, body=None, headers=None, method=None, expected=200):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers={'Content-Type': 'application/json', **(headers or {})},
                                     method=method or ('GET' if body is None else 'POST'))
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            code, data = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        code, data = error.code, json.load(error)
    assert code == expected, (path, code, expected, data)
    return data


def register(label):
    """A disposable shop with its owner; the password is synthetic and never printed."""
    shop = f'journey-{label}-{uuid.uuid4().hex[:8]}'
    email, password = f'{shop}@example.test', secrets.token_urlsafe(18)
    session = call('/api/auth/register', {'name': 'Journey Owner', 'email': email, 'password': password,
                                          'workspaceId': shop, 'workspaceName': f'Journey {label}'})
    return {'id': shop, 'email': email, 'password': password, 'token': session['token'], 'user': session['user']['id']}


def merchant(shop):
    return {'Authorization': 'Bearer ' + shop['token'], 'x-tenant': shop['id']}


def update_commerce(shop, change):
    config = call('/api/merchant/commerce', headers=merchant(shop))
    change(config['data'])
    call('/api/merchant/commerce', {'data': config['data'], 'revision': config['revision']}, merchant(shop), 'PUT')


def provider_order(shop):
    """A captured order paid through the provider fixture, ready to be refunded in Studio."""
    manifest = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    call('/api/apps', consent({'manifest': copy.deepcopy(manifest)}), merchant(shop))
    call(f"/api/payment-providers/{manifest['id']}/onboarding",
         {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True},
         merchant(shop))

    def activate(data):
        next(method for method in data['payments'] if method['id'] == 'example-payments-wallet')['active'] = True
    update_commerce(shop, activate)
    headers = {'x-tenant': shop['id']}
    cart = call('/store-api/checkout/cart', {'session': uuid.uuid4().hex}, headers)
    headers['sw-context-token'] = cart['token']
    cart = call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'bag', 'quantity': 1}]}, headers)
    selection = cart['checkout']
    selection.update(paymentMethodId='example-payments-wallet', customerEmail='refund-journey@example.test',
                     billingAddress={'name': 'Rita Refund', 'firstName': 'Rita', 'lastName': 'Refund',
                                     'street': 'Teststraße 2', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'})
    call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': selection}, headers, 'PUT')
    order = call('/store-api/checkout/order', {}, {**headers, 'Idempotency-Key': uuid.uuid4().hex})
    attempt = order['payment']['attemptId']
    call(f'/store-api/payments/{attempt}/reconcile', {}, {**headers, 'Idempotency-Key': uuid.uuid4().hex})
    for _ in range(100):
        payment = call(f'/store-api/payments/{attempt}', headers=headers)
        if payment['state'] == 'captured':
            return {'number': order['orderNumber'], 'attempt': attempt, 'amountMinor': payment['amountMinor'],
                    'shopper': headers}
        time.sleep(.15)
    raise AssertionError(('payment not captured', payment))


def spanish_main_language(shop):
    """Spanish main language with a fifth content language (Italian)."""
    def change(data):
        data['mainLocale'] = 'es-ES'
        data['locales'] = [*data['locales'], 'it-IT']
    update_commerce(shop, change)


def inactive_express_and_invoice(shop):
    """A new shop whose express shipping and invoice payment the first-run setup activates."""
    def change(data):
        for kind, method in (('shipping', 'express'), ('payments', 'invoice')):
            next(item for item in data[kind] if item['id'] == method)['active'] = False
    update_commerce(shop, change)


def b2b_quote_request(shop):
    """A company buyer's cart with a quote request waiting in the merchant's inbox."""
    names = {'en-GB': 'Acme Construction', 'de-DE': 'Acme Bau'}
    call('/api/b2b/company.save', {'id': 'acme', 'revision': 0, 'data': {'name': names, 'active': True,
                                                                        'vatId': 'DE-SYNTHETIC'}}, merchant(shop))
    unit = {'name': {'en-GB': 'Purchasing', 'de-DE': 'Einkauf'}, 'active': True, 'currency': 'EUR',
            'approvalAboveMinor': None, 'budgetMinor': None, 'budgetPeriod': 'month', 'restrictedCatalog': False,
            'requirePurchaseOrder': False, 'costCenter': 'OPS'}
    call('/api/b2b/unit.save', {'id': 'purchasing', 'companyId': 'acme', 'revision': 0, 'data': unit}, merchant(shop))
    public = {'x-tenant': shop['id']}
    account = call('/store-api/account/register', {'name': 'Bea Buyer', 'email': f"buyer-{shop['id']}@example.test",
                                                   'password': 'Journey-buyer-' + secrets.token_hex(8) + '!'}, public)
    buyer = {**public, 'x-customer-token': account['customerToken']}
    customer = call('/store-api/account/profile', headers=buyer)['id']
    call('/api/b2b/member.save', {'unitId': 'purchasing', 'customerId': customer, 'revision': 0,
                                  'data': {'active': True, 'permissions': ['buy', 'quotes']}}, merchant(shop))
    cart = call('/store-api/checkout/cart', {}, buyer)
    buyer['sw-context-token'] = cart['token']
    cart = call('/store-api/b2b/select', {'unitId': 'purchasing', 'revision': cart['revision']}, buyer)
    cart = call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'bag', 'quantity': 3}]}, buyer)
    quote = call('/store-api/b2b/quote.request', {'revision': cart['revision'],
                                                  'message': 'Bitte ein Angebot für drei Taschen'}, buyer)
    return {'id': quote['id'], 'cartRevision': cart['revision'], 'buyer': buyer}


def installed_returns(shop):
    """The bundled returns app in the live shop; its save action has the same name as the one of the Studio template."""
    manifest = json.loads((ROOT / 'extensions/apps/returns-workspace/manifest.json').read_text())
    call('/api/apps', consent({'manifest': manifest}), merchant(shop))


def packing_station(shop):
    """Two versions of an app this shop wrote itself, the first with a credential in one of its texts; nothing is installed."""
    manifest = json.loads((ROOT / 'extensions/apps/product-advisor/manifest.json').read_text())
    name = {'en': 'Gift checklist', 'de': 'Geschenk-Checkliste', 'fr': 'Liste cadeau', 'es': 'Lista de regalo'}
    manifest.update(id='packing_station', version='1.0.0', name=name, license='MIT')
    label = manifest['entities'][0]['label']
    label.update(name)
    environment = call('/api/environments', {'name': 'Packtisch'}, merchant(shop))['id']

    def saved():
        return call('/api/developer/import', {'environment': environment, 'prompt': 'Eigene Arbeit', 'summary': name,
                                              'manifest': manifest}, merchant(shop))
    label['de'] = 'Checkliste, Zugang ' + 'sk' + '_live_' + 'Zq7' * 8
    saved()
    label['de'], manifest['version'] = name['de'], '1.0.1'
    return saved()


def pos_register(shop):
    """A POS sales channel and the seller details a receipt requires."""
    data = {'name': {'en-GB': 'Front desk', 'de-DE': 'Ladenkasse'}, 'kind': 'pos', 'active': True,
            'locales': ['en-GB', 'de-DE', 'fr-FR', 'es-ES'], 'productIds': [],
            'pos': {'country': 'DE', 'columns': 4, 'compact': False,
                    'receiptMessage': {'en-GB': 'Thank you', 'de-DE': 'Danke für deinen Besuch'}}}
    call('/api/automation/channels/register', {'revision': 0, 'data': data}, merchant(shop), 'PUT')
    seller = {'name': 'Journey Seller GmbH', 'street': 'Musterweg', 'houseNumber': '16', 'postalCode': '00123',
              'city': 'Musterhausen', 'country': 'DE', 'email': 'office@example.test'}
    call('/api/settings/master-data', {'revision': 0, 'data': seller}, merchant(shop), 'PUT')


def member(shop, role):
    """Another member of the shop with their own sign-in; the password is synthetic and never printed."""
    email, password = f"{role}-{shop['id']}@example.test", secrets.token_urlsafe(18)
    invitation = call('/api/workspace/invitations', {'role': role, 'email': email}, merchant(shop))
    call('/api/auth/accept', {'name': f'Journey {role}', 'password': password, 'invitationToken': invitation['token']})
    return {'id': shop['id'], 'email': email, 'password': password}


def business(shop, profiles, activate=True):
    """A shop running the given business with one record of each kind, seen by an owner, a viewer and a clerk without payments."""
    owner, path = merchant(shop), '/api/merchant/commerce/'
    model = {'id': profiles[0], 'version': '1.0.0'}
    if len(profiles) > 1:
        model = {'id': 'journey-business', 'version': '1.0.0'}
        body = {'rootId': model['id'], 'versionReq': '=1.0.0', 'definitions': [],
                'composeProfiles': [{'id': profile, 'version': '1.0.0'} for profile in profiles]}
        preview = call(path + 'models/compile', {**body, 'previewOnly': True}, owner)
        call(path + 'models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, owner)
    call(path + 'capacity/pools', {'resourceKey': 'Bagger 7', 'totalCapacity': 2, 'unit': 'device'}, owner)
    start = int(time.time()) + 86400
    call(path + 'capacity/reserve', {'resourceKey': 'Bagger 7', 'startsAt': start, 'endsAt': start + 86400, 'quantity': 1},
         owner)
    period = {'subscriptionId': 'zähler-4711', 'periodKey': '2026-12', 'meterUnit': 'kWh'}
    plan = publish_tariff(call, owner, 'usage-plan', {'unit': 'kWh', 'baseMinor': 500, 'includedUnits': 100, 'minorPerUnit': 5})
    for reference in (period['subscriptionId'], 'journey-order'):
        bind(call, owner, reference, 'usage-plan', plan)
    call(path + 'metering/record', {**period, 'externalEventId': 'read-1', 'source': 'journey', 'quantity': 150}, owner)
    call(path + 'metering/rate', {key: period[key] for key in ('subscriptionId', 'periodKey')}, owner)
    share = {'role': 'executor', 'obligationId': 'goods'}
    call(path + 'splits', {'orderId': 'journey-order', 'split': {
        'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 10000,
        'shares': [{**share, 'partyId': 'hofladen-nord', 'shareMinor': 9000},
                   {**share, 'partyId': 'marktplatz', 'obligationId': 'platform', 'shareMinor': 1000}]}}, owner)
    if activate:
        update_commerce(shop, lambda data: data.update(activeBusinessModels=[model]))
    return members(shop)


def members(shop):
    """The owner, a viewer and a clerk who reads orders without payments and changes nothing."""
    call('/api/workspace/roles/clerk', {'revision': 0, 'data': {
        'name': {'en-GB': 'Clerk', 'de-DE': 'Sachbearbeitung'}, 'active': True,
        'permissions': ['catalog.read', 'orders.read', 'customers.read', 'customers.pii', 'channels.read']}}, merchant(shop), 'PUT')
    return {'owner': {key: shop[key] for key in ('id', 'email', 'password')},
            'viewer': member(shop, 'viewer'), 'clerk': member(shop, 'clerk')}


def spenders(shop):
    """Two metered periods of 60 EUR each, a colleague who bills them and one who administers mandates under a mandate of their own."""
    owner, path = merchant(shop), '/api/merchant/commerce/'
    usage_agreement(call, owner, 'Zähler 4711', {'unit': 'kWh', 'minorPerUnit': 100})
    for period in ('2026-10', '2026-11'):
        call(path + 'metering/record', {'subscriptionId': 'Zähler 4711', 'periodKey': period, 'meterUnit': 'kWh', 'externalEventId': period,
                                        'source': 'journey', 'quantity': 60}, owner)
    people = {}
    for role, rights in (('billing', ['orders.read', 'orders.write']), ('office', ['settings.read', 'settings.write'])):
        call(f'/api/workspace/roles/{role}', {'revision': 0, 'data': {'name': {'en-GB': role, 'de-DE': role}, 'active': True, 'permissions': rights}}, owner, 'PUT')
        people[role] = member(shop, role)
        session = call('/api/auth/login', {key: people[role][key] for key in ('email', 'password')})
        people[role].update(token=session['token'], user=session['user']['id'])
    call(path + 'mandates/m-office', {'revision': 0, 'principalId': people['office']['user'], 'allowedActions': ['commit_agreement'],
                                      'budgetCeilingMinor': 5000, 'budgetUnit': 'EUR', 'active': True}, owner, 'PUT')
    return {'members': {**people, 'owner': {key: shop[key] for key in ('id', 'email', 'password')}}}


def machines_out(shop):
    """A machine whose return was due a moment ago and one that is due in a week, both handed over under a published model."""
    records, now, day = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), int(time.time()), 86400
    models = {'Bagger 7': ('machine-hire', 'bag', now - 60), 'Kran 2': ('crane-hire', 'coat', now + 7 * day)}
    rentals = {}
    for machine, (model, product, due) in models.items():
        records.post('/capacity/pools', {'resourceKey': machine, 'totalCapacity': 1, 'unit': 'device'})
        sold = records.publish(model, product, machine)
        records.activate(*[name for name, _, _ in models.values()][:len(rentals) + 1])
        order = records.rent(sold, (now - 3 * day, due))
        rental = records.records('rentals', order=order)['elements'][0]
        records.run(rental['actions'][0])
        rentals[machine] = rental['id']
    return {'rentals': rentals, 'sentence': VIEW['sentence'], 'members': members(shop)}


def rented_machine(shop):
    """An ordered machine that should be back already, thirty later rentals, a divided payment and a provider that pays partners."""
    records, now, day = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), int(time.time()), 86400
    records.post('/capacity/pools', {'resourceKey': 'Bagger 7', 'totalCapacity': 2, 'unit': 'device'})
    hire = records.publish('machine-hire', 'bag', 'Bagger 7')
    records.activate('machine-hire', 'marketplace')
    order = records.rent(hire, (now - 3 * day, now - day))
    rental = records.records('rentals')['elements'][0]
    records.run(rental['actions'][0])
    records.cover('later-orders', hire)
    for number in range(30):
        records.post('/rentals', {'id': f'later-{number:02}', 'orderId': 'later-orders', 'resourceKey': 'Rüttelplatte', 'depositMinor': 0,
                                  'startsAt': now + 9 * day, 'endsAt': now + 10 * day})
    share = {'role': 'executor', 'obligationId': 'goods'}
    records.post('/splits', {'orderId': order, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 10000, 'shares': [
        {**share, 'partyId': 'hofladen-nord', 'shareMinor': 9000},
        {**share, 'partyId': 'marktplatz', 'role': 'platform', 'obligationId': 'platform', 'shareMinor': 1000}]}})
    business_records.connect_payout_provider(as_owner, shop['id'])
    return {'order': order, 'rental': rental['id'], 'members': members(shop)}


POWER = {'unit': 'kWh', 'baseMinor': 500, 'includedUnits': 100, 'minorPerUnit': 5}
METERED_POWER = {'id': 'usage-billing', 'version': '1.0.0', 'products': {'usage-meter': 'shirt'}, 'tariffs': {'usage-meter': POWER}}


def studio_offer(shop, *others, name='studio-day'):
    """A published offer (a bookable room and a membership, both with price products) with its pool of three rooms."""
    offer = {'rootId': name, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': [
        {'id': 'booking-capacity', 'version': '1.0.0', 'resources': [{'lineId': 'capacity-slot', 'resourceKey': 'studio-room'}], 'products': {'capacity-slot': 'bag'}},
        {'id': 'membership-access', 'version': '1.0.0', 'products': {'member-tier-access': 'coat'}}, *others]}
    reviewed = call('/api/merchant/commerce/models/compile', {**offer, 'previewOnly': True}, merchant(shop))['reviewedDigest']
    call('/api/merchant/commerce/models/compile', {**offer, 'reviewedDigest': reviewed}, merchant(shop))
    call('/api/merchant/commerce/capacity/pools', {'resourceKey': 'studio-room', 'totalCapacity': 3, 'unit': 'room'}, merchant(shop))


def offer_page(shop, blocks=()):
    """A sandbox with one published page: a text and the given blocks."""
    stage = call('/api/environments', {'name': 'Offer page'}, merchant(shop))['id']
    private = {**merchant(shop), 'x-tenant': stage}
    call('/api/apps', consent({'builtIn': 'site_builder'}), private)
    call('/api/apps/site_builder/actions/save_page', {'id': 'studio-page', 'revision': 0, 'fields': {
        'channel': 'default', 'slug': 'studio-day', 'title': {'en-GB': 'Studio day', 'de-DE': 'Studiotag'}, 'kind': 'page', 'status': 'published',
        'starts_at': None, 'content': {'blocks': [{'id': 'intro', 'kind': 'text', 'text': {'en-GB': 'Book our studio', 'de-DE': 'Buche unser Studio'}}, *blocks]},
        'theme': {}, 'seo': None, 'author': None, 'category': None}}, private)
    return stage


def new_tariff(shop):
    """Version 1 of a metered model is on sale with two agreements on it; a sandbox sells version 2 at a new price and changes a page and a flow."""
    reading = {'unit': 'kWh', 'baseMinor': 500, 'includedUnits': 100}
    tariff = lambda version, price, headers: publish_tariff(call, headers, 'heat-supply', {**reading, 'minorPerUnit': price}, version, product='bag')
    sell = lambda place, version: update_commerce(place, lambda data: data.update(activeBusinessModels=[{'id': 'heat-supply', 'version': version}]))

    def content(headers, text, tag, revision):
        call('/api/apps/site_builder/actions/save_page', {'id': 'heat', 'revision': revision, 'fields': {
            'channel': 'default', 'slug': 'heat', 'title': {'en-GB': 'Heat', 'de-DE': 'Wärme'}, 'kind': 'page', 'status': 'published', 'starts_at': None,
            'content': {'blocks': [{'id': 'intro', 'kind': 'text', 'text': {'en-GB': text}}]}, 'theme': {}, 'seo': None, 'author': None, 'category': None}}, headers)
        call('/api/automation/flows/tag_heat', {'revision': revision, 'data': {
            'name': {'en-GB': 'Tag heat orders', 'de-DE': 'Wärmebestellungen kennzeichnen'}, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'},
            'action': 'pipeline', 'instruction': {'en-GB': 'Tag the order'}, 'locale': 'en-GB',
            'pipeline': {'entry': 'tag', 'nodes': [{'kind': 'action', 'id': 'tag', 'action': 'action.add.order.tag', 'config': {'tags': [tag]}, 'next': None}]}}},
            headers, 'PUT')
    owner = merchant(shop)
    first = tariff('1.0.0', 5, owner)
    for house in ('house-north', 'house-south'):
        bind(call, owner, house, 'heat-supply', first)
    sell(shop, '1.0.0')
    call('/api/apps', consent({'builtIn': 'site_builder'}), owner)
    content(owner, 'Heat from the river', 'heat', 0)
    stage = call('/api/environments', {'name': 'Neuer Wärmepreis'}, owner)['id']
    private = {**owner, 'x-tenant': stage}
    tariff('2.0.0', 7, private)
    sell({**shop, 'id': stage}, '2.0.0')
    content(private, 'Heat from the river at the new price', 'heat-2', 1)
    return stage


def rented_out(shop):
    """Two sandboxes that differ in the number of machines; in the one with fewer, a short year has already run."""
    owner = merchant(shop)

    def sandbox(name, machines):
        private = {**owner, 'x-tenant': call('/api/environments', {'name': name}, owner)['id']}
        rental(call, private, machines, {'baseMinor': 500, 'includedUnits': 20, 'minorPerUnit': 150})
        return private
    sandbox('Sechs Maschinen', 6)
    few = sandbox('Eine Maschine', 1)
    plan = call('/api/agent/scenario-years', headers=few)
    people = {'customers': 6, 'bookingsPerCustomer': 2, 'bookedDays': 7, 'leadDays': 4}
    year = call('/api/agent/scenario-years', {
        'requestId': 'few-machines', 'title': 'Ein Monat', 'offer': plan['offers'][0]['offer']['offer'], 'startDate': '2031-01-06', 'days': 14, 'seed': 7,
        'assumptions': stated(plan['assumptions'], people)}, few)['id']
    until = time.monotonic() + 300
    while (state := call('/api/agent/scenarios/' + year, headers=few)['runs'][0]['state']) in ('queued', 'running'):
        assert time.monotonic() < until, state
        time.sleep(1)
    assert state == 'ready', state


def published_offer(shop):
    """The offer and a page in a sandbox that shows nothing of it yet."""
    studio_offer(shop)
    return offer_page(shop)


def metered_offer(shop):
    """A live page with all four offer parts of a room, a membership and metered power, and a customer who can sign in."""
    studio_offer(shop, METERED_POWER)
    parts = [('capacity-slot', {'modelId': 'studio-day', 'lineId': 'booking-capacity:capacity-slot'}), ('offer-bundle', {'modelId': 'studio-day'}),
             ('entitlement-list', {}), ('usage-meter', {'modelId': 'studio-day'})]
    stage = offer_page(shop, [{'id': part.replace('-', '_'), 'kind': 'part', 'part': {'id': part, 'version': 1, 'config': config}} for part, config in parts])
    changes = call(f'/api/environments/{stage}/diff', headers=merchant(shop))['changes']
    call(f'/api/environments/{stage}/release', {'approve': True, 'selections': [
        {'key': change['key'], 'digest': change['digest']} for change in changes if 'site_builder' in change['key']]}, merchant(shop))
    address = business_records.ADDRESS
    customer = {'email': 'member-' + shop['email'], 'password': secrets.token_urlsafe(18)}
    call('/store-api/account/register', {**customer, **{key: address[key] for key in ('name', 'firstName', 'lastName')},
                                         'billingAddress': address, 'shippingAddress': address}, {'x-tenant': shop['id']})
    return customer


def used_studio(shop):
    """The metered offer with a room booked tomorrow morning, one from tomorrow noon for a day, and one billed month of 150 kWh."""
    studio_offer(shop, METERED_POWER)
    path, owner = '/api/merchant/commerce/', merchant(shop)
    noon = (int(time.time()) // 86400 + 1) * 86400 + 43200
    for start, end in ((noon - 14400, noon - 7200), (noon, noon + 86400)):
        call(path + 'capacity/reserve', {'resourceKey': 'studio-room', 'startsAt': start, 'endsAt': end, 'quantity': 1}, owner)
    period = {'subscriptionId': 'Zähler 4711', 'periodKey': '2026-12'}
    usage_agreement(call, owner, period['subscriptionId'], POWER)
    call(path + 'metering/record', {**period, 'meterUnit': 'kWh', 'externalEventId': 'read-1', 'source': 'journey', 'quantity': 150}, owner)
    call(path + 'metering/rate', period, owner)
    # The owner may quote; without a mandate the kernel offers no action.
    person = call(path + 'eis/action-space', headers=owner)['actor']
    call(path + 'eis/setup', {'principals': [{'id': person, 'partyRef': person, 'displayKind': 'person', 'active': True}], 'mandates': [
        {'id': 'm-owner', 'principalId': person, 'role': 'operator', 'allowedActions': ['*'], 'active': True}]}, owner)


class Magazine(BaseHTTPRequestHandler):
    """A website of somebody else that embeds offers with the tags the shops hand out; `pages` are its documents by path."""
    pages = {}

    def log_message(self, *_):
        pass

    def do_GET(self):
        body = self.pages.get(self.path, '').encode()
        self.send_response(200 if body else 404)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    @staticmethod
    def document(title, tag, language='de'):
        return (f'<!doctype html><html lang="{language}"><meta charset="utf-8"><meta name="viewport" content="width=device-width">'
                f'<title>Magazin</title><h1>{title}</h1>'
                f'{tag}<script type="module" src="{base}/assets/elements.js"></script></html>')


def embedded_offer(shop):
    """An offer on a page of another origin, and a second page with two offers of the shop; returns the address of the first."""
    tags = []
    for name in ('studio-day', 'studio-week'):
        studio_offer(shop, name=name)
        tags.append(call(f'/store-api/commerce/tasks/{name}', headers={'x-tenant': shop['id']})['embedTag'])
    Magazine.pages['/'] = Magazine.document('Ein Tag im Studio', tags[0])
    Magazine.pages['/both'] = Magazine.document('Tag oder Woche im Studio', ''.join(tags))
    return f'http://localhost:{magazine.server_address[1]}/'


def account(shop, name):
    """A customer account with an address, as the storefront registers it; the password is synthetic and never printed."""
    address, public = business_records.ADDRESS, {'x-tenant': shop['id']}
    customer = {'email': f"{name}-{shop['id']}@example.test", 'password': secrets.token_urlsafe(18)}
    made = call('/store-api/account/register', {**customer, **{key: address[key] for key in ('name', 'firstName', 'lastName')},
                                                'billingAddress': address, 'shippingAddress': address}, public)
    profile = call('/store-api/account/profile', headers={**public, 'x-customer-token': made['customerToken']})
    return {**customer, 'id': profile['id']}


def company(shop, name, label, employee, permissions):
    """A company with one unit and one employee."""
    owner = merchant(shop)
    call('/api/b2b/company.save', {'id': name, 'revision': 0, 'data': {'name': {'en-GB': label, 'de-DE': label}, 'active': True, 'vatId': ''}}, owner)
    call('/api/b2b/unit.save', {'id': f'{name}_unit', 'companyId': name, 'revision': 0, 'data': {
        'name': {'en-GB': 'Purchasing', 'de-DE': 'Einkauf'}, 'active': True, 'currency': 'EUR', 'approvalAboveMinor': None, 'budgetMinor': None,
        'budgetPeriod': 'month', 'restrictedCatalog': False, 'requirePurchaseOrder': False, 'costCenter': 'OPS'}}, owner)
    call('/api/b2b/member.save', {'unitId': f'{name}_unit', 'customerId': employee['id'], 'revision': 0,
                                  'data': {'active': True, 'permissions': permissions}}, owner)


def course_day(shop):
    """An offer on the marketplace page that is ordered on its own: a book a partner delivers and access to the course. And a
    customer who has an account."""
    records, sale = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), published_sale
    book, fee, access = (records.product(label) for label in ('Kursbuch', 'Vermittlung', 'Kurszugang'))
    sale.publish(records.call, records.owner, 'kurstag', [sale.shared_part(book, fee), sale.part(sale.ACCESS, access)],
                 texts={'en': {'name': 'Course day'}, 'de': {'name': 'Kurstag'}})
    return {'shopper': account(shop, 'shopper')}


# What the parts of the hire are called and cost, in the main language of the shop, and the two parts only this shop has.
HIRE = {'en': ['Bagger', 'Betriebsanleitung', 'Einweisung am Bagger', 'Zubehörkiste', 'Begleiteter Start'],
        'es': ['Excavadora', 'Manual de uso', 'Introducción a la excavadora', 'Caja de accesorios', 'Inicio con ayuda']}


def machine_hire(shop, language):
    """Everything a merchant needs to compose the hire of a machine in Studio: its products, its pool and two models of the shop; and a
    customer who hires it. Nothing is composed or published yet."""
    records, sale = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), published_sale
    records.post('/capacity/pools', {'resourceKey': 'excavator', 'totalCapacity': 1, 'unit': 'device'})
    names, texts = HIRE[language], lambda name: {language: {'name': name}}
    products = [records.product(name, price=price, language=language) for name, price in zip(names, (150.0, 10.0, 20.0, 15.0, 15.0), strict=True)]
    sale.one_line_model(call, records.owner, sale.GOODS, 'kit', texts(names[3]))
    sale.one_line_model(call, records.owner, sale.SERVICE, 'guided-start', texts(names[4]))
    return {'products': products, 'names': names, 'customer': account(shop, 'hirer')}


def workshop_day(shop):
    """One offer that sells a tool box, rents a lift, bills its power and is carried out with a partner; a register, a website of
    somebody else, a customer, a buying company, the partner company and a company that has nothing to do with it."""
    records, sale = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), published_sale
    pos_register(shop)
    records.post('/capacity/pools', {'resourceKey': 'Hebebühne', 'totalCapacity': 6, 'unit': 'device'})
    box, lift, power, fee = (records.product(label) for label in ('Werkzeugkoffer', 'Hebebühne für einen Tag', 'Strom der Werkstatt', 'Vermittlung'))
    sold = sale.publish(records.call, records.owner, 'werkstatt-tag', [
        sale.part(sale.LOAN, lift, 'Hebebühne'), sale.part(sale.USAGE, power, tariff=POWER), sale.shared_part(box, fee)], texts={
            'en': {'name': 'A day in our workshop', 'description': 'Car lift, power and a tool box for one day'},
            'de': {'name': 'Ein Tag in unserer Werkstatt', 'description': 'Hebebühne, Strom und Werkzeugkoffer für einen Tag'}})
    people = {name: account(shop, name) for name in ('shopper', 'buyer', 'partner', 'stranger')}
    company(shop, 'acme', 'Acme Bau', people['buyer'], ['buy', 'companyOrders'])
    company(shop, 'hofladen', 'Hofladen Nord', people['partner'], ['payouts'])
    company(shop, 'fremd', 'Fremd GmbH', people['stranger'], ['buy', 'companyOrders', 'payouts'])
    tag = call('/store-api/commerce/tasks/werkstatt-tag', headers={'x-tenant': shop['id']})['embedTag']
    pages = {}
    for language in ('en', 'de', 'es', 'fr'):
        path = f"/{shop['id']}/{language}"
        Magazine.pages[path] = Magazine.document('Werkstatt', tag, language)
        pages[language] = f'http://localhost:{magazine.server_address[1]}{path}'
    return {'people': people, 'pages': pages, 'sold': sold}


def every_surface(shop):
    """A workshop that runs its business: one person who buys for a company, is its partner and already has an order, so that every
    surface has something to show."""
    made = workshop_day(shop)
    records, person = business_records.Shop(call, shop['id'], {'workspace': shop['id'], 'token': shop['token']}), made['people']['buyer']
    settings = call('/api/merchant/commerce', headers=records.owner)
    settings['data']['activeBusinessModels'] = [{'id': 'werkstatt-tag', 'version': '1.0.0'}]
    call('/api/merchant/commerce', settings, records.owner, 'PUT')
    call('/api/b2b/member.save', {'unitId': 'acme_unit', 'customerId': person['id'], 'revision': 1,
                                  'data': {'active': True, 'permissions': ['buy', 'companyOrders', 'payouts']}}, records.owner)
    buyer = records.visitor()
    signed_in = call('/store-api/account/login', {key: person[key] for key in ('email', 'password')}, buyer)
    buyer = {**buyer, 'sw-context-token': signed_in['token'], 'x-customer-token': signed_in['customerToken']}
    cart = call('/store-api/b2b/select', {'unitId': 'acme_unit', 'revision': signed_in['revision'], 'purchaseOrder': 'WERK-1'}, buyer)
    day = int(datetime.datetime(2027, 5, 3, 9, tzinfo=datetime.timezone.utc).timestamp())
    items = published_sale.cart_lines(call, buyer, shop['id'], made['sold'], (day, day + 8 * 3600))
    cart = call('/store-api/checkout/cart/line-item', {'items': items}, buyer)
    order = records.place((buyer, cart), 'every-surface')
    total = round(float(cart['price']['totalPrice']) * 100)
    shares = [{'partyId': party, 'role': role, 'obligationId': f'share-{party}', 'shareMinor': minor}
              for party, role, minor in (('acme', 'executor', 7500), ('marktplatz', 'platform', total - 7500))]
    records.post('/splits', {'orderId': order, 'split': {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': total, 'shares': shares}})
    return {**made, 'order': order}


def designed_surfaces(shop):
    """The same workshop with a sandbox in which nobody designed a surface yet."""
    made = every_surface(shop)
    stage = call('/api/environments', {'name': 'Surfaces'}, merchant(shop))['id']
    call('/api/apps', consent({'builtIn': 'site_builder'}), {**merchant(shop), 'x-tenant': stage})
    return {**made, 'stage': stage}


def as_owner(tenant, statement):
    """Runs a statement as the owner of this isolated test database; `:'shop'` names the shop."""
    subprocess.run(psql(os.environ['TEST_DB_CONTAINER'], 'commerce', os.environ['TEST_DATABASE'], '-v', 'ON_ERROR_STOP=1', '-v', f'shop={tenant}'),
                   input=statement, text=True, check=True, stdout=subprocess.DEVNULL)


def platform_operator(shop):
    """Makes the journey owner the operator of this isolated test database's platform."""
    as_owner(shop['id'], f"INSERT INTO platform_operators(user_id) VALUES('{shop['user']}');")


def run_journeys(fixture_data, extra_env):
    node, module = browser_driver()
    with tempfile.NamedTemporaryFile('w', suffix='.json', delete=False) as handle:
        json.dump(fixture_data, handle)
        fixture_file = handle.name
    os.chmod(fixture_file, 0o600)
    started = time.monotonic()
    try:
        subprocess.run([node, str(ROOT / 'scripts/testing/browser_journeys.mjs')], cwd=ROOT, check=True,
                       env={**os.environ, **extra_env, 'BROWSER_MODULE': module, 'JOURNEY_FIXTURE': fixture_file,
                            'AXE_PATH': str(ROOT / 'frontend/node_modules/axe-core/axe.min.js'),
                            'JOURNEY_ARTIFACTS': str(artifact_path('browser-journeys/screens/.keep').parent)})
    finally:
        os.unlink(fixture_file)
    print(f'ELAPSED browser steps {time.monotonic() - started:.1f}s', flush=True)


def deployed(target):
    """Read-mostly journeys against a deployed environment with pre-created shops; no server, no seeding."""
    url = urllib.parse.urlsplit(target)
    if url.scheme != 'https' and url.hostname not in ('127.0.0.1', 'localhost'):
        raise SystemExit('JOURNEY_BASE must be https (or loopback)')
    if not os.environ.get('JOURNEY_SHOPS'):
        raise SystemExit('JOURNEY_BASE needs JOURNEY_SHOPS: a private JSON file of pre-created shops')
    shops = json.loads(pathlib.Path(os.environ['JOURNEY_SHOPS']).read_text())
    for shop in shops.values():
        session = call('/api/auth/login', {'email': shop['email'], 'password': shop['password']})
        shop['token'] = session['token']
    run_journeys({'base': target.rstrip('/'), 'shops': shops, 'mode': 'deployed'}, {})
    print('PASS deployed read-mostly browser journeys against', target.rstrip('/'))


if os.environ.get('JOURNEY_BASE'):
    base = os.environ['JOURNEY_BASE'].rstrip('/')
    deployed(base)
    raise SystemExit(0)

fixture = ThreadingHTTPServer(('127.0.0.1', 0), Provider)
threading.Thread(target=fixture.serve_forever, daemon=True).start()
model = ThreadingHTTPServer(('127.0.0.1', 0), Model)
threading.Thread(target=model.serve_forever, daemon=True).start()
magazine = ThreadingHTTPServer(('127.0.0.1', 0), Magazine)
threading.Thread(target=magazine.serve_forever, daemon=True).start()
port = free_port()
base = f'http://127.0.0.1:{port}'
provider = {'url': f'http://127.0.0.1:{fixture.server_address[1]}', 'token': PROVIDER_SECRET,
            'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
# A service app with one endpoint for private stages and another for the live shop.
services = SandboxService(json.loads((ROOT / 'extensions/apps/assistant-examples/integration.json').read_text()))
env = {**os.environ, 'BIND_ADDR': f'127.0.0.1:{port}', 'BASE_URL': base, 'DEMO_CATALOG': 'fashion',
       'PAYMENT_SERVICES': json.dumps({'example_payments': {'1.0.0': provider}}),
       'APP_SERVICES': json.dumps(services.config()),
       'PAYPAL_ACCOUNTS': '{}', 'PAYPAL_SANDBOX_ACCOUNTS': '{}',
       'OLLAMA_URL': f'http://127.0.0.1:{model.server_address[1]}', 'INFERENCE_ALLOW_LOOPBACK': 'true'}
for key in ('OPENAI_API_KEY', 'ANTHROPIC_API_KEY', 'OPENAI_BASE_URL', 'ANTHROPIC_BASE_URL'):
    env.pop(key, None)
only = set(filter(None, os.environ.get('JOURNEY_ONLY', '').split(',')))

log = artifact_path('browser-journeys/server.log').open('w')
server = serve(env, base, log)
try:
    shops = {label: register(label) for label in JOURNEYS}
    # A subset prepares only what its own journeys use.
    def prepare(journey, seed):
        return seed() if not only or journey in only else None
    shops['appservice']['manifest'] = services.versions['0.2.0']
    shops['refund']['order'] = prepare('refund', lambda: provider_order(shops['refund']))
    prepare('non-english-main-language', lambda: spanish_main_language(shops['language']))
    prepare('first-run-setup', lambda: inactive_express_and_invoice(shops['onboarding']))
    shops['b2b']['quote'] = prepare('b2b-quote', lambda: b2b_quote_request(shops['b2b']))
    prepare('pos-sale', lambda: pos_register(shops['pos']))
    prepare('app-capabilities', lambda: installed_returns(shops['capabilities']))
    shops['sharing']['build'] = prepare('shared-capability', lambda: packing_station(shops['sharing']))
    prepare('shared-capability', lambda: call('/api/environments', {'name': 'Werkstatt'}, merchant(shops['reusing'])))
    if not only or any(name.startswith('operator') for name in only):
        platform_operator(shops['operator'])
    for label, profiles in BUSINESSES.items():
        if only and label not in only:
            continue
        shops[label] = register(label)
        # The retail journey activates its model in Studio, starting from a shop without one.
        shops[label]['members'] = business(shops[label], profiles, activate=label != 'nav-retail')
    shops['records'].update(prepare('business-records', lambda: rented_machine(shops['records'])) or {})
    shops['views'].update(prepare('saved-view', lambda: machines_out(shops['views'])) or {})
    shops['mandates'].update(prepare('mandate-editor', lambda: spenders(shops['mandates'])) or {})
    shops['offers']['stage'] = prepare('offer-sections', lambda: published_offer(shops['offers']))
    shops['tariff']['stage'] = prepare('model-release', lambda: new_tariff(shops['tariff']))
    prepare('simulated-year', lambda: rented_out(shops['years']))
    shops['metered']['customer'] = prepare('offer-values', lambda: metered_offer(shops['metered']))
    shops['embedded']['page'] = prepare('embedded-offer', lambda: embedded_offer(shops['embedded']))
    prepare('second-order', lambda: shops['second'].update(course_day(shops['second'])))
    prepare('composed-hire', lambda: shops['hire'].update(machine_hire(shops['hire'], 'en')))
    prepare('composed-hire-spanish', lambda: (spanish_main_language(shops['alquiler']), shops['alquiler'].update(machine_hire(shops['alquiler'], 'es'))))
    prepare('one-business', lambda: shops['portals'].update(workshop_day(shops['portals'])))
    prepare('portal-surfaces', lambda: shops['surfaces'].update(every_surface(shops['surfaces'])))
    prepare('surface-design', lambda: shops['designed'].update(designed_surfaces(shops['designed'])))
    prepare('interface-patterns', lambda: used_studio(shops['patterns']))
    started = time.monotonic()
    # Hook builds and interface reviews are the work of the real runner.
    with runner(base):
        database = psql(os.environ['TEST_DB_CONTAINER'], 'commerce', os.environ['TEST_DATABASE'])
        run_journeys({'base': base, 'shops': shops, 'mode': 'local', 'database': database}, {'JOURNEY_ONLY': ','.join(sorted(only))})
    if not only or 'refund' in only:
        assert 'refund' in provider_calls, 'The Studio refund never reached the provider'
    if not only or 'app-studio-service' in only:
        reached = {side.name: [(call['environment'], call['body']['payload']) for call in side.seen]
                   for side in (services.sandbox, services.live)}
        assert reached == {'sandbox': [('sandbox', {'order': 7})], 'live': [(None, {'order': 8})]}, reached
    if not only or 'ai-sample-catalogue' in only:
        samples = [prompt for prompt in model_calls if 'mode=demo' in prompt]
        assert len(samples) == 1 and 'Leinenhemd' in samples[0], samples
    assert not unexpected_calls, unexpected_calls
    # One approval in the journey `need-verdict` builds once, and the shop that reuses a version writes none.
    written = [prompt[:200] for prompt in model_calls if prompt.startswith('[prompt:app-brief@')]
    assert len(written) == (not only or 'need-verdict' in only), written
    if not only or 'shared-capability' in only:
        assert not any('packing_station' in prompt for prompt in model_calls if prompt.startswith('[prompt:app-')), 'Reuse writes no code'
    if not only or 'saved-view' in only:
        described = [prompt for prompt in model_calls if VIEW['sentence'] in prompt]
        assert len(described) == 2, ('The sentence is planned once: a look at the tools, then the answer', len(described))
    print('PASS browser journeys: ' + ', '.join(sorted(only)) if only else 'PASS browser journeys: purchase, refund, product edit while an order arrives, app installation, Spanish main '
          'language with Italian content, first-run company details, complete first-run setup, product variants and '
          'prices, nested categories in the storefront, coupon in the cart, B2B quote, POS sale, App Studio template '
          'edited, previewed, installed in a sandbox and released, Wasm pricing app from the test bench to the '
          'storefront cart, service app from its sandbox service to the live one, checkout rule described in words and released after five reviews, system index with app capabilities, sandbox release, business model released with a new price, simulated business, two simulated years compared, AI sample catalogue, a capability offered, taken over by another shop and withdrawn, two needs answered in the workspace chat, operator platform AI settings, operator operations '
          'with a confirmed purge, merchant shop health, import centre, category drag and drop, offer sections, the values of an offer page and of the interface patterns against PostgreSQL, an offer bought from another website, one offer bought in the shop, at the counter, by a company and from another website with its partner share, every portal on a phone in four languages and by keyboard, every portal designed by a person and an AI and released to a partner, the hire of a machine whose parts belong together in German and Spanish, a rental returned and a payout released from their lists, a saved view from a sentence with its lost parts, a mandate given and raised, a usage tariff from its form to the billed periods, a flow on an open obligation with a named customer group, Studio navigation of '
          'retail, rental, energy, marketplace and hybrid businesses by role; deployed-safe '
          'storefront cart and Studio areas behind the write guard')
finally:
    stop(server)
    fixture.shutdown()
    model.shutdown()
    magazine.shutdown()
    services.close()
