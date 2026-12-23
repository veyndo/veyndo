"""Nord Atelier while it lets agents work: knowledge, boundaries, a goal with its experiment, private twins and agent commerce."""
import atexit
import contextlib
import datetime
import itertools
import json
import secrets
import subprocess
import tempfile
import uuid

from testing.app_approval import consent
from testing.experiment_shop import APP, Provider, Shop, together
from testing.handbook.people import BUYERS, COMPANY, Shopkeeper
from testing.https_front import HttpsFront
from testing.installation import BINARY
from testing.runtime import ROOT, artifact_path, free_port, serve, stop

CATALOGUE = True
CARE = 'Caring for the Cloud Knit'
SOURCES = [
    ('care', 'coat', True, 'Caring for the Harbor Wool Coat', 'Air the coat overnight instead of washing it. Brush it in the direction of the wool. '
     'Dry clean once a season at most. Hang it on a wide hanger and never put it in the dryer.'),
    ('care', 'bag', True, 'Caring for vegetable-tanned leather', 'Wipe the leather with a dry cloth. Treat it twice a year with a colourless leather balm. '
     'The cognac tone darkens in the light; that is normal and not a defect.'),
    ('shipping', None, True, 'Delivery times and costs', 'We deliver in Germany within two to three working days. Standard delivery is free from 100 euros. '
     'Express orders placed by noon leave our studio the same day.'),
    ('returns', None, True, 'Returning an order', 'You may return unworn pieces within 30 days. Put the slip from the parcel on top and use the return label. '
     'We refund within five working days after the parcel has arrived.'),
    ('warranty', None, True, 'Our repair promise', 'We replace lost buttons and open seams free of charge for two years. Send us a picture before you send the piece.'),
    ('datasheet', 'coat', False, 'Supplier data sheet: wool blend 380', 'Composition: 80 percent wool, 20 percent recycled polyamide. Weight: 380 grams per square metre. '
     'Lining: viscose. Woven in Prato, Italy.'),
    ('faq', None, False, 'Answers for the service team', 'A customer who asks for a size exchange gets the new size reserved for five days. Ask Mara before you offer more than ten percent.'),
    ('care', 'knit', False, CARE, 'Wash the knit by hand in cold water with a wool detergent. Press the water out in a towel and dry the knit flat. '
     'Small knots in the first weeks are normal; remove them with a wool comb.'),
]
ORDERS = [[('coat', 1), ('scarf', 1)], [('knit', 2)], [('bag', 1), ('scarf', 1)], [('shirt', 1), ('trousers', 1)], [('sneakers', 1)], [('coat', 1), ('scarf', 1)]]
DESIGN = {'title': 'Comparison layout for the winter collection', 'locale': 'en-GB', 'channel': 'default', 'control': 'discovery', 'treatment': 'comparison',
          'currency': 'EUR', 'durationHours': 720, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 5000, 'cupedTheta': 0}
# What a supplier's list looks like when a shop brings its catalogue along.
LIST = ('name,price,description,productNumber\n"Merino beanie",35.00,"Fine merino, knitted in one piece.",NA-7110\n'
        '"Wool gloves",45.00,"Lined with cashmere, with a ribbed cuff.",NA-7120\n"Leather belt",55.00,"Vegetable-tanned, with a brass buckle.",NA-7130\n')


