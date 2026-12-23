"""An offer of several parts is ordered on its own, whatever comes first and whichever way it comes into the cart.

Every way answers the status and the words the shop gives, so a suite states one rule for all of them. `answer(path, body,
headers, method)` is the request function of the suite; it returns the status and the decoded body.
"""
import uuid

ALONE = 'This offer is ordered on its own; order the other items separately'
CART = '/store-api/checkout/cart'
SET_ITEMS = 'mutation($items: [CartItemInput!]!) { cartAddItems(items: $items) { revision } }'
REGISTER = '/api/pos/register/'


def article(sku, quantity=1):
    return {'referencedId': sku, 'quantity': quantity}


def held(cart):
    """The lines of a cart as a client that read it sends them back: product, quantity and the part of the offer they are."""
    return [{'id': line['id'], 'quantity': line['quantity'],
             **({'offer': {key: line['offer'][key] for key in ('lineId', 'offerId', 'offerVersion')}} if line.get('offer') else {})}
            for line in cart['lineItems']]


def contents(cart):
    return sorted((line['id'], (line.get('offer') or {}).get('offerId'), line['quantity']) for line in cart['lineItems'])


def told(status, value):
    """The words of a refusal, wherever the protocol puts them."""
    if status != 200:
        return status, value['errors'][0]['detail'] if 'errors' in value else value['message']
    if value.get('errors'):
        return value['errors'][0]['extensions']['status'], value['errors'][0]['message']
    result = value.get('result') or {}
    return (409, result['content'][0]['text']) if result.get('isError') else (200, None)


def named(lines):
    """Lines of the store API as a whole cart names them."""
    return [{'id': line['referencedId'], **{key: line[key] for key in ('quantity', 'offer') if key in line}} for line in lines]


class Ways:
    """The ways a shopper, an agent or a merchant puts lines into the cart of `token`. `extra` are cart lines as the store API takes them."""

    def __init__(self, answer, shop, merchant):
        self.answer, self.shop, self.merchant = answer, shop, merchant

    def cart(self, headers):
        status, cart = self.answer(CART, None, headers)
        assert status == 200, cart
        return cart

    def _whole(self, headers, extra):
        cart = self.cart(headers)
        return {'revision': cart['revision'], 'items': held(cart) + named(extra)}

    def store_add(self, headers, extra):
        return told(*self.answer(CART + '/line-item', {'items': extra}, headers))

    def store_replace(self, headers, extra):
        return told(*self.answer(CART, self._whole(headers, extra), headers, 'PUT'))

    def store_preview(self, headers, extra):
        return told(*self.answer(CART + '/preview', self._whole(headers, extra), headers))

    def mcp(self, headers, extra):
        arguments = {'cartToken': headers['sw-context-token'], **self._whole(headers, extra)}
        return told(*self.answer('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call',
                                          'params': {'name': 'cart.replace', 'arguments': arguments}}, self.merchant))

    # These three name products and quantities only; what the cart holds as a part of an offer stays that part.
    def graphql(self, headers, extra):
        items = [{'productId': line['referencedId'], 'quantity': line['quantity']} for line in extra]
        return told(*self.answer('/graphql', {'query': SET_ITEMS, 'variables': {'items': items}}, headers))

    def _named(self, headers, extra):
        return [(line['id'], line['quantity']) for line in held(self.cart(headers))] + [(line['referencedId'], line['quantity']) for line in extra]

    def ucp(self, headers, extra):
        lines = [{'item': {'id': sku}, 'quantity': quantity} for sku, quantity in self._named(headers, extra)]
        return told(*self.answer('/ucp/v1/checkout-sessions/' + self.cart(headers)['id'],
                                 {'buyer': {'email': 'buyer@example.test'}, 'line_items': lines}, headers, 'PUT'))

    def acp(self, headers, extra):
        lines = [{'id': sku, 'quantity': quantity} for sku, quantity in self._named(headers, extra)]
        return told(*self.answer('/store-api/acp/checkout_sessions/cs_' + headers['sw-context-token'], {'line_items': lines},
                                 {**headers, 'Idempotency-Key': uuid.uuid4().hex}))

    STATING = ('store_add', 'store_replace', 'store_preview', 'mcp')
    NAMING = ('graphql', 'ucp', 'acp')

    def assisted(self, customer, lines, checkout):
        """A merchant orders for a customer: one request with every line."""
        return told(*self.answer('/api/merchant/order-drafts/review', {
            'channelId': 'default', 'locale': 'en-GB', 'currency': 'EUR', 'customerId': customer, 'items': named(lines), 'checkout': checkout, 'codes': []}, self.merchant))


class Register:
    """An open sale at the till."""

    def __init__(self, answer, merchant):
        self.answer, self.merchant = answer, merchant
        self.sale = self('create', {})['cart']

    def __call__(self, operation, body):
        status, value = self.answer(REGISTER + operation, body, self.merchant)
        assert status == 200, value
        return value

    def change(self, how, extra):
        """`add` names the new lines, `items` the whole sale."""
        lines = {how: named(extra) if how == 'add' else held(self.sale) + named(extra)}
        status, value = self.answer(REGISTER + 'replace', {'cartToken': self.sale['token'], 'revision': self.sale['revision'], **lines}, self.merchant)
        if status == 200:
            self.sale = value
        return told(status, value)


def open_register(answer, merchant):
    status, value = answer('/api/automation/channels/register', {'revision': 0, 'data': {
        'name': {'en-GB': 'Register'}, 'kind': 'pos', 'active': True, 'locales': ['en-GB', 'de-DE'], 'productIds': [],
        'pos': {'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {}}}}, merchant, 'PUT')
    assert status == 200, value
