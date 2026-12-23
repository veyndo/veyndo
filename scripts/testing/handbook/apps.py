"""Nord Atelier while it builds and installs apps in App Studio and connects services."""
import json

from testing.app_approval import consent
from testing.handbook.people import COMPANY, Shopkeeper
from testing.runtime import ROOT

CATALOGUE = True
SHARED = '/api/shared-capabilities'
# The sentence a local model answered in a real run, with the three answers it gave.
RULE = json.loads((ROOT / 'fixtures/app-hooks/recorded/bulk_euro.json').read_text())
NEED = 'Tell the team about large orders'


def words(en, de, fr, es):
    return {'en': en, 'de': de, 'fr': fr, 'es': es}


def package(folder, name='manifest'):
    return json.loads((ROOT / f'extensions/apps/{folder}/{name}.json').read_text())


def care_advisor():
    """The product advisor of the first workshop: care topics for each product, with a goal and settings of its own."""
    app = package('product-advisor')
    guide, content = app['entities'][0], app['views'][0]['blocks']
    guide['label'] = words('Care guide', 'Pflegeratgeber', 'Guide d’entretien', 'Guía de cuidado')
    guide['fields'][1]['label'] = words('Care topic', 'Pflegethema', 'Sujet d’entretien', 'Tema de cuidado')
    guide['fields'][2]['label'] = words('Instructions', 'Anleitung', 'Instructions', 'Instrucciones')
    content[0]['title'] = guide['label']
    content[1]['title'] = words('Care topic', 'Pflegethema', 'Sujet d’entretien', 'Tema de cuidado')
    app['settings'] = [
        {'key': 'team', 'kind': 'string', 'required': True,
         'label': words('Responsible team', 'Zuständiges Team', 'Équipe responsable', 'Equipo responsable')},
        {'key': 'reply_days', 'kind': 'integer', 'required': False,
         'label': words('Reply within days', 'Antwort in Tagen', 'Réponse en jours', 'Respuesta en días')}]
    app['capability'] = {'version': 1, 'examples': [], 'intent': words(
        'Show care advice on every product page. Our team writes the advice in a private area beside the product; shoppers only read it.',
        'Zeige Pflegehinweise auf jeder Produktseite. Unser Team schreibt sie in einem privaten Bereich beim Produkt; Käufer lesen nur.',
        'Afficher des conseils d’entretien sur chaque page produit. Notre équipe les rédige dans un espace privé ; les clients les lisent.',
        'Mostrar consejos de cuidado en cada página de producto. Nuestro equipo los escribe en un área privada; los clientes solo leen.'),
        'assumptions': [words('Only members who may change products can write advice.',
                              'Nur Mitglieder, die Produkte ändern dürfen, schreiben Hinweise.',
                              'Seuls les membres qui peuvent modifier les produits rédigent des conseils.',
                              'Solo los miembros que pueden cambiar productos escriben consejos.')]}
    return app


def customer_preferences():
    """The customer fields of the third workshop with the labels it asks for."""
    app = package('assistant-examples', 'customer')
    app.update(id='customer_preferences', name=words('Customer preferences', 'Kundenvorlieben', 'Préférences client', 'Preferencias de clientes'))
    fields = app['entities'][0]
    fields['label'] = app['name']
    fields['fields'][1]['label'] = words('Preference subject', 'Thema der Vorliebe', 'Sujet de la préférence', 'Tema de la preferencia')
    fields['fields'][2]['label'] = words('Merchant notes', 'Notizen des Händlers', 'Notes du marchand', 'Notas del comerciante')
    fields['fields'][3]['label'] = words('Service level', 'Betreuung', 'Niveau de service', 'Nivel de servicio')
    return app


def object_context():
    """The example with fields for four kinds of shop objects; App Studio names each anchor after its model."""
    app = package('object-context')
    for model in app['entities']:
        model['fields'][0]['label'] = model['label']
    return app


