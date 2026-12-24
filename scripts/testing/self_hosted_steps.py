"""What the owner of a self-hosted installation does first, over HTTP: a shop, a rental offer, an order on invoice, an app secret and a generated page. Used against built binaries and against the packaged images."""
import hashlib
import hmac
import json
import secrets
import subprocess
import time
import urllib.error
import urllib.request
import uuid
from concurrent.futures import ThreadPoolExecutor

from testing import app_approval
from testing.runtime import ROOT

ADDRESS = {'name': 'Rita Rental', 'firstName': 'Rita', 'lastName': 'Rental', 'street': 'Hauptstraße 1', 'postalCode': '10115',
           'city': 'Berlin', 'country': 'DE'}
PASSWORD = 'Synthetic-owner-{}-2026!'
#: A page may go live only after the verifier measured it; an ordinary build with three screen sizes takes well under a minute.
MEASURE_SECONDS = 300


class Installation:
    """One running installation. `call` states the expected status, so every step fails with the server's own answer."""

    def __init__(self, base, digest=app_approval.digest):
        self.base, self.digest = base.rstrip('/'), digest

    def request(self, path, body=None, headers=None, method=None, raw=None):
        data = raw if raw is not None else None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data=data, method=method or ('GET' if data is None else 'POST'),
                                         headers={'Content-Type': 'application/json', **(headers or {})})
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                return response.status, json.load(response)
        except urllib.error.HTTPError as error:
            text = error.read().decode('utf-8', 'replace')
            try:
                return error.code, json.loads(text)
            except json.JSONDecodeError:
                return error.code, {'raw': text}

    def call(self, path, body=None, headers=None, method=None, expected=200, raw=None):
        status, answer = self.request(path, body, headers, method, raw)
        assert status == expected, (method or 'request', path, status, expected, answer)
        return answer

    def create_shop(self, shop, email=None, password=None):
        email = email or f'{shop}@example.test'
        password = password or PASSWORD.format(secrets.token_hex(4))
        session = self.call('/api/auth/register', {'name': 'Owner', 'email': email, 'password': password,
                                                   'workspaceId': shop, 'workspaceName': f'Shop {shop}'})
        assert session['workspace'] == shop, session
        return {'id': shop, 'email': email, 'password': password, 'token': session['token'],
                'headers': {'Authorization': 'Bearer ' + session['token'], 'x-tenant': shop}}

    def rental_product(self, shop):
        """The product that carries the rental price: 119 EUR a day with 19 % tax."""
        product = str(uuid.uuid4())
        self.call('/api/merchant/products', {
            'id': product, 'revision': 0,
            'catalog': {'active': True, 'parentId': None, 'productNumber': 'RENT-' + product[:8], 'options': {}, 'categoryIds': []},
            'commerce': {'price': 119.0, 'taxRate': 19, 'stock': 10, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                         'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
            'extra': {}, 'translations': {'en': {'name': 'Excavator, one day', 'description': 'Rental price per day'},
                                          'de': {'name': 'Bagger, ein Tag', 'description': 'Mietpreis je Tag'}}}, shop['headers'])
        return product

    def rental_offer(self, shop, model='excavator-rental', pool='excavators'):
        """Publishes a rental offer the way Studio does: a reviewed composition with its price product and its pool."""
        merchant, product = shop['headers'], self.rental_product(shop)
        self.call('/api/merchant/commerce/capacity/pools', {'resourceKey': pool, 'totalCapacity': 2, 'unit': 'device'}, merchant)
        body = {'rootId': model, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': [
            {'id': 'rental', 'version': '1.0.0', 'products': {'asset-loan': product},
             'resources': [{'lineId': 'asset-loan', 'resourceKey': pool}]}]}
        preview = self.call('/api/merchant/commerce/models/compile', {**body, 'previewOnly': True}, merchant)
        published = self.call('/api/merchant/commerce/models/compile', {**body, 'reviewedDigest': preview['reviewedDigest']}, merchant)
        settings = self.call('/api/merchant/commerce', headers=merchant)
        settings['data']['activeBusinessModels'] = [{'id': model, 'version': '1.0.0'}]
        # A shop decides itself who may pay on invoice; here every customer may.
        next(method for method in settings['data']['payments'] if method['id'] == 'invoice')['businessOnly'] = False
        self.call('/api/merchant/commerce', {'data': settings['data'], 'revision': settings['revision']}, merchant, 'PUT')
        shown = {entry['id']: entry for entry in self.call('/store-api/commerce/models', headers={'x-tenant': shop['id']})['models']}
        assert shown[model]['offerPlan']['lines'][0]['commitment'] == 'loan_and_return', shown.get(model)
        return {'model': model, 'pool': pool, 'product': product, 'lineId': shown[model]['offerPlan']['lines'][0]['lineId'],
                'digest': published['digest']}

    def rent_on_invoice(self, shop, offer, buyer='rita.rental@example.test'):
        """A guest reserves one day and orders on invoice; returns the order as the merchant reads it."""
        public = {'x-tenant': shop['id']}
        cart = self.call('/store-api/checkout/cart', {}, public)
        guest = {**public, 'sw-context-token': cart['token']}
        policy = self.call('/store-api/legal', headers=guest)
        self.call('/store-api/privacy/consent', {'policyVersion': policy['policyVersion'], 'choices': {'analytics': False}}, guest, 'PUT')
        start = (int(time.time()) // 86400 + 30) * 86400
        held = self.call('/store-api/commerce/capacity/reserve', {'resourceKey': offer['pool'], 'startsAt': start, 'endsAt': start + 86400,
                                                                  'quantity': 1}, guest)
        item = {'referencedId': offer['product'], 'quantity': 1, 'offer': {
            'lineId': offer['lineId'], 'offerId': f"offer:{offer['model']}@1.0.0", 'offerVersion': 1,
            'subject': {'tenant': shop['id'], 'source': 'inventory', 'resourceType': 'window', 'id': 'alloc:' + held['id'], 'version': '1'},
            'commitment': {'kind': 'loan_and_return'}, 'charge': {'kind': 'once'},
            'term': {'startEpochSecs': start, 'endEpochSecs': start + 86400}}}
        cart = self.call('/store-api/checkout/cart/line-item', {'items': [item]}, guest)
        choice = {**cart['checkout'], 'paymentMethodId': 'invoice', 'customerEmail': buyer, 'address': ADDRESS, 'billingAddress': ADDRESS}
        cart = self.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': choice}, guest, 'PUT')
        total = round(cart['price']['totalPrice'] * 100)
        order = self.call('/store-api/checkout/order', {}, {
            **guest, 'Idempotency-Key': uuid.uuid4().hex, 'x-commerce-cart-revision': str(cart['revision']),
            'x-commerce-total-minor': str(total), 'x-commerce-currency': 'EUR'})
        return self.check_order(shop, order['id'], offer, total)

    def check_order(self, shop, order, offer, total):
        """The merchant sees the order with its payment method, the lent device and the agreement of the published offer."""
        read = self.call(f'/api/merchant/orders/{order}', headers=shop['headers'])
        assert 'invoice' in json.dumps(read.get('payment') or read.get('data', {}).get('payment') or read), read
        projection = self.call(f'/api/merchant/orders/{order}/projection', headers=shop['headers'])
        assert projection['agreement']['modelLockId'] == f"{offer['model']}@1.0.0", projection['agreement']
        pool = self.call(f"/api/merchant/commerce/capacity/{offer['pool']}", headers=shop['headers'])
        assert len(pool['allocations']) == 1, pool
        return {'id': order, 'totalMinor': total, 'read': read}

    def app_secret(self, shop):
        """Stores the signing secret of an app; the server never returns it and accepts only messages signed with it."""
        manifest = json.loads((ROOT / 'extensions/apps/assistant-examples/webhook.json').read_text())
        app, secret, merchant = manifest['id'], 'synthetic-signing-' + secrets.token_hex(24), shop['headers']
        self.call('/api/apps', {'manifest': manifest, 'approve': True, 'digest': self.digest(manifest),
                                'permissions': sorted(manifest['permissions'])}, merchant)
        state = self.call(f'/api/apps/{app}/secrets', headers=merchant)
        assert state['encryptionReady'] and state['kinds'] == ['webhook'], state
        self.call(f'/api/apps/{app}/secrets/webhook', {'digest': state['digest'], 'approve': True, 'revision': 0, 'secret': secret},
                  merchant, 'PUT')
        after = self.call(f'/api/apps/{app}/secrets', headers=merchant)
        assert [row['revision'] for row in after['secrets']] == [1] and secret not in json.dumps(after), after
        self.signed_message(shop, app, secret, 200)
        self.signed_message(shop, app, 'another-' + secret, 401)
        return {'app': app, 'secret': secret}

    def signed_message(self, shop, app, secret, expected):
        raw, stamp, key = b'{"payload":{"reference":"self-hosted"}}', str(int(time.time())), uuid.uuid4().hex
        text = '\n'.join([shop['id'], app, 'incoming', stamp, key, hashlib.sha256(raw).hexdigest()])
        signature = hmac.new(secret.encode(), text.encode(), hashlib.sha256).hexdigest()
        self.call(f"/webhooks/apps/{shop['id']}/{app}/incoming", raw=raw, expected=expected,
                  headers={'x-app-timestamp': stamp, 'x-app-event-id': key, 'x-app-signature': signature})

    def checkout_rule(self, shop):
        """Compiles a checkout rule of App Studio with the tools of this installation; what cannot run is refused with its reason."""
        path, merchant = '/api/developer/hooks/build', shop['headers']
        source = (ROOT / 'fixtures/app-hooks/language.ts').read_text()
        built = self.call(path, {'language': 'typescript', 'source': source}, merchant)
        assert built['state'] == 'done' and built['component'].startswith('(component') and built['problem'] is None, built
        refused = self.call(path, {'language': 'typescript', 'source': source + '\nconst day = Date.now();\n'}, merchant)
        assert refused['component'] is None and refused['problem']['author'] and 'Date' in refused['problem']['detail'], refused
        return built

    def allow_quotes(self, shop, offer):
        """States the price a generated page quotes and lets its builder request one. Both have an API and no Studio screen yet."""
        self.call('/api/merchant/commerce/eis/setup', {
            'principals': [{'id': '@self', 'partyRef': '@self', 'displayKind': 'operator', 'active': True}],
            'mandates': [{'id': 'page-builder', 'principalId': '@self', 'role': 'merchant', 'active': True,
                          'allowedActions': ['discover_offers', 'request_quote', 'commit_agreement']}],
            'offers': [{'id': f"offer:{offer['model']}-day", 'modelLockId': f"{offer['model']}@1.0.0", 'offerVersion': 1, 'active': True,
                        'parameters': {'unitMinor': 10000, 'taxBps': 1900, 'currency': 'EUR'}}]}, shop['headers'])

    def build_page(self, shop, offer, direction='editorial'):
        """Generates a page for the offer. It is stored, but it may not go live before the verifier measured it."""
        built = self.call('/api/merchant/commerce/glass/runs', {'role': 'builder', 'surface': 'storefront', 'directionId': direction,
                                                                'modelLockId': f"{offer['model']}@1.0.0"}, shop['headers'])
        assert built['promotion'] == {'allowed': False, 'reason': 'auditMissing'}, built['promotion']
        return {'run': built['run']['id'], 'digest': built['artifact']['digest']}

    def page_state(self, shop, page):
        return self.call(f"/api/merchant/commerce/glass/runs/{page['run']}", headers=shop['headers'])

    def promote(self, shop, page, expected=200):
        live = self.call('/api/merchant/commerce/glass/active?surface=storefront', headers=shop['headers']).get('deployment') or {}
        return self.call('/api/merchant/commerce/glass/promote', {
            'role': 'operator', 'surface': 'storefront', 'expectedActiveDigest': live.get('activeDigest'),
            'candidateDigest': page['digest']}, shop['headers'], expected=expected)

    def measured(self, shop, page, seconds=MEASURE_SECONDS):
        """Waits for the verifier's signed result; a failed measurement is reported with its reason."""
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            state = self.page_state(shop, page)
            if state['promotion']['allowed']:
                return state
            assert state['run']['state'] in ('queued', 'running', 'verified'), state['run']
            time.sleep(1)
        raise AssertionError(('The page was not measured in time', state['run'], state.get('verifier')))

    def publish_page(self, shop, offer):
        self.allow_quotes(shop, offer)
        page = self.build_page(shop, offer)
        # More refusals at once than the server has database connections: each one still gets its answer.
        with ThreadPoolExecutor(12) as together:
            list(together.map(lambda _: self.promote(shop, page, 409), range(12)))
        self.measured(shop, page)
        self.promote(shop, page)
        return self.live_page(shop, page)

    def shown_page(self, shop):
        """What a visitor gets: the digest of the live page and the address of its frame."""
        live = self.call('/store-api/commerce/glass/active?surface=storefront', headers={'x-tenant': shop['id']})
        return (live.get('deployment') or live).get('activeDigest'), live.get('frameUrl')

    def live_page(self, shop, page):
        """Every visitor gets exactly the measured page."""
        digest, frame = self.shown_page(shop)
        assert digest == page['digest'], (digest, page)
        with urllib.request.urlopen(self.base + frame, timeout=30) as response:
            text = response.read().decode()
        assert response.status == 200 and '<html' in text.lower(), text[:300]
        return page

    def without_verifier(self, shop, offer, direction, stop, start, database):
        """A new version waits while the verifier or its builder is stopped, the server says why, and the live page stays. `database` is a psql command."""
        stop()
        before = self.shown_page(shop)
        waiting = self.build_page(shop, offer, direction)
        refused = self.promote(shop, waiting, 409)
        assert 'browser audit' in json.dumps(refused), refused
        # The server reports a silent verifier after two minutes; the stored time is moved instead of waiting for them.
        subprocess.run(database, input="SELECT set_config('rac.system','on',false); UPDATE glass_build_runs SET updated_at=updated_at-interval '1 hour' "
                       f"WHERE id='{waiting['run']}';", text=True, check=True, stdout=subprocess.DEVNULL)
        state = self.page_state(shop, waiting)
        assert state['verifier']['configured'] and state['verifier']['unansweredSince'], state['verifier']
        refused = self.promote(shop, waiting, 409)
        assert 'start the page verifier' in json.dumps(refused), refused
        assert self.shown_page(shop) == before
        start()
        self.measured(shop, waiting)
        self.promote(shop, waiting)
        return self.live_page(shop, waiting)
