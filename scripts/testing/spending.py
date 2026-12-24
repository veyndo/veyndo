"""People who spend within limits, over HTTP: customers who link a personal agent, the agent as an MCP client, and employees who buy for a purchasing unit.

The same shoppers serve `spending_limits`, which asks what the limits do, and `shop_move`, which asks whether they arrive.
"""
import base64
import hashlib
import json
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

CLIENT = 'https://agent.example.test/spending'
REDIRECT = 'https://agent.example.test/spending/callback'
PASSWORD = 'Synthetic-spending-password-2026!'
ADDRESS = {'firstName': 'Grace', 'lastName': 'Hopper', 'name': 'Grace Hopper', 'street': 'Limitweg 1', 'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
SCOPES = ['cart', 'purchase']
OPEN = {'approvalMode': 'over_limit', 'period': 'month', 'orderLimitMinor': None, 'periodLimitMinor': None, 'currency': 'EUR'}


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b'=').decode()


class Desk:
    """The merchant's side of one shop: the registered agent, the companies and the orders."""

    def __init__(self, base, owner, private=False):
        self.base, self.owner, self.id = base, owner, owner['x-tenant']
        # The storefront of a private sandbox answers only the people of its shop.
        self.public = dict(owner) if private else {'x-tenant': self.id}

    def send(self, path, body=None, headers=None, method=None, form=False):
        """`(status, headers, JSON)` of one request that follows no redirect."""
        raw = None if body is None else (urllib.parse.urlencode(body) if form else json.dumps(body)).encode()
        kind = 'application/x-www-form-urlencoded' if form else 'application/json'
        request = urllib.request.Request(self.base + path, data=raw, headers={'Content-Type': kind, **(headers or {})}, method=method or ('GET' if body is None else 'POST'))
        try:
            answer = urllib.request.build_opener(NoRedirect).open(request, timeout=60)
        except urllib.error.HTTPError as error:
            answer = error
        text = answer.read()
        try:
            return answer.status, answer.headers, json.loads(text) if text else {}
        except json.JSONDecodeError:
            return answer.status, answer.headers, {'text': text.decode(errors='replace')}

    def call(self, path, body=None, headers=None, expected=200, method=None, form=False):
        status, found, answer = self.send(path, body, headers or self.owner, method, form)
        assert status == expected, (path, status, expected, str(answer)[:800])
        return found if expected == 303 else answer

    def register_agent(self):
        """Switches account linking on and registers the agent whose links the shoppers accept."""
        linking = self.call('/api/personal-agents')['linking']
        if not linking['enabled']:
            self.call('/api/personal-agents/settings', {'enabled': True, 'revision': linking['revision']}, method='PUT')
        self.call('/api/personal-agents/spender', {'name': 'Spender', 'clientId': CLIENT, 'redirectUris': [REDIRECT], 'identity': None, 'active': True, 'revision': 0}, method='PUT')

    def b2b(self, operation, body, expected=200, headers=None):
        return self.call('/api/b2b/' + operation, body, headers, expected)

    def unit(self, unit, revision=0, company='works', **terms):
        """Saves a purchasing unit; the first one opens its company."""
        if not any(one['id'] == company for one in self.b2b('companies', {})['companies']):
            self.b2b('company.save', {'id': company, 'revision': 0, 'data': {'name': {'en-GB': company}, 'active': True}})
        return self.b2b('unit.save', {'id': unit, 'companyId': company, 'revision': revision, 'data': {
            'name': {'en-GB': unit}, 'active': True, 'currency': 'EUR', 'budgetPeriod': 'month', **terms}})

    def employ(self, unit, *people):
        for person in people:
            self.b2b('member.save', {'unitId': unit, 'customerId': person.id, 'revision': 0, 'data': {'active': True, 'permissions': ['buy', 'approve']}})

    def order(self, order):
        return self.call('/api/merchant/orders/' + order)

    def cancel(self, order, expected=200):
        found = self.order(order)
        return self.call(f'/api/merchant/orders/{order}/transition', {'revision': found['revision'], 'kind': 'order', 'state': 'cancelled'}, expected=expected)

    def links(self):
        """What Studio shows about every link, by its id."""
        return {link['id']: link for link in self.call('/api/personal-agents')['links']}


