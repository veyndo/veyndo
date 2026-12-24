"""A workshop that sells its business to another shop: a day offer of a course place, a helmet and a membership, with everything it runs on.

`Workshop` builds it in a running shop over HTTP as a merchant does: products, a pool, a composed model, an app of its own with entities and
an action, a rule, two flows of which one calls a fixed address, a promotion, a price rule and a published page. Around it lies what never
leaves a shop: a customer, an order, stock and a credential. `Gateway` is the service of an app both installations run; it only counts calls.
Synthetic data only.
"""
import json
import secrets
import subprocess
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from . import published_sale
from .app_approval import consent
from .app_price_rules import TENTH
from .business_records import ADDRESS, Shop
from .installation import BINARY

LOCALES = ('en-GB', 'de-DE', 'es-ES', 'fr-FR')
MODEL, ROOM = 'workshop-day', 'workshop-bench'
SERVICE, FIXED = 'workshop_bell', 'https://bell.example.test/rooms/42'
PORT, DESK = 'workshop.notes', 'workshop_desk'
OFFER = f'offer:offer:{MODEL}@1.0.0'
PAGE = 'appdata:site_builder:pages:workshop-day'
UNITS = {'app:workshop_notes', 'flow:ring_bell', 'flow:tag_workshop', f'model:{MODEL}@1.0.0', OFFER, PAGE, f'pool:{ROOM}', 'price-rule:tenth_free@1.0.0',
         'promotion:first_day', 'rule:big_order'}


def words(en, de, es, fr):
    return dict(zip(LOCALES, (en, de, es, fr), strict=True))


class Gateway:
    """The service behind the app that rings; the shops reach it with the token of their installation."""

    def __init__(self):
        calls = self.calls = []

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                body = self.rfile.read(int(self.headers.get('Content-Length', '0')))
                calls.append((self.path, body.decode()))
                answer = b'{"rung":true}'
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(answer)))
                self.end_headers()
                self.wfile.write(answer)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_port}'

    def services(self):
        """APP_SERVICES of an installation that runs the app: the operator names its digest."""
        answer = subprocess.run([BINARY, '--app-digest', '/dev/stdin'], input=json.dumps(bell()), check=True, capture_output=True, text=True)
        return json.dumps({SERVICE: {'url': self.url, 'token': secrets.token_hex(16), 'approvedDigests': [answer.stdout.strip()]}})

    def rung(self, address=FIXED):
        """How often a flow called this address."""
        return sum(address in body for _, body in self.calls)

    def close(self):
        self.server.shutdown()
        self.server.server_close()


def bell():
    """The app with a service of its own; it is not part of the business, so every installation brings it."""
    text = words('Workshop bell', 'Werkstattglocke', 'Timbre del taller', 'Sonnette de l’atelier')
    to = {'type': 'object', 'additionalProperties': False, 'properties': {'to': {'type': 'string'}}, 'required': ['to']}
    return {'id': SERVICE, 'version': '1.0.0', 'coreApi': '1', 'runtime': 'service', 'name': text, 'permissions': ['service.call'], 'entities': [],
            'actions': [{'name': 'ring', 'handler': 'service', 'entity': None, 'description': 'Ring at an address', 'public': False, 'flowAllowed': True, 'inputSchema': to}]}


def notes():
    """An app the workshop made itself."""
    fields = [{'name': 'title', 'kind': 'string', 'required': True}, {'name': 'done', 'kind': 'boolean', 'required': False}]
    kept = {'type': 'object', 'additionalProperties': False, 'properties': {'id': {'type': 'string'}, 'fields': {'type': 'object'}}, 'required': ['id', 'fields']}
    return {'id': 'workshop_notes', 'version': '1.0.0', 'coreApi': '1', 'runtime': 'declarative',
            'name': words('Workshop notes', 'Werkstattnotizen', 'Notas del taller', 'Notes d’atelier'), 'permissions': ['data.read', 'data.write'],
            'entities': [{'name': 'notes', 'fields': fields}],
            'actions': [{'name': 'save', 'handler': 'save', 'entity': 'notes', 'description': 'Save a note', 'public': False, 'flowAllowed': True, 'inputSchema': kept,
                         'outputSchema': {'type': 'object'}}]}


