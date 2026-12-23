"""Deterministic Stripe API fixture for the Stripe provider suite: recorded response shapes, idempotency replay, connected-account scoping; no network and no real keys."""
import itertools
import json
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def form(raw):
    """Stripe's bracketed form encoding as a flat dict (lists keep every value)."""
    out = {}
    for key, value in urllib.parse.parse_qsl(raw, keep_blank_values=True):
        if key.endswith('[]'):
            out.setdefault(key, []).append(value)
        else:
            out[key] = value
    return out


class State:
    """Every Stripe object the fixture knows, plus switches for failure behaviour."""

    def __init__(self):
        self.lock = threading.Lock()
        self.ids = itertools.count(1)
        self.accounts, self.intents, self.refunds, self.disputes, self.readers = {}, {}, {}, {}, {}
        # The places of each connected account where a card reader can stand.
        self.locations = {}
        self.replays, self.calls, self.behavior = {}, [], {}

    def new(self, prefix):
        return f'{prefix}_fixture{next(self.ids):04d}'


def charge(state, pi):
    if not pi.get('_charge'):
        pi['_charge'] = state.new('ch')
    multicapture = pi['capture_method'] == 'manual' and pi.get('_multicapture')
    received = pi['amount_received']
    return {
        'id': pi['_charge'], 'object': 'charge', 'created': pi['created'], 'disputed': any(d['payment_intent'] == pi['id'] for d in state.disputes.values()),
        'balance_transaction': {'id': 'txn_' + pi['_charge'], 'currency': pi['currency'], 'fee': 54 + pi.get('application_fee_amount', 0), 'net': received - 54 - pi.get('application_fee_amount', 0),
                                'fee_details': [{'type': 'stripe_fee', 'amount': 54}] + ([{'type': 'application_fee', 'amount': pi['application_fee_amount']}] if pi.get('application_fee_amount') else [])},
        'payment_method_details': {'card': {'multicapture': {'status': 'available' if multicapture else 'unavailable'}, 'incremental_authorization': {'status': 'unavailable'},
                                            'fingerprint': 'fp_' + pi['_charge']}},
        # Radar's outcome as Stripe test mode records it for an ordinary charge.
        'outcome': {'network_status': 'approved_by_network', 'reason': None, 'risk_level': 'normal', 'risk_score': 12, 'seller_message': 'Payment complete.', 'type': 'authorized'},
    }


def view(state, pi):
    public = {k: v for k, v in pi.items() if not k.startswith('_')}
    has_charge = pi['status'] in ('succeeded', 'requires_capture') or (pi['status'] == 'canceled' and pi.get('_charge'))
    public['latest_charge'] = charge(state, pi) if has_charge else None
    public['payment_method'] = {'id': pi['_pm'], 'object': 'payment_method', 'card': {'brand': 'visa', 'last4': '4242'}} if pi.get('_pm') else None
    return public


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        self.answer('GET')

    def do_POST(self):
        self.answer('POST')

    def do_DELETE(self):
        self.answer('DELETE')

    def reply(self, code, value):
        raw = json.dumps(value).encode()
        self.send_response(code)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def answer(self, method):
        state = self.server.state
        raw = self.rfile.read(int(self.headers.get('Content-Length', 0) or 0)).decode()
        split = urllib.parse.urlsplit(self.path)
        params = form(raw) if method == 'POST' else form(split.query)
        account = self.headers.get('Stripe-Account')
        key = self.headers.get('Idempotency-Key')
        with state.lock:
            state.calls.append({'method': method, 'path': split.path, 'params': params, 'account': account, 'key': key, 'auth': self.headers.get('Authorization', ''), 'version': self.headers.get('Stripe-Version')})
            replay = (account, key)
            swallow = state.behavior.pop('swallow:' + split.path, None)
            if swallow:
                # The request never reached Stripe: nothing happened and no key was seen.
                code, value = 500, {'error': {'type': 'api_error'}}
            elif key and replay in state.replays:
                code, value = state.replays[replay]
            else:
                code, value = route(state, method, split.path, params, account)
                if key and code < 500:
                    state.replays[replay] = (code, value)
            lose = state.behavior.pop('lose:' + split.path, None) if method == 'POST' else None
        if lose:
            # The effect happened but the reply is lost: the provider must reconcile with the same key.
            self.reply(500, {'error': {'type': 'api_error'}})
            return
        if code == 303:
            self.send_response(303)
            self.send_header('Location', value)
            self.send_header('Content-Length', '0')
            self.end_headers()
            return
        self.reply(code, value)


def owned(state, account, pi_id):
    pi = state.intents.get(pi_id)
    if not pi or pi['_account'] != account:
        return None
    return pi


