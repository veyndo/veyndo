"""Neutral contract-fixture payment provider for the merchant payment contracts (disputes, payouts, off-session
charges, card terminals): a local private service that answers exactly the documented provider RPC shapes.

It never calls a PSP. Tests steer it through `Fixture.behavior` and read every request it received from
`Fixture.calls`. The shapes follow docs/payment-provider-api.md and the q-merchant contract notes."""
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

IDENTITY = ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'environment', 'accountRef']
EXECUTE = IDENTITY + ['attemptId', 'orderId', 'amountMinor', 'currency']


class Fixture:
    """One running fixture service with its credential, recorded calls and steerable behaviour."""

    def __init__(self, secret):
        self.secret = secret
        self.calls = []
        # attemptId -> provider state the next reconcile reports ('ready', 'approved', ...)
        self.reference = {}
        # attemptId -> list of dispute records the provider reports
        self.disputes = {}
        # off-session create outcome: 'capture' | 'sca' | 'decline'
        self.off_session = 'capture'
        # attemptId -> reader the card was presented on (terminal_collect)
        self.collected = {}
        self.readers = {}
        self.payout_transactions = []
        self.bad_payout = False
        self.evidence = []
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                assert self.headers['Authorization'] == 'Bearer ' + fixture.secret
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                assert self.headers['x-tenant'] == body['tenant']
                fixture.calls.append({'path': self.path, **body})
                status, answer = fixture.answer(self.path, body)
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(answer).encode())

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    @property
    def url(self):
        return f'http://127.0.0.1:{self.server.server_address[1]}'

    def stop(self):
        self.server.shutdown()

    def answer(self, path, b):
        if path == '/v1/onboarding':
            return 200, {**{k: b[k] for k in ['apiVersion', 'provider', 'adapterVersion', 'tenant', 'channel', 'environment']},
                         'accountRef': 'acct-' + b['tenant'] + '-' + b['channel'], 'ready': b['operation'] != 'disconnect',
                         'status': 'ready', 'methods': ['card', 'reader']}
        if path == '/v1/payments/account':
            return self.account(b)
        if path == '/v1/terminal':
            return self.terminal(b)
        return self.execute(b)

    def account(self, b):
        v = {k: b[k] for k in IDENTITY}
        op = b['operation']
        if op == 'balances':
            v['balances'] = [{'currency': 'EUR', 'currencyScale': 2, 'availableMinor': 120000, 'pendingMinor': 3400, 'reservedMinor': 0},
                             {'currency': 'JPY', 'currencyScale': 0, 'availableMinor': -500, 'pendingMinor': 0}]
        elif op == 'payouts':
            v['payouts'] = [self.payout('po_1', 'paid'), self.payout('po_2', 'in_transit')]
            v['nextCursor'] = None
        elif op == 'payout':
            payout = self.payout(b['input']['payoutId'], 'paid')
            rows = list(self.payout_transactions)
            if self.bad_payout and rows:
                rows[0] = {**rows[0], 'netMinor': rows[0]['netMinor'] + 1}
            v.update(payout=payout, transactions=rows, nextCursor=None)
        else:
            return 400, {'error': 'unknown operation'}
        return 200, v

    def payout(self, id, status):
        net = sum(t['netMinor'] for t in self.payout_transactions) or 9420
        return {'id': id, 'amountMinor': net, 'currency': 'EUR', 'currencyScale': 2, 'status': status,
                'createdAt': '2026-11-28T00:00:00Z', 'arrivalDate': '2026-11-30', 'method': 'standard', 'automatic': True}

    def terminal(self, b):
        v = {k: b[k] for k in IDENTITY}
        op = b['operation']
        if op == 'register_reader':
            reader = {'id': 'tmr_' + b['input']['registrationCode'], 'label': b['input']['label'], 'deviceType': 'fixture_reader',
                      'status': 'online', 'serialNumber': 'SN-' + b['input']['registrationCode']}
            self.readers[reader['id']] = reader
            v['reader'] = reader
        elif op == 'list_readers':
            v['readers'] = list(self.readers.values())
        elif op == 'remove_reader':
            self.readers.pop(b['input']['readerId'], None)
            v.update(removed=True, readerId=b['input']['readerId'])
        else:
            return 400, {'error': 'unknown operation'}
        return 200, v

    def execute(self, b):
        v = {k: b[k] for k in EXECUTE}
        attempt = b['attemptId']
        v.update(reference=b.get('reference') or 'REF-' + attempt, status='ready', confirmed=True)
        op = b['operation']
        funding = b.get('funding') or {}
        if op == 'create' and funding.get('offSession'):
            if self.off_session == 'sca':
                v.update(status='ready', authenticationRequired=True, approvalUrl='https://provider.example.test/authenticate')
            elif self.off_session == 'decline':
                v.update(status='failed', declineCode='insufficient_funds', retryable=True)
            else:
                v.update(status='captured', captureId='CAP-' + attempt, settledAmountMinor=b['amountMinor'])
        elif op == 'create' and (b.get('context') or {}).get('checkout') == 'terminal':
            v.update(status='pending')
        elif op == 'create':
            v.update(approvalUrl='https://provider.example.test/pay')
        elif op == 'terminal_collect':
            self.collected[attempt] = b['input']['readerId']
            v.update(status='pending', terminal={'readerId': b['input']['readerId'], 'action': 'collecting'})
        elif op == 'terminal_cancel':
            self.collected.pop(attempt, None)
            v.update(status='pending')
        elif op == 'reconcile':
            state = self.reference.get(attempt, 'ready')
            if attempt in self.collected:
                state = 'approved'
            v.update(status=state)
            if attempt in self.disputes:
                v['disputes'] = self.disputes[attempt]
        elif op == 'capture':
            v.update(status='captured', captureId='CAP-' + attempt, settledAmountMinor=b['amountMinor'])
            if attempt in self.collected:
                v['cardPresent'] = {'brand': 'visa', 'last4': '4242', 'entryMode': 'contactless'}
        elif op == 'refund':
            v.update(status='refunded', refund={'id': 'REFUND-' + b['requestKey'], 'amountMinor': b['input']['amountMinor'], 'currency': b['currency']})
        elif op in ('cancel', 'void'):
            v.update(status='cancelled')
        elif op == 'dispute_sync':
            v['disputes'] = self.disputes.get(attempt, [])
        elif op == 'dispute_evidence':
            self.evidence.append(b['input'])
            current = next(d for d in self.disputes[attempt] if d['id'] == b['input']['disputeId'])
            current.update(status='under_review', evidenceSubmittedAt='2026-11-29T12:00:00Z')
            current.pop('evidenceDueBy', None)
            v['dispute'] = dict(current)
        elif op == 'dispute_accept':
            current = next(d for d in self.disputes[attempt] if d['id'] == b['input']['disputeId'])
            current.update(status='lost')
            v['dispute'] = dict(current)
        if op in ('capture', 'reconcile') and v.get('status') in ('captured', 'approved') and funding.get('save'):
            if v['status'] == 'captured':
                v['vault'] = {'reference': 'vault-' + attempt, 'customerId': funding['customerId'], 'consentId': funding['consentId'],
                              'brand': 'Visa', 'last4': '4242'}
        return 200, v

    def dispute(self, attempt, amount, status='needs_response', withdrawn=None, reinstated=0, id='dp_1'):
        """Sets (or replaces) the dispute the provider reports for an attempt."""
        record = {'id': id, 'status': status, 'reason': 'product_not_received', 'amountMinor': amount, 'currency': 'EUR',
                  'fundsWithdrawnMinor': amount if withdrawn is None else withdrawn, 'fundsReinstatedMinor': reinstated,
                  'evidenceDueBy': '2026-12-12T23:59:59Z', 'createdAt': '2026-11-29T10:00:00Z', 'networkReasonCode': '13.1',
                  'fees': [{'category': 'provider', 'amountMinor': 1500, 'currency': 'EUR'}]}
        if status in ('won', 'lost', 'under_review'):
            record.pop('evidenceDueBy')
        others = [d for d in self.disputes.get(attempt, []) if d['id'] != id]
        self.disputes[attempt] = others + [record]
        return record