def noted(app, **other):
    """The contract of a version of that app, as a shop keeps it: an agent saves a note without asking, and other apps call it under the name of its port."""
    [save] = app['actions']
    port = {'name': PORT, 'version': '1.0.0', 'action': 'save', 'inputSchema': save['inputSchema'], 'outputSchema': save['outputSchema']}
    facts = {'reversibility': {'kind': 'reversible'}, 'risk': 'low', 'effects': [], 'data': {'entities': ['app'], 'money': False, 'stock': False, 'pii': False}}
    return {'app': app['id'], 'version': app['version'], 'tools': {'save': facts}, 'provides': [port], **other}


def desk():
    """Another app the workshop made: it has no records of the notes and writes them through their port."""
    app = {'id': DESK, 'version': '1.0.0', 'coreApi': '1', 'runtime': 'declarative', 'name': words('Workshop desk', 'Werkstattpult', 'Mostrador del taller', 'Comptoir de l’atelier'),
           'permissions': ['data.read', 'data.write'], 'entities': [], 'actions': []}
    return {'manifest': app, 'contract': {'app': DESK, 'version': '1.0.0', 'consumes': [{'name': PORT, 'version': '^1.0'}]}}


def step(node, action, config, following=None):
    return {'kind': 'action', 'id': node, 'action': action, 'config': config, 'next': following}


def flow(name, condition, *steps):
    return {'name': name, 'active': True, 'event': 'order.placed', 'condition': condition, 'action': 'pipeline', 'locale': 'en-GB',
            'instruction': words('Runs after an order', 'Läuft nach einer Bestellung', 'Se ejecuta tras un pedido', 'Après une commande'),
            'pipeline': {'entry': steps[0]['id'], 'nodes': list(steps)}}