def error(code, kind, stripe_code='', decline='', pi=None):
    e = {'type': kind, 'code': stripe_code, 'decline_code': decline, 'message': 'Fixture refusal'}
    if pi:
        e['payment_intent'] = {'id': pi['id']}
    return code, {'error': e}


def create_intent(state, p, account):
    pi = {'id': state.new('pi'), 'object': 'payment_intent', 'amount': int(p['amount']), 'amount_received': 0, 'amount_capturable': 0, 'currency': p['currency'],
          'status': 'requires_payment_method', 'capture_method': p.get('capture_method', 'automatic'), 'metadata': {k[9:-1]: v for k, v in p.items() if k.startswith('metadata[')},
          'customer': p.get('customer'), 'setup_future_usage': p.get('setup_future_usage'), 'automatic_payment_methods': {'enabled': p.get('automatic_payment_methods[enabled]') == 'true'},
          'payment_method_types': p.get('payment_method_types[]', ['card']), 'next_action': None, 'client_secret': None, 'created': int(time.time()), 'livemode': False,
          '_account': account, '_multicapture': p.get('payment_method_options[card][request_multicapture]') == 'if_available'}
    pi['client_secret'] = pi['id'] + '_secret_fixture'
    if p.get('application_fee_amount'):
        pi['application_fee_amount'] = int(p['application_fee_amount'])
    state.intents[pi['id']] = pi
    token = p.get('payment_method_data[shared_payment_granted_token]')
    if token and token.startswith('spt_declined'):
        pi['last_payment_error'] = {'type': 'card_error', 'code': 'card_declined', 'decline_code': 'generic_decline'}
        return error(402, 'card_error', 'card_declined', 'generic_decline', pi)
    if token or p.get('confirm') == 'true' and p.get('payment_method'):
        if p.get('off_session') == 'true' and state.behavior.pop('offsession_auth', None):
            return error(402, 'card_error', 'authentication_required', '', pi)
        settle(pi)
    if p.get('payment_method_data[type]') == 'customer_balance':
        pi['status'] = 'requires_action'
        pi['next_action'] = {'type': 'display_bank_transfer_instructions', 'display_bank_transfer_instructions': {'reference': 'FIXTURE' + pi['id'][-4:], 'hosted_instructions_url': 'https://payments.stripe.com/fixture', 'financial_addresses': [{'type': 'iban', 'iban': {'iban': 'DE89370400440532013000', 'bic': 'COBADEFFXXX', 'account_holder_name': 'Stripe Fixture Europe', 'country': 'DE'}}]}}
    return 200, None


def settle(pi):
    pi['_pm'] = pi.get('_pm') or 'pm_fixture_card'
    if pi['capture_method'] == 'manual':
        pi['status'] = 'requires_capture'
        pi['amount_capturable'] = pi['amount']
    else:
        pi['status'] = 'succeeded'
        pi['amount_received'] = pi['amount']
    pi['next_action'] = None


def intents(state, method, path, p, account):
    parts = path.split('/')
    if method == 'POST' and path == '/v1/payment_intents':
        code, value = create_intent(state, p, account)
        pi = list(state.intents.values())[-1]
        return (code, value) if code != 200 else (200, view(state, pi))
    if path == '/v1/payment_intents':
        found = [view(state, pi) for pi in reversed(state.intents.values()) if pi['_account'] == account
                 and int(p.get('created[gte]', 0)) <= pi['created'] <= int(p.get('created[lte]', time.time()))]
        after = next((n + 1 for n, pi in enumerate(found) if pi['id'] == p.get('starting_after')), 0)
        limit = min(int(p.get('limit', 10)), state.behavior.get('page', 100))
        return 200, {'object': 'list', 'data': found[after:after + limit], 'has_more': len(found) > after + limit}
    pi = owned(state, account, parts[3])
    if not pi:
        return error(404, 'invalid_request_error', 'resource_missing')
    action = parts[4] if len(parts) > 4 else None
    if action == 'confirm':
        token = p.get('confirmation_token', '')
        if token == 'ctoken_decline':
            return error(402, 'card_error', 'card_declined', 'insufficient_funds', pi)
        if token == 'ctoken_3ds':
            pi['status'], pi['next_action'] = 'requires_action', {'type': 'use_stripe_sdk'}
        elif token == 'ctoken_redirect':
            pi['status'], pi['next_action'] = 'requires_action', {'type': 'redirect_to_url', 'redirect_to_url': {'url': 'https://hooks.stripe.com/fixture/redirect/' + pi['id'], 'return_url': p.get('return_url')}}
        else:
            settle(pi)
    elif action == 'capture':
        if pi['status'] != 'requires_capture':
            return error(400, 'invalid_request_error', 'payment_intent_unexpected_state')
        amount = int(p.get('amount_to_capture', pi['amount_capturable']))
        if amount > pi['amount_capturable']:
            return error(400, 'invalid_request_error', 'amount_too_large')
        pi['amount_received'] += amount
        final = p.get('final_capture', 'true') == 'true' or not pi['_multicapture']
        pi['amount_capturable'] = 0 if final else pi['amount_capturable'] - amount
        if final or pi['amount_capturable'] == 0:
            pi['status'], pi['amount_capturable'] = 'succeeded', 0
    elif action == 'cancel':
        if pi['status'] in ('succeeded', 'processing'):
            return error(400, 'invalid_request_error', 'payment_intent_unexpected_state')
        if pi['status'] == 'requires_capture':
            pi['_charge'] = pi.get('_charge') or state.new('ch')
        pi['status'], pi['amount_capturable'] = 'canceled', 0
    elif action:
        return error(404, 'invalid_request_error', 'resource_missing')
    return 200, view(state, pi)