class Shopper:
    """A registered customer of the shop."""

    def __init__(self, desk, name):
        self.desk, self.email = desk, f'{name}-{uuid.uuid4().hex[:8]}@example.test'
        made = desk.call('/store-api/account/register', {'name': 'Grace Hopper', 'firstName': 'Grace', 'lastName': 'Hopper', 'email': self.email,
                                                         'password': PASSWORD, 'billingAddress': ADDRESS, 'shippingAddress': ADDRESS}, desk.public)
        self.session = {**desk.public, 'x-customer-token': made['customerToken']}
        self.id = desk.call('/store-api/account/profile', headers=self.session)['id']

    def sign_in(self):
        """A new session with the same account, for example after the shop moved."""
        cart = self.desk.call('/store-api/checkout/cart', {}, self.desk.public)
        found = self.desk.call('/store-api/account/login', {'email': self.email, 'password': PASSWORD}, {**self.desk.public, 'sw-context-token': cart['token']})
        self.session = {**self.desk.public, 'x-customer-token': found['customerToken']}

    def link(self, **controls):
        """Lets the registered agent buy within these controls."""
        verifier = b64(os.urandom(32))
        asked = {'response_type': 'code', 'client_id': CLIENT, 'redirect_uri': REDIRECT, 'scope': ' '.join(SCOPES), 'state': 'spending',
                 'code_challenge': b64(hashlib.sha256(verifier.encode()).digest()), 'code_challenge_method': 'S256'}
        location = self.desk.call('/oauth/agent/authorize?' + urllib.parse.urlencode(asked), headers=self.desk.public, expected=303)['Location']
        request = urllib.parse.parse_qs(urllib.parse.urlsplit(location).query)['agent_link'][0]
        known = set(self.links())
        redirect = self.desk.call(f'/store-api/account/agent-links/requests/{request}', {'approve': True, 'scopes': SCOPES, 'controls': {**OPEN, **controls}}, self.session)['redirectUrl']
        code = urllib.parse.parse_qs(urllib.parse.urlsplit(redirect).query)['code'][0]
        tokens = self.desk.call('/oauth/agent/token', {'grant_type': 'authorization_code', 'code': code, 'code_verifier': verifier, 'redirect_uri': REDIRECT, 'client_id': CLIENT},
                                self.desk.public, form=True)
        [link] = set(self.links()) - known
        return Agent(self, link, tokens)

    def account(self):
        return self.desk.call('/store-api/account/agent-links', headers=self.session)

    def links(self):
        return {link['id']: link for link in self.account()['links']}

    def control(self, agent, expected=200, **controls):
        """Changes the controls of a link at its current revision."""
        link = self.links()[agent.link]
        kept = {name: link[name] for name in ('approvalMode', 'period', 'orderLimitMinor', 'periodLimitMinor', 'currency')}
        return self.desk.call(f'/store-api/account/agent-links/{agent.link}', {'revision': link['revision'], 'controls': {**kept, **controls}}, self.session, expected, 'PUT')

    def revoke(self, agent):
        return self.desk.call(f'/store-api/account/agent-links/{agent.link}/revoke', {}, self.session)

    def forget(self, agent):
        return self.desk.call(f'/store-api/account/agent-links/{agent.link}', headers=self.session, method='DELETE')

    def purchases(self):
        return self.account()['purchases']

    def decide(self, purchase, approve):
        return self.desk.call(f"/store-api/account/agent-links/purchases/{purchase['id']}", {'approve': approve}, self.session)

    def cart(self, product, quantity=1, unit=None):
        """The shopper's own cart, for a unit where one is named."""
        call = self.desk.call
        cart = call('/store-api/checkout/cart', {}, self.session)
        buyer = {**self.session, 'sw-context-token': cart['token']}
        if unit:
            call('/store-api/b2b/select', {'unitId': unit, 'revision': cart['revision']}, buyer)
        cart = call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': product, 'quantity': quantity}]}, buyer)
        return Cart(buyer, cart)

    def order(self, cart, key=None):
        """The status and the answer of ordering a cart."""
        status, _, answer = self.desk.send('/store-api/checkout/order', {}, {**cart.headers, 'Idempotency-Key': key or cart.key})
        return status, answer


class Cart:
    def __init__(self, headers, quoted):
        self.headers, self.key = headers, 'spend-' + uuid.uuid4().hex
        self.token, self.revision, self.total, self.company = headers['sw-context-token'], quoted['revision'], int(quoted['price']['totalMinor']), quoted.get('b2b')


class Agent:
    """A linked personal agent, as an MCP client with its token."""

    def __init__(self, shopper, link, tokens):
        self.shopper, self.link, self.desk = shopper, link, shopper.desk
        self.use(tokens)

    def use(self, tokens):
        self.refresh, self.headers = tokens['refresh_token'], {**self.desk.public, 'Authorization': 'Bearer ' + tokens['access_token']}

    def renew(self):
        """New tokens for the same link, as an OAuth client asks for them."""
        self.use(self.desk.call('/oauth/agent/token', {'grant_type': 'refresh_token', 'refresh_token': self.refresh, 'client_id': CLIENT}, self.desk.public, form=True))

    def rpc(self, method, params=None, headers=None):
        return self.desk.send('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params or {}}, {**self.headers, **(headers or {})})

    def tool(self, name, arguments=None, cart=None):
        """The structured answer of a tool, or the text of its refusal."""
        status, _, answer = self.rpc('tools/call', {'name': name, 'arguments': arguments or {}}, {'sw-context-token': cart} if cart else None)
        if status != 200 or 'result' not in answer:
            return json.dumps(answer)
        result = answer['result']
        return json.dumps(result['content']) if result.get('isError') else result['structuredContent']

    def cart(self, product, quantity=1, unit=None):
        made = self.tool('cart.create')
        assert isinstance(made, dict), made
        token = made['token']
        if unit:
            made = self.tool('b2b.select', {'unitId': unit, 'revision': made['revision']}, token)
            assert isinstance(made, dict), made
        filled = self.tool('cart.replace', {'revision': made['revision'], 'items': [{'id': product, 'quantity': quantity}]}, token)
        assert isinstance(filled, dict), filled
        return Cart({'sw-context-token': token}, self.tool('cart.quote', {}, token))

    def buy(self, cart, key=None):
        """The id of the order, or the text of the refusal."""
        placed = self.tool('checkout.complete', {'idempotency_key': key or cart.key}, cart.token)
        return placed['id'] if isinstance(placed, dict) else Refusal(placed)


class Refusal(str):
    """What an agent was told instead of an order."""