def flow(name, condition, instruction):
    return {'name': name, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'}, 'action': 'pipeline',
            'instruction': {}, 'locale': 'en-GB', 'pipeline': {'entry': 'check', 'nodes': [
                {'kind': 'condition', 'id': 'check', 'on_true': 'tell', 'on_false': 'end', 'condition': condition},
                {'kind': 'action', 'id': 'tell', 'action': 'note', 'config': {'instruction': instruction}, 'next': 'end'},
                {'kind': 'stop', 'id': 'end'}]}}


def regulars(shop):
    shop.settings(lambda data: data['customerGroups'].append({'id': 'regulars', 'priceBasis': 'consumer', 'translations': {
        'en-GB': {'name': 'Regular customers'}, 'de-DE': {'name': 'Stammkunden'}}}))


def saved_flow(shop, name, data):
    return str(shop.call(f'/api/automation/flows/{name}', {'revision': 0, 'data': data}, method='PUT')['revision'])


def shared_flow(host):
    """A second shop offers a flow after a look at every field and the five reviews of exactly this version."""
    shop = Shopkeeper(host, 'studio-fjord', 'Studio Fjord', 'Ole Fjeld')
    regulars(shop)
    version = saved_flow(shop, 'large_orders', flow(
        {'en-GB': NEED}, {'type': 'cartCartAmount', 'operator': '>=', 'amount': 500},
        {'en-GB': 'Large order: agree the delivery day with the customer before you pack it.'}))
    offer = {'kind': 'flow', 'id': 'large_orders', 'version': version, 'card': {
        'title': {'en-GB': NEED}, 'publisher': 'Studio Fjord', 'license': 'MIT',
        'description': {'en-GB': 'Writes a note for the team as soon as an order reaches a chosen amount.'}}}
    held = shop.call(SHARED + '/preview', {**offer, 'decisions': []})['offer']['findings']
    offer['decisions'] = [{'pointer': f['pointer'], 'reason': f['reason'], 'choice': {'as': 'release'}} for f in held]
    seen = shop.call(SHARED + '/preview', offer)['offer']
    shop.call(SHARED + '/reviews', {key: offer[key] for key in ('kind', 'id', 'version')})
    return shop.call(SHARED, {**offer, 'offerDigest': seen['offerDigest'], 'approve': True})['id']


def open_shop(host, answers):
    for answer in RULE['answers']:
        answers.says([f"[prompt:{answer['prompt']}]", RULE['brief']], answer['answer'])
    shop = Shopkeeper(host, 'nordatelier-apps', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    regulars(shop)
    saved_flow(shop, 'regulars_card', flow(
        {'en-GB': 'Handwritten card for regular customers'}, {'type': 'customerGroup', 'values': ['regulars'], 'operator': '='},
        {'en-GB': 'Put a handwritten card into the parcel.'}))
    for app in ('site_builder', 'site_forms', 'engraving'):
        shop.call('/api/apps', consent({'builtIn': app}))
    for name, days, permissions in (('ERP export', 90, ['orders.read', 'catalog.read']), ('Warehouse scanner', 30, ['orders.read'])):
        shop.call('/api/workspace/integrations', {'name': name, 'expiresInDays': days, 'permissions': permissions})
    stage = shop.call('/api/environments', {'name': 'App workshop'})['id']

    def version(app, summary):
        return shop.call('/api/developer/import', {'environment': stage, 'prompt': summary, 'summary': app['name'], 'manifest': app})['id']

    versions = {'review': version(package('production-review'), 'Quality check before an order is completed'),
                'customers': version(customer_preferences(), 'Notes and service level for each customer'),
                'context': version(object_context(), 'Segment and note on products, customers, orders and companies'),
                'returns': version(package('returns-workspace'), 'Returns workspace for the service team'),
                'advisor': version(care_advisor(), 'Care advice for each product')}
    team = {'designer': 'Tilda Brandt', 'tester': 'Jonas Keller', 'author': 'Noemi Costa', 'reviewer': 'Felix Brandt', 'evening': 'Amira Haddad'}
    return {'id': shop.id, 'versions': versions, 'offer': shared_flow(host), 'need': NEED, 'rule': RULE['brief'],
            'members': {'owner': shop.login, **{part: shop.person(name, 'admin') for part, name in team.items()}}}