def refunds(state, method, path, p, account):
    if method == 'POST':
        pi = owned(state, account, p.get('payment_intent'))
        if not pi:
            return error(404, 'invalid_request_error', 'resource_missing')
        done = sum(r['amount'] for r in state.refunds.values() if r['payment_intent'] == pi['id'] and r['status'] != 'failed')
        amount = int(p['amount'])
        if done + amount > pi['amount_received']:
            return error(400, 'invalid_request_error', 'charge_already_refunded')
        r = {'id': state.new('re'), 'object': 'refund', 'payment_intent': pi['id'], 'amount': amount, 'currency': pi['currency'], 'status': state.behavior.pop('refund_status', 'succeeded'),
             'metadata': {k[9:-1]: v for k, v in p.items() if k.startswith('metadata[')}, 'created': int(time.time()), 'refund_application_fee': p.get('refund_application_fee'), '_account': account}
        state.refunds[r['id']] = r
        return 200, {k: v for k, v in r.items() if not k.startswith('_')}
    parts = path.split('/')
    if len(parts) > 3:
        r = state.refunds.get(parts[3])
        if not r or r['_account'] != account:
            return error(404, 'invalid_request_error', 'resource_missing')
        return 200, {k: v for k, v in r.items() if not k.startswith('_')}
    data = [{k: v for k, v in r.items() if not k.startswith('_')} for r in state.refunds.values() if r['payment_intent'] == p.get('payment_intent') and r['_account'] == account]
    return 200, {'object': 'list', 'data': data, 'has_more': False}


def disputes(state, method, path, p, account):
    parts = path.split('/')
    if len(parts) == 3:
        data = [d for d in state.disputes.values() if d['payment_intent'] == p.get('payment_intent') and d['_account'] == account]
        return 200, {'object': 'list', 'data': [{k: v for k, v in d.items() if not k.startswith('_')} for d in data], 'has_more': False}
    d = state.disputes.get(parts[3])
    if not d or d['_account'] != account:
        return error(404, 'invalid_request_error', 'resource_missing')
    if method == 'POST' and len(parts) > 4:
        d['status'] = 'lost'
    elif method == 'POST':
        d['evidence'] = {k: v for k, v in p.items() if k.startswith('evidence[')}
        if p.get('submit') == 'true':
            d['status'] = 'under_review'
    return 200, {k: v for k, v in d.items() if not k.startswith('_')}


