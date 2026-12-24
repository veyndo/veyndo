"""The fictional people, addresses and orders both shops of the handbook share. Towns and postal codes are invented, telephone numbers come from
the range that Germany keeps for films, so that no picture names a real place."""
import secrets
import uuid

COMPANY = {'name': 'Nord Atelier GmbH', 'street': 'Musterweg', 'houseNumber': '16', 'postalCode': '00123', 'city': 'Musterhausen', 'country': 'DE',
           'email': 'office@example.test'}
BUYERS = [('Clara', 'Winter', 'Lindenallee 4', '00104', 'Musterhausen'), ('Jonas', 'Keller', 'Marktplatz 11', '00105', 'Beispielstadt'),
          ('Amira', 'Haddad', 'Seestraße 27', '00106', 'Musterhausen'), ('Felix', 'Brandt', 'Gartenweg 8', '00107', 'Beispielstadt'),
          ('Noemi', 'Costa', 'Hafenstraße 3', '00108', 'Musterhausen'), ('Lukas', 'Meyer', 'Schulgasse 15', '00109', 'Beispielstadt')]


def address(person):
    first, last, street, code, city = person
    return {'name': f'{first} {last}', 'firstName': first, 'lastName': last, 'street': street, 'postalCode': code, 'city': city, 'country': 'DE'}


def mail(person):
    return f'{person[0]}.{person[1]}@example.test'.lower()


class Shopkeeper:
    """One shop of the installation and its owner; the password is generated and never printed."""

    def __init__(self, host, shop, name, owner):
        self.host, self.id, self.name = host, shop, name
        self.login = {'email': f"{owner.split()[0].lower()}@{shop}.example.test", 'password': secrets.token_urlsafe(18)}
        made = host.call('/api/auth/register', {**self.login, 'name': owner, 'workspaceId': shop, 'workspaceName': name})
        self.user, self.token = made['user']['id'], made['token']
        self.owner = {'x-tenant': shop, 'Authorization': 'Bearer ' + made['token']}
        self.public = {'x-tenant': shop}

    def call(self, path, body=None, headers=None, expected=200, method=None):
        return self.host.call(path, body, headers if headers is not None else self.owner, expected, method)

    def settings(self, change):
        """Changes the commerce settings with the revision they have now."""
        saved = self.call('/api/merchant/commerce')
        change(saved['data'])
        self.call('/api/merchant/commerce', saved, method='PUT')

    def order(self, person, items, payment='demo-card', headers=None):
        """A guest orders `items` (product id and quantity) the way the storefront does."""
        visitor = dict(headers or self.public)
        cart = self.call('/store-api/checkout/cart', {}, visitor)
        visitor['sw-context-token'] = cart['token']
        cart = self.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': item, 'quantity': count} for item, count in items]}, visitor)
        home = address(person)
        chosen = {**cart['checkout'], 'paymentMethodId': payment, 'customerEmail': mail(person), 'address': home, 'billingAddress': home}
        self.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, visitor, method='PUT')
        return self.call('/store-api/checkout/order', {}, {**visitor, 'Idempotency-Key': uuid.uuid4().hex})

    def person(self, name, role):
        """Another member of the shop with their own sign-in."""
        login = {'email': f"{name.split()[0].lower()}@{self.id}.example.test", 'password': secrets.token_urlsafe(18)}
        invitation = self.call('/api/workspace/invitations', {'role': role, 'email': login['email']})
        self.host.call('/api/auth/accept', {'name': name, 'password': login['password'], 'invitationToken': invitation['token']})
        return login
