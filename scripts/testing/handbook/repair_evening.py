"""The repair evening Studio Fjord packs as signed files in two versions, and Rheinwerk with the first one in a sandbox, where it wrote a page of its own."""
import base64
import io
import zipfile

from testing import published_sale as sale
from testing.app_approval import consent

MODEL, TITLE, TABLE = 'repair-evening', 'Repair evening', 'Repair table'
PACKAGES = '/api/business-packages'
CARD = {'title': {'en-GB': TITLE, 'de-DE': 'Reparaturabend'}, 'license': 'CC-BY-4.0',
        'description': {'en-GB': 'A seat at the table, a box of spare parts and the page that sells both.',
                        'de-DE': 'Ein Platz am Tisch, eine Kiste mit Ersatzteilen und die Seite, die beides verkauft.'}}
PRODUCTS = [('repair_seat', 18, 'Seat at the repair table', 'Platz am Reparaturtisch', 'Three hours with tools and help.', 'Drei Stunden mit Werkzeug und Hilfe.'),
            ('spare_parts', 12, 'Box of spare parts', 'Kiste mit Ersatzteilen', 'Screws, fuses and cable.', 'Schrauben, Sicherungen und Kabel.')]
FIELDS = ('channel', 'slug', 'title', 'kind', 'status', 'starts_at', 'content', 'theme', 'seo', 'author', 'category')


def note(english, german):
    """A flow that leaves a note for the team with every order."""
    return {'name': {'en-GB': 'Lay the tools out', 'de-DE': 'Werkzeug bereitlegen'}, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'},
            'action': 'pipeline', 'instruction': {}, 'locale': 'en-GB', 'pipeline': {'entry': 'tell', 'nodes': [
                {'kind': 'action', 'id': 'tell', 'action': 'note', 'config': {'instruction': {'en-GB': english, 'de-DE': german}}, 'next': None}]}}


def pack(studio, publisher, version):
    """The signed files of the business as it is now; all its prices and texts may leave."""
    business = {'publisher': publisher.name, 'name': MODEL, 'version': version, 'card': CARD, 'together': ['terms', 'freeText']}
    preview = studio.call(f'{PACKAGES}/preview', business)
    assert preview['open'] == 0, [unit for unit in preview['units'] if any('choice' not in finding for finding in unit['findings'])]
    return publisher.sign(studio.call(f'{PACKAGES}/export', {'business': business, 'digest': preview['digest'], 'approve': True})['files'])


def two_versions(studio, publisher):
    """The business as it began, and with a dearer seat, more in the box and another note for the team."""
    for product in PRODUCTS:
        studio.product(*product)
    studio.post('/capacity/pools', {'resourceKey': TABLE, 'totalCapacity': 8, 'unit': 'pcs'})
    sale.publish(studio.call, studio.owner, MODEL, [sale.part(sale.SLOT, 'repair_seat', TABLE), sale.part(sale.GOODS, 'spare_parts')], texts={
        'en-GB': {'name': TITLE, 'description': 'Bring what is broken.'}, 'de-DE': {'name': 'Reparaturabend', 'description': 'Bring mit, was kaputt ist.'}})
    studio.settings(lambda data: data.update(activeBusinessModels=[{'id': MODEL, 'version': '1.0.0'}]))
    studio.call('/api/apps', consent({'builtIn': 'site_builder'}))
    blocks = [{'id': 'intro', 'kind': 'text', 'text': {'en-GB': 'Repair it together with us', 'de-DE': 'Repariere es mit uns'}},
              {'id': 'offer', 'kind': 'part', 'part': {'id': 'offer-bundle', 'version': 1, 'config': {'modelId': MODEL}}}]
    studio.call('/api/apps/site_builder/actions/save_page', {'id': MODEL, 'revision': 0, 'fields': {
        'channel': 'default', 'slug': MODEL, 'title': CARD['title'], 'kind': 'page', 'status': 'published', 'starts_at': None, 'content': {'blocks': blocks},
        'theme': {}, 'seo': None, 'author': None, 'category': None}})
    flow = '/api/automation/flows/tools_ready'
    saved = studio.call(flow, {'revision': 0, 'data': note('Lay the tools out an hour before.', 'Lege das Werkzeug eine Stunde vorher bereit.')}, method='PUT')
    first = pack(studio, publisher, '1.0.0')
    seat = studio.call('/api/merchant/products/repair_seat')
    seat['commerce'].pop('stock')
    seat['commerce']['price'] = 22
    studio.call('/api/merchant/products/repair_seat', seat, method='PUT')
    studio.describe('spare_parts', en='Screws, fuses, cable and a set of seals.')
    studio.call(flow, {'revision': saved['revision'], 'data': note('Lay the tools out an hour before and test the soldering irons.',
                                                                   'Lege das Werkzeug eine Stunde vorher bereit und prüfe die Lötkolben.')}, method='PUT')
    return first, pack(studio, publisher, '1.1.0')


def archive(package):
    """The files as the ZIP archive a browser uploads, written as text."""
    made = io.BytesIO()
    with zipfile.ZipFile(made, 'w', zipfile.ZIP_DEFLATED) as write:
        for name, text in package.items():
            write.writestr(f'{MODEL}/{name}', text)
    return base64.b64encode(made.getvalue()).decode()


def taken_over(shop, private, studio, publisher):
    """Rheinwerk imports the first version into its sandbox `private` and words the page anew; returns the sandbox and the archive of the next version."""
    first, second = two_versions(studio, publisher)
    here, stage = f"/api/environments/{private['x-tenant']}/package", private['x-tenant']
    shop.call('/api/apps', consent({'builtIn': 'site_builder'}), private)
    review = shop.call(f'{here}/review', {'files': first})
    shop.call(here, {'files': first, 'digest': review['digest'], 'upgrade': review['upgrade']['digest'], 'approve': True,
                     'approved': [ask['id'] for ask in review['asks']], 'inputs': {}})
    page = next(row for row in shop.call('/api/apps/site_builder/entities/pages', headers=private)['elements'] if row['id'] == MODEL)
    page['content']['blocks'][0]['text'].update({'en-GB': 'Bring your drill, your lamp or your bicycle', 'de-DE': 'Bring deine Bohrmaschine, deine Lampe oder dein Fahrrad mit'})
    shop.call('/api/apps/site_builder/actions/save_page', {'id': MODEL, 'revision': page['revision'], 'fields': {name: page.get(name) for name in FIELDS}}, private)
    return {'sandbox': stage, 'archive': archive(second)}