def route(state, method, path, p, account):
    if path.startswith('/fixture/onboard/'):
        acct = state.accounts[path.rsplit('/', 1)[1]]
        acct.update(charges_enabled=True, details_submitted=True, payouts_enabled=True)
        acct['requirements']['currently_due'] = []
        return 200, {'onboarded': acct['id']}
    if path == '/v1/accounts' and method == 'POST':
        a = {'id': state.new('acct'), 'object': 'account', 'type': p.get('type'), 'country': p.get('country', 'DE'), 'default_currency': 'eur', 'charges_enabled': False, 'payouts_enabled': False, 'details_submitted': False,
             'capabilities': {'card_payments': 'active', 'transfers': 'active', 'sepa_debit_payments': 'active', 'ideal_payments': 'active', 'klarna_payments': 'pending', 'bank_transfer_payments': 'active', 'link_payments': 'active'},
             'requirements': {'currently_due': ['external_account'], 'past_due': [], 'eventually_due': [], 'disabled_reason': None}, 'metadata': {k[9:-1]: v for k, v in p.items() if k.startswith('metadata[')}, 'email': 'private-owner@example.test'}
        state.accounts[a['id']] = a
        return 200, a
    if path.startswith('/v1/accounts/') and method == 'GET':
        a = state.accounts.get(path.rsplit('/', 1)[1])
        return (200, a) if a else error(404, 'invalid_request_error', 'resource_missing')
    if path == '/v1/account_links':
        return 200, {'object': 'account_link', 'url': state.base + '/fixture/onboard/' + p['account'], 'expires_at': int(time.time()) + 300}
    if path == '/oauth/token':
        return 200, {'stripe_user_id': state.behavior.get('oauth_account', 'acct_fixture_oauth'), 'livemode': False, 'scope': 'read_write'}
    if path == '/oauth/deauthorize':
        return 200, {'stripe_user_id': p.get('stripe_user_id')}
    if path in ('/v1/payment_method_domains', '/v1/customers'):
        return 200, {'id': state.new('pmd' if 'domains' in path else 'cus'), 'object': 'customer'}
    if path.startswith('/v1/payment_intents'):
        return intents(state, method, path, p, account)
    if path.startswith('/v1/refunds'):
        return refunds(state, method, path, p, account)
    if path.startswith('/v1/disputes'):
        return disputes(state, method, path, p, account)
    if path.startswith('/v1/payment_methods/'):
        return 200, {'id': path.split('/')[3], 'object': 'payment_method', 'customer': None}
    if path == '/v1/balance':
        return 200, {'object': 'balance', 'available': [{'amount': 120000, 'currency': 'eur'}], 'pending': [{'amount': 3400, 'currency': 'eur'}]}
    if path == '/v1/payouts':
        return 200, {'object': 'list', 'data': [{'id': 'po_fixture1', 'object': 'payout', 'amount': 118104, 'currency': 'eur', 'status': 'paid', 'created': 1764410400, 'arrival_date': 1764547200, 'method': 'standard', 'automatic': True}], 'has_more': False}
    if path.startswith('/v1/payouts/'):
        return 200, {'id': 'po_fixture1', 'object': 'payout', 'amount': 118104, 'currency': 'eur', 'status': 'paid', 'created': 1764410400, 'arrival_date': 1764547200, 'method': 'standard', 'automatic': True}
    if path == '/v1/balance_transactions':
        pi = next(iter(state.intents.values()), None)
        source = {'id': 'ch_fixture_source', 'object': 'charge', 'payment_intent': pi['id'] if pi else None}
        return 200, {'object': 'list', 'data': [{'id': 'txn_fixture1', 'type': 'charge', 'amount': 1999, 'fee': 104, 'net': 1895, 'currency': 'eur', 'created': 1764410400, 'source': source, 'fee_details': [{'type': 'stripe_fee', 'amount': 54}, {'type': 'application_fee', 'amount': 50}]}], 'has_more': False}
    if path == '/v1/terminal/locations':
        places = state.locations.get(account, [])[:int(p.get('limit', 10))]
        return 200, {'object': 'list', 'data': [{'id': place, 'object': 'terminal.location'} for place in places], 'has_more': False}
    if path == '/v1/terminal/readers' and method == 'POST':
        r = {'id': state.new('tmr'), 'object': 'terminal.reader', 'label': p.get('label'), 'device_type': 'bbpos_wisepos_e', 'status': 'online', 'serial_number': 'WSC-FIXTURE', 'location': p.get('location'), '_account': account}
        state.readers[r['id']] = r
        return 200, {k: v for k, v in r.items() if not k.startswith('_')}
    if path == '/v1/terminal/readers':
        return 200, {'object': 'list', 'data': [{k: v for k, v in r.items() if not k.startswith('_')} for r in state.readers.values() if r['_account'] == account]}
    if path.startswith('/v1/terminal/readers/') and method == 'DELETE':
        state.readers.pop(path.rsplit('/', 1)[1], None)
        return 200, {'deleted': True}
    if path == '/v1/terminal/connection_tokens':
        return 200, {'object': 'terminal.connection_token', 'secret': 'pst_test_fixture'}
    if path.startswith('/v1/terminal/readers/'):
        pi = owned(state, account, p.get('payment_intent'))
        if path.endswith('/process_payment_intent') and (not pi or pi['payment_method_types'] != ['card_present'] or pi['status'] != 'requires_payment_method'):
            return error(400, 'invalid_request_error', 'payment_intent_unexpected_state')
        return 200, {'object': 'terminal.reader', 'id': path.split('/')[4], 'action': {'status': 'in_progress'}}
    return error(404, 'invalid_request_error', 'unknown_fixture_route')


def start():
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.state = State()
    server.state.base = f'http://127.0.0.1:{server.server_address[1]}'
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server


def dispute(state, pi_id, status='needs_response'):
    pi = state.intents[pi_id]
    d = {'id': state.new('dp'), 'object': 'dispute', 'payment_intent': pi_id, 'amount': pi['amount_received'], 'currency': pi['currency'], 'status': status, 'reason': 'fraudulent', 'created': int(time.time()),
         'evidence_details': {'due_by': int(time.time()) + 7 * 86400}, 'balance_transactions': [{'amount': -pi['amount_received'], 'fee': 1500, 'currency': pi['currency']}], '_account': pi['_account']}
    state.disputes[d['id']] = d
    return d