def goods(shop, name, text, price, stock=9, number=None):
    """A product with its texts in every language; returns its id."""
    sku = str(uuid.uuid4())
    shop.req('/api/merchant/products', {
        'id': sku, 'revision': 0, 'catalog': {'active': True, 'parentId': None, 'productNumber': number or f'WS-{sku[:6]}', 'options': {}, 'categoryIds': []},
        'commerce': {'price': price, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 2,
                     'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {locale.split('-')[0]: {'name': name[locale], 'description': text[locale]} for locale in LOCALES}}, shop.owner)
    return sku


class Workshop(Shop):
    """The shop that built the business."""

    def __init__(self, req, name, made=None):
        super().__init__(req, name, made)
        self.req('/api/apps', consent({'manifest': bell()}), self.owner)
        self.req('/api/apps', consent({'builtIn': 'site_builder'}), self.owner)
        self.products = [
            goods(self, words('Place at the bench', 'Platz an der Werkbank', 'Sitio en el banco', 'Place à l’établi'),
                  words('A place for one day', 'Ein Platz für einen Tag', 'Un sitio para un día', 'Une place pour un jour'), 60.0),
            goods(self, words('Workshop helmet', 'Werkstatthelm', 'Casco de taller', 'Casque d’atelier'),
                  words('One size', 'Einheitsgröße', 'Talla única', 'Taille unique'), 25.0),
            goods(self, words('Friend of the workshop', 'Freundschaft der Werkstatt', 'Amistad del taller', 'Ami de l’atelier'),
                  words('Access for members', 'Zugang für Mitglieder', 'Acceso para socios', 'Accès pour les membres'), 14.0)]
        self.build()

    def automation(self, kind, name, data, revision=0):
        return self.req(f'/api/automation/{kind}/{name}', {'revision': revision, 'data': data}, self.owner, method='PUT')

    def build(self):
        place, helmet, member = self.products
        self.post('/capacity/pools', {'resourceKey': ROOM, 'totalCapacity': 4, 'unit': 'place'})
        self.sold = published_sale.publish(self.call, self.owner, MODEL, [
            published_sale.part(published_sale.SLOT, place, ROOM), published_sale.part(published_sale.GOODS, helmet),
            published_sale.part('membership-access', member)])
        self.sell(MODEL)
        self.post('/eis/evaluators', {'portId': 'tenth_free', 'version': '1.0.0', 'sourceWat': TENTH, 'unitSchema': {}})
        self.req('/api/apps', consent({'manifest': notes(), 'contract': noted(notes())}), self.owner)
        self.automation('rules', 'big_order', {'name': words('Big order', 'Große Bestellung', 'Pedido grande', 'Grosse commande'), 'active': True,
                                               'condition': {'type': 'shopwareCondition', 'name': 'cartCartAmount', 'config': {'operator': '>', 'amount': 90}}})
        self.automation('promotions', 'first_day', {
            'name': words('First day', 'Erster Tag', 'Primer día', 'Premier jour'), 'active': True, 'code': 'FIRSTDAY', 'kind': 'absolute', 'amount': 5,
            'rule': {'type': 'ruleReference', 'ruleId': 'big_order'}, 'exclusive': False, 'priority': 0, 'maxUses': None, 'start': None, 'end': None})
        note = {'app': 'workshop_notes', 'action': 'save', 'arguments': {'id': 'last', 'fields': {'title': 'An order came in', 'done': False}}}
        self.automation('flows', 'tag_workshop', flow(
            words('Mark workshop orders', 'Werkstattbestellungen markieren', 'Marcar pedidos del taller', 'Marquer les commandes'),
            {'type': 'ruleReference', 'ruleId': 'big_order'},
            step('tag', 'action.add.order.tag', {'tags': ['workshop']}, 'note'), step('note', 'app_action', note)))
        self.automation('flows', 'ring_bell', flow(
            words('Ring the bell', 'Die Glocke läuten', 'Tocar el timbre', 'Sonner'), {'type': 'alwaysValid'},
            step('own', 'app_action', {'app': SERVICE, 'action': 'ring', 'arguments': {'to': f'bench@{self.id}.test'}}, 'fixed'),
            step('fixed', 'app_action', {'app': SERVICE, 'action': 'ring', 'arguments': {'to': FIXED}})))
        self.page(words('Your day at the bench', 'Dein Tag an der Werkbank', 'Tu día en el banco', 'Ta journée à l’établi'))

    def page(self, title, revision=0):
        parts = [('capacity-slot', {'modelId': MODEL, 'lineId': 'booking-capacity:capacity-slot'}), ('offer-bundle', {'modelId': MODEL})]
        text = words('Build something', 'Bau etwas', 'Construye algo', 'Construis quelque chose')
        self.req('/api/apps/site_builder/actions/save_page', {'id': 'workshop-day', 'revision': revision, 'fields': {
            'channel': 'default', 'slug': 'workshop-day', 'title': title, 'kind': 'page', 'status': 'published', 'starts_at': None,
            'content': {'blocks': [{'id': 'intro', 'kind': 'text', 'text': text}] + [
                {'id': part.replace('-', '_'), 'kind': 'part', 'part': {'id': part, 'version': 1, 'config': config}} for part, config in parts]},
            'theme': {}, 'seo': None, 'author': None, 'category': None}}, self.owner)

    def sell(self, *models):
        settings = self.req('/api/merchant/commerce', headers=self.owner)
        settings['data']['activeBusinessModels'] = [{'id': model, 'version': '1.0.0'} for model in models]
        self.req('/api/merchant/commerce', settings, self.owner, method='PUT')

    def private(self):
        """What the shop holds that never leaves it: words that may stand in no file of a package."""
        customer = {'email': f'person-{self.id}@example.test', 'password': secrets.token_urlsafe(18), 'name': 'Rosalind Quillfeather',
                    'firstName': 'Rosalind', 'lastName': 'Quillfeather', 'billingAddress': ADDRESS, 'shippingAddress': ADDRESS}
        self.req('/store-api/account/register', customer, self.public)
        order = self.order([{'referencedId': self.products[1], 'quantity': 2}], f'private-{self.id}')
        return [customer['email'], 'Quillfeather', order, self.id, f'bench@{self.id}.test', self.key('settings.read')['Authorization'].removeprefix('Bearer ')]
