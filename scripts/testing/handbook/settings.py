"""Nord Atelier while it sets itself up: company, countries, taxes, methods, channels, campaigns, flows, its team and its mails."""
import atexit
import base64
import secrets
import subprocess

from testing.app_approval import consent
from testing.handbook.people import COMPANY, Shopkeeper
from testing.installation import until
from testing.runtime import ROOT, artifact_path, free_port, stop

CATALOGUE = True
IDENTITY = {**COMPANY, 'legalForm': 'GmbH', 'managingDirectors': 'Mara Lindqvist', 'registerCourt': 'Amtsgericht Coesfeld', 'registerType': 'HRB',
            'registrationNumber': '4711', 'vatId': 'DE123456789', 'website': 'https://nordatelier.example', 'orderNumberPrefix': 'NORD'}
COUNTRIES = ['DE', 'AT', 'NL', 'BE', 'FR', 'ES']
# Goods that leave the tax territory of the country; a merchant enters such rules by hand.
OUTSIDE = [('heligoland', 'DE', {'postalCodes': ['27498']}), ('canary_islands', 'ES', {'postalPrefixes': ['35', '38']})]


def open_shop(host, answers):
    connect_mail(host)
    shop = Shopkeeper(host, 'nordatelier-setup', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': IDENTITY}, method='PUT')
    shop.settings(lambda data: [change(data) for change in (markets, methods, groups, policy)])
    channels(shop)
    automation(shop)
    mails(shop)
    return {'id': shop.id, 'members': {'owner': shop.login, **team(shop)}}


def connect_mail(host):
    """Starts the service behind the Email app, unless another shop of the installation already did, and tells the server where it is."""
    if 'CONNECTOR_SERVICE_URL' in host.env:
        return
    port, token = free_port(), secrets.token_hex(32)
    log = artifact_path(f'{host.name}-connectors.log').open('w')
    service = subprocess.Popen([ROOT / 'target/debug/connectors'], cwd=ROOT, stdout=log, stderr=log, env={
        **host.env, 'CONNECTOR_DATABASE_URL': host.url('connector'), 'DB_RLS_REQUIRED': 'true', 'CONNECTOR_PORT': str(port),
        'CONNECTOR_GATEWAY_TOKEN': token, 'CONNECTOR_SECRET_KEY': base64.urlsafe_b64encode(secrets.token_bytes(32)).decode()})
    atexit.register(stop, service)
    address = f'http://127.0.0.1:{port}'
    host.env.update(CONNECTOR_SERVICE_URL=address, APP_SERVICE_PRIVATE_ORIGINS=address, CONNECTOR_GATEWAY_TOKEN=token)
    host.stop()
    host.start(SEED_DEMO='true')


def markets(data):
    """Six delivery countries with their rates, four currencies and Dutch as a fifth content language."""
    data['countries'] = COUNTRIES
    for tax, rates in zip(data['taxes'], ({'NL': 21, 'BE': 21}, {'NL': 9, 'BE': 6})):
        tax['rates'].update(rates)
    data['taxes'][0]['rules'] = [{'id': name, 'country': country, 'states': [], 'postalCodes': [], 'postalPrefixes': [], 'postalFrom': None,
                                  'postalTo': None, 'activeFrom': None, 'activeUntil': None, 'rate': 0, 'priority': 10, 'condition': None, **area}
                                 for name, country, area in OUTSIDE]
    data['locales'].append('nl-NL')
    data['currencies'].update(enabled=['EUR', 'GBP', 'USD', 'CHF'], definitions=data['currencies']['definitions'] + [
        {'code': code, 'scale': 2, 'rate': rate, 'strategy': strategy}
        for code, rate, strategy in (('GBP', '0.86500000', 'automatic'), ('USD', '1.08500000', 'automatic'), ('CHF', '0.93500000', 'fixed'))])


def methods(data):
    """Delivery reaches every country, express only the nearest; buyers read what each method means."""
    pickup, standard, express = data['shipping']
    pickup['countries'], standard['countries'] = ['DE'], COUNTRIES
    express['countries'] = ['DE', 'AT', 'NL', 'BE']
    pickup['translations']['en']['description'] = 'Ready in our studio within two hours.'
    standard['translations']['en']['description'] = 'Packed without plastic, with a tracking link once it leaves the studio.'
    express['translations']['en']['description'] = 'Order by noon and it leaves the same day.'
    bank, invoice = data['payments'][1:]
    bank['translations']['en']['description'] = 'We ship as soon as your transfer has arrived.'
    invoice['translations']['en']['description'] = 'For business customers. The invoice travels with the parcel.'
    invoice['netDays'] = 14


def groups(data):
    data['customerGroups'] += [
        {'id': 'members', 'priceBasis': 'consumer', 'translations': {
            'en-GB': {'name': 'Atelier members', 'description': 'Regular customers who see new pieces a week earlier.'},
            'de-DE': {'name': 'Atelier-Mitglieder', 'description': None}}},
        {'id': 'boutiques', 'priceBasis': 'business', 'translations': {
            'en-GB': {'name': 'Partner boutiques', 'description': 'Shops that resell the collection and see net prices.'},
            'de-DE': {'name': 'Partnerboutiquen', 'description': None}}}]


def policy(data):
    """Fashion counts as textiles; the texts a merchant can write without a lawyer are there, the others still missing."""
    data['legal']['sectors'] = ['general', 'textiles']
    data['legal']['documents'] = {
        'shipping': {'en-GB': 'We deliver to Germany, Austria, the Netherlands, Belgium, France and Spain within two to four working days.'},
        'accessibility': {'en-GB': 'Our shop can be used with a keyboard and a screen reader. Write to office@example.test if something stands in your way.'}}


def channels(shop):
    """Three channels beside the main storefront; the one for the Benelux offers fewer currencies than the shop."""
    everything = {'active': True, 'locales': ['en-GB', 'de-DE'], 'productIds': [], 'navigationCategoryId': None}
    for name, data in {
            'benelux': {'kind': 'storefront', 'name': {'en-GB': 'Nord Atelier Benelux', 'de-DE': 'Nord Atelier Benelux'}, 'locales': ['en-GB', 'nl-NL', 'fr-FR']},
            'studio_till': {'kind': 'pos', 'name': {'en-GB': 'Studio till', 'de-DE': 'Atelierkasse'}, 'pos': {
                'country': 'DE', 'columns': 4, 'compact': False, 'receiptMessage': {'en-GB': 'Thank you for your visit', 'de-DE': 'Danke für deinen Besuch'}}},
            'member_app': {'kind': 'headless', 'name': {'en-GB': 'Member app', 'de-DE': 'Mitglieder-App'}}}.items():
        shop.call(f'/api/automation/channels/{name}', {'revision': 0, 'data': {**everything, **data}}, method='PUT')
    own = '/api/merchant/commerce/channels/benelux'
    saved = shop.call(own)
    saved['data']['currencies']['enabled'] = ['EUR', 'GBP']
    shop.call(own, saved, method='PUT')


def automation(shop):
    """Two rules, two campaigns and one flow with a branch, all saved the way the editor saves them."""
    def save(kind, name, data):
        shop.call(f'/api/automation/{kind}/{name}', {'revision': 0, 'data': {'active': True, **data}}, method='PUT')

    def both(english, german):
        return {'en-GB': english, 'de-DE': german}

    save('rules', 'gift_wrap', {'name': both('Free gift wrap', 'Kostenlose Geschenkverpackung'), 'condition': {'type': 'andContainer', 'children': [
        {'type': 'cartCartAmount', 'operator': '>=', 'amount': 150},
        {'type': 'orContainer', 'children': [{'type': 'customerGroup', 'operator': '=', 'values': ['members']},
                                             {'type': 'shippingCountry', 'operator': '=', 'values': ['DE', 'AT']}]}]}})
    save('rules', 'boutique_order', {'name': both('Order of a partner boutique', 'Bestellung einer Partnerboutique'),
                                     'condition': {'type': 'customerGroup', 'operator': '=', 'values': ['boutiques']}})
    campaign = {'code': None, 'kind': 'percentage', 'amount': 10, 'rule': {'type': 'alwaysValid'}, 'exclusive': False, 'priority': 0,
                'maxUses': None, 'start': None, 'end': None}
    save('promotions', 'winter_weeks', {**campaign, 'name': both('Winter weeks', 'Winterwochen'), 'code': 'WINTER15', 'amount': 15, 'maxUses': 500,
                                        'start': '2027-01-04T08:00:00.000Z', 'end': '2027-01-31T22:59:00.000Z',
                                        'rule': {'type': 'ruleReference', 'ruleId': 'default_cart_100'}})
    save('promotions', 'members_ship_free', {**campaign, 'name': both('Members ship free', 'Mitglieder ohne Versandkosten'), 'kind': 'free_shipping', 'amount': 0,
                                             'rule': {'type': 'customerGroup', 'operator': '=', 'values': ['members']}})

    def step(kind, name, **data):
        return {'kind': kind, 'id': name, **data}

    def note(name, english, german, then):
        return step('action', name, action='note', config={'instruction': both(english, german)}, next=then)
    nodes = [step('action', 'season', action='action.add.order.tag', config={'tags': ['winter collection']}, next='boutique'),
             step('condition', 'boutique', condition={'type': 'ruleReference', 'ruleId': 'boutique_order'}, on_true='call', on_false='card'),
             note('call', 'Call the boutique and ask whether sizes are missing.', 'Boutique anrufen und nach fehlenden Größen fragen.', None),
             note('card', 'Add a handwritten card before packing.', 'Vor dem Packen eine handgeschriebene Karte beilegen.', 'wait'),
             step('delay', 'wait', seconds=1209600, next='fit'),
             note('fit', 'Ask whether the piece fits.', 'Nachfragen, ob das Stück passt.', None)]
    save('flows', 'after_the_order', {'name': both('Care after the order', 'Betreuung nach der Bestellung'), 'event': 'order.placed',
                                      'condition': {'type': 'alwaysValid'}, 'action': 'pipeline', 'instruction': both('Care after the order', 'Betreuung nach der Bestellung'),
                                      'locale': 'en-GB', 'pipeline': {'entry': 'season', 'nodes': nodes}})


def mails(shop):
    """The Email app with a sender in test mode: it renders messages and hands none of them to a mail server."""
    shop.call('/api/apps', consent({'builtIn': 'email'}))
    status = until('the Email app answers', lambda: shop.call('/api/apps/email/actions/status', {}))
    sender = {**status['settings'], 'enabled': True, 'dryRun': True, 'notifyOrders': True, 'fromEmail': 'hello@example.test', 'fromName': 'Nord Atelier',
              'replyTo': 'office@example.test', 'smtpHost': 'mail.example.test', 'smtpUsername': 'nordatelier'}
    shop.call('/api/apps/email/actions/configure', {'revision': status['revision'], 'settings': sender, 'credentials': {}})


def team(shop):
    """Two colleagues; one of them has begun the setup guide and stands at the products."""
    shop.call('/api/workspace/roles/shipping_desk', {'revision': 0, 'data': {'active': True, 'name': {'en-GB': 'Shipping desk', 'de-DE': 'Versandtisch'}, 'permissions': [
        'overview.read', 'catalog.read', 'orders.read', 'orders.write', 'customers.read', 'documents.read', 'documents.create']}}, method='PUT')
    shop.person('Lena Fischer', 'shipping_desk')
    starter = shop.person('Ida Sommer', 'admin')
    session = shop.host.call('/api/auth/login', starter)
    guide = {'areas': [], 'active': '', 'goals': [], 'setup': {'version': 1, 'state': 'active', 'step': 'products', 'reviewed': ['basics']}}
    shop.call('/api/studio/workspace', {'revision': 0, 'data': guide}, {'x-tenant': shop.id, 'Authorization': 'Bearer ' + session['token']}, method='PUT')
    return {'starter': starter}