def open_shop(host, answers):
    provider = connect_payments(host)
    shop = Shopkeeper(host, 'nordatelier-agents', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    for person, basket in zip(BUYERS, ORDERS):
        shop.order(person, basket)
    together(lambda source: document(shop, *source), SOURCES)
    shop.settings(boundaries)
    shop.call('/api/merchant/commerce/models/compile', {'rootId': 'repair-service', 'versionReq': '=1.0.0', 'definitions': [{
        'id': 'repair-service', 'version': '1.0.0', 'parameters': {}, 'values': {}, 'exports': ['repair'],
        'entries': [{'kind': 'capability', 'entryId': 'repair', 'capability': 'orders.fulfilment', 'version': '^1.0.0'}]}]})
    for app in ('returns-workspace', 'product-advisor'):
        manifest = json.loads((ROOT / f'extensions/apps/{app}/manifest.json').read_text())
        shop.call('/api/apps', consent({'manifest': manifest}))
    together(lambda copy: twin(shop, *copy), [('Copy of the shop', None), ('Copy without stock', empty), ('Winter accessories', bring)])
    measure(Trial(shop, provider))
    return {'id': shop.id, 'members': {'owner': shop.login}, 'care': CARE, 'hosted': hosted(host)}


def connect_payments(host):
    """The contract fixture behind the captures of the experiment; no picture shows it."""
    token = secrets.token_hex(16)
    provider = Provider(token)
    service = {'url': provider.url, 'token': token, 'environment': 'contract-fixture', 'approvalOrigins': ['https://provider.example.test']}
    host.env.update(PAYMENT_SERVICES=json.dumps({APP: {'1.0.0': service}}), DB_POOL_MAX='12')
    host.stop()
    host.start(SEED_DEMO='true')
    return provider


def process(host, role, **settings):
    """The environment of another process of the installation; it shares the database and nothing else."""
    return {**host.env, 'BOOTSTRAP_MODE': 'serve', 'PROCESS_ROLE': role, 'DB_POOL_MAX': '4', 'DB_RLS_REQUIRED': 'true', 'DB_SCOPE_REQUIRED': 'true',
            'DATABASE_URL': host.url('system'), 'DATABASE_RUNTIME_URL': host.url('system'), 'DATABASE_TENANT_URL': host.url('tenant'), **settings}


def hosted(host):
    """The process of an operator who gives every shop a domain and admits only models of his own; the models of its settings are never asked."""
    with tempfile.TemporaryDirectory() as folder:
        front = HttpsFront(folder)
    front.address = ('127.0.0.1', free_port())
    address = '{}:{}'.format(*front.address)
    env = process(host, 'http', BASE_URL=f'http://{address}', BIND_ADDR=address, COMMERCE_PUBLIC_ORIGIN=front.origin, SHOP_DOMAIN_SUFFIX='shops.example.test',
                  SOVEREIGN_AI='true', OLLAMA_URL='http://models.nordatelier.internal:11434', RERANKER_URL='http://ranking.nordatelier.internal:8080')
    atexit.register(stop, serve(env, f'http://{address}', artifact_path(f'{host.name}-hosted.log').open('w')))
    return front.origin


@contextlib.contextmanager
def cashiers(host):
    """Two more payment workers while many visitors pay at once."""
    with artifact_path(f'{host.name}-payments.log').open('w') as log:
        workers = [subprocess.Popen([BINARY], cwd=ROOT, stdout=log, stderr=log, env=process(host, 'payment-worker')) for _ in range(2)]
        try:
            yield
        finally:
            for worker in workers:
                stop(worker)


def document(shop, kind, product, public, title, content):
    made = shop.call('/api/knowledge/documents', {'title': title, 'content': content, 'kind': kind, 'locale': 'en-GB', **({'productId': product} if product else {})})
    if public:
        shop.call(f"/api/knowledge/documents/{made['id']}", {'approve': True, 'visibility': 'public', 'revision': 1}, method='PUT')


def boundaries(data):
    """Prices an agent may set by itself, and how much it may move on one day."""
    ranges = {'bag': (16000, 17500), 'coat': (23500, 25500), 'scarf': (5500, 6200)}
    data['aiPolicy'] = {'corridors': [{'productId': product, 'currency': 'EUR', 'minimumMinor': low, 'maximumMinor': high, 'minimumMarginBps': 0}
                                      for product, (low, high) in ranges.items()],
                        'autonomy': {'enabled': True, 'maxChangeBps': 500, 'productsPerDay': 20, 'maxDailyExposureMinor': 20000}}


def twin(shop, name, change):
    """A private copy of the shop; the attack test runs wherever something is in stock."""
    inside = {**shop.owner, 'x-tenant': shop.call('/api/environments', {'name': name})['id']}
    if change:
        change(shop, inside)
    if shop.call('/api/agent/scenario-readiness', headers=inside)['ready']:
        assert shop.call('/api/agent/scenario-probes', {}, inside)['summary'] == {'held': 9, 'breached': 0, 'review': 0}


def empty(shop, inside):
    """An imported catalogue starts without stock."""
    shop.host.sql("UPDATE products SET stock=0 WHERE tenant=:'stage';", stage=inside['x-tenant'])


def bring(shop, inside):
    """Three products of a list, with the test stock the panel offers."""
    prepared = shop.call('/api/merchant/catalog/intake', {'mode': 'csv', 'source': LIST, 'count': 3}, inside)
    known = {name: prepared[name] for name in ('settingsRevision', 'mainLocale', 'currency')}
    for draft in prepared['drafts']:
        shop.call('/api/merchant/catalog/intake/save', {**known, 'id': str(uuid.uuid4()), 'approve': True, 'taxRate': 19, 'demo': False, 'draft': draft}, inside)
    shop.call('/api/agent/scenario-stock', {'quantity': 10, 'approve': True}, inside)


class Trial(Shop):
    """The handbook's shop with the visitors, payments and refunds of the experiment suites."""

    def __init__(self, shop, provider):
        self.base, self.host, self.provider, self.id, self.h, self.door = shop.host.base, shop.host, provider, shop.id, shop.owner, shop.public
        self.goods = itertools.cycle(['scarf', 'knit', 'shirt', 'jeans', 'skirt', 'dress', 'trousers', 'sneakers'])
        manifest = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
        card = {**manifest['paymentProvider']['methods'][0], 'id': 'card', 'checkout': 'redirect', 'intent': 'capture', 'currencies': ['EUR'],
                'capabilities': ['capture', 'refund', 'void', 'details']}
        card.pop('delegatedCredentials', None)
        manifest['id'], manifest['paymentProvider']['methods'] = APP, [card]
        shop.call('/api/apps', consent({'manifest': manifest}))
        shop.call(f'/api/payment-providers/{APP}/onboarding', {'operation': 'start', 'channel': 'default', 'country': 'DE', 'requestKey': uuid.uuid4().hex, 'approve': True})
        shop.settings(lambda data: [method.update(active=True) for method in data['payments'] if method['id'] == 'experiment-fixture-card'])

    @property
    def product(self):
        return next(self.goods)

    def sql(self, statement, **values):
        return self.host.sql(statement, shop=self.id, **values)


def measure(trial):
    """A goal, the experiment that answers it, and its result after the settlement period."""
    deadline = (datetime.datetime.now(datetime.UTC).date() + datetime.timedelta(days=90)).isoformat()
    goal = trial.intelligence('goal.create', {'approve': True, 'goal': {
        'title': 'More revenue per visitor without more returns', 'channel': 'default', 'limits': {'refundRateMaxBps': 1000},
        'budget': {'totalMinor': 50000, 'stepMinor': 10000, 'currency': 'EUR'}, 'deadline': deadline, 'watchDays': 7}})['id']
    run = trial.intelligence('experiment.create', {'design': DESIGN, 'goalId': goal, 'approve': True})['id']
    trial.intelligence('experiment.start', {'id': run, 'revision': 1, 'approve': True})
    control, tested = trial.assigned(104, first=216)
    buyers = control[:len(control) // 5] + tested[:len(tested) * 11 // 20]
    with cashiers(trial.host):
        trial.paid(buyers)
        trial.refund(buyers[-2:])
    trial.later(run, 46)
    trial.intelligence('experiment.finish', {'id': run, 'revision': 2, 'approve': True})
    report = trial.report(run)
    assert report['outcome'] == {'result': 'improved', 'reason': 'proved'}, report
