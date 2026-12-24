"""The payment provider two installations talk to: it remembers what it was asked by which key, performs each request once and can lose its answer.

It serves the private service contract of a payment app and takes the payout events of the shop, so a charge or a payout that both installations ask for is seen here.
"""
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from testing.app_approval import pin
from testing.runtime import ROOT

TOKEN = 'synthetic-private-provider-credential-123'
APPROVAL = 'https://provider.example.test'
NAMES = {language: 'Payout desk' for language in ('en', 'de', 'es', 'fr')}
DESK = {'id': 'payout_desk', 'version': '1.0.0', 'coreApi': '1', 'runtime': 'service', 'name': NAMES, 'permissions': ['service.call', 'events:payout.released'],
        'entities': [], 'slots': [], 'actions': [], 'events': ['payout.released']}


def payment_app():
    """The bundled example provider as an app that authorizes first, takes several captures and charges a saved method again."""
    app = json.loads((ROOT / 'extensions/apps/payment-provider/manifest.json').read_text())
    method = app['paymentProvider']['methods'][0]
    method['intent'] = 'authorize'
    method['capabilities'] += ['multi_capture', 'vault', 'recurring']
    return app


class Provider:
    def __init__(self):
        self.lock = threading.Lock()
        # `lost` names the answers that never arrive: `('payout', host)` or `(host, payment)`.
        self.calls, self.approved, self.lost = [], set(), set()
        self.captures, self.payouts = {}, {}
        provider = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                assert self.headers['Authorization'] == 'Bearer ' + TOKEN
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                assert self.headers['x-tenant'] == body['tenant']
                host, _, path = self.path[1:].partition('/')
                with provider.lock:
                    answer = provider.payout(host, body) if path.startswith('events') else provider.payment(host, path, body)
                if answer is None:
                    # The provider has done its work and the answer never arrives.
                    self.close_connection = True
                    self.connection.close()
                    return
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(answer).encode())

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def close(self):
        self.server.shutdown()

    def settings(self, host):
        """What the operator of `host` configures to reach this provider."""
        at = f'http://127.0.0.1:{self.server.server_address[1]}/{host}'
        service = {'url': at, 'token': TOKEN, 'environment': 'contract-fixture', 'approvalOrigins': [APPROVAL]}
        return {'PAYMENT_SERVICES': json.dumps({'example_payments': {'1.0.0': service}}),
                'APP_SERVICES': json.dumps(pin({DESK['id']: {'url': at + '/events', 'token': TOKEN}}, DESK['id'], DESK))}

    def payout(self, host, body):
        key = body['idempotencyKey']
        self.calls.append((host, 'payout', key))
        # The key names the share; the event names its order.
        self.payouts.setdefault(key, {'host': host, 'asked': []})['asked'].append(host)
        return None if ('payout', host) in self.lost else {'ok': True}

    def payment(self, host, path, body):
        operation = body['operation']
        self.calls.append((host, operation, body.get('attemptId')))
        if path == 'v1/onboarding':
            return {**{k: body[k] for k in ('apiVersion', 'provider', 'adapterVersion', 'tenant', 'channel', 'environment')},
                    'accountRef': 'merchant-' + body['tenant'], 'ready': operation != 'disconnect', 'status': {'payoutsEnabled': True},
                    'methods': ['wallet'], 'capabilities': ['capture', 'authorize', 'void', 'refund', 'vault', 'recurring']}
        attempt = body['attemptId']
        answer = {**{k: body[k] for k in ('apiVersion', 'provider', 'adapterVersion', 'tenant', 'attemptId', 'orderId', 'environment', 'accountRef',
                                          'amountMinor', 'currency')},
                  'reference': body.get('reference') or 'REF-' + attempt, 'status': 'ready', 'approvalUrl': APPROVAL + '/pay', 'confirmed': True}
        if operation == 'authorize' or operation == 'reconcile' and attempt in self.approved:
            answer['status'] = 'approved' if operation == 'reconcile' else 'authorized'
        if operation == 'cancel':
            answer['status'] = 'cancelled'
        if operation == 'authorize':
            answer.update(authorizationId='AUTH-' + attempt, authorizedAmountMinor=body['amountMinor'])
        if operation == 'capture':
            asked = body['input']
            key = body['requestKey']
            made = self.captures.setdefault(attempt, {})
            if key not in made:
                made[key] = {'id': f'CAP-{len(made) + 1}-{attempt}', 'amountMinor': asked.get('amountMinor') or body['amountMinor'],
                             'currency': body['currency'], 'requestKey': key, 'host': host, 'final': asked.get('finalCapture', True)}
        if (host, attempt) in self.lost:
            return None
        made = self.captures.get(attempt)
        if made and operation in ('capture', 'reconcile'):
            taken = sum(one['amountMinor'] for one in made.values())
            closed = taken == body['amountMinor'] or any(one['final'] for one in made.values())
            answer.update(status='captured' if closed else 'partially_captured', settledAmountMinor=taken, captureClosed=closed,
                          captures=[{k: one[k] for k in ('id', 'amountMinor', 'currency', 'requestKey')} for one in made.values()],
                          authorizationId='AUTH-' + attempt, authorizedAmountMinor=body['amountMinor'])
            funding = body.get('funding') or {}
            if closed and funding.get('save'):
                answer['vault'] = {'reference': 'vault-' + attempt, 'customerId': funding['customerId'], 'consentId': funding['consentId'], 'brand': 'Visa', 'last4': '4242'}
            if operation == 'capture':
                answer['captureId'] = made[body['requestKey']]['id']
        return answer

    def asked(self, host, operation=None):
        return [call for call in self.calls if call[0] == host and operation in (None, call[1])]
