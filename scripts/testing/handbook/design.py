"""Nord Atelier while it designs its shop: the personal workspace, the assistant, the shop designer and its canvas."""
import copy
import json

from testing.app_approval import consent
from testing.handbook.people import BUYERS, COMPANY, Shopkeeper
from testing.runtime import ROOT

CATALOGUE = True
SITE = '/api/apps/site_builder/'


def words(english, german):
    return {'en-GB': english, 'de-DE': german}


def everywhere(text):
    return {'en': text, 'de': text, 'fr': text, 'es': text}


def section(name, kind, english='', german='', **more):
    return {'id': name, 'kind': kind, 'text': words(english, german) if english else {}, **more}


def goods(name, english, german, products, kind='products', **more):
    return section(name, kind, english, german, products=products, productMode='selected', **more)


def paragraph(english, german):
    return {'en-GB': [{'type': 'paragraph', 'text': english}], 'de-DE': [{'type': 'paragraph', 'text': german}]}


CRAFT = section('craft', 'text', 'Made slowly, worn for years', 'Langsam gemacht, jahrelang getragen', rich=paragraph(
    'Every piece is cut in our own studio from deadstock fabric.', 'Jedes Stück wird in unserem eigenen Atelier aus Restbeständen zugeschnitten.'))
VOICE = section('voice', 'text', '“The coat I reach for every morning.”', '„Der Mantel, zu dem ich jeden Morgen greife.“')


def home(english, german):
    """The home page with this headline; the pictures of the quality check need its image without a description."""
    return {'channel': 'default', 'slug': 'home', 'title': words('Home', 'Startseite'), 'kind': 'landing', 'status': 'published', 'starts_at': None,
            'content': {'blocks': [
                goods('opening', english, german, ['bag'], kind='hero',
                      link={'kind': 'product', 'target': 'bag', 'label': words('Everyday Leather Tote', 'Everyday Ledertasche')}),
                {**CRAFT, 'style': {'base': {'width': 'half'}}},
                {**VOICE, 'style': {'base': {'width': 'half', 'tone': 'muted', 'align': 'center'}}},
                goods('favourites', 'Bestsellers', 'Bestseller', ['bag', 'blazer', 'coat', 'dress'], style={'base': {'columns': 4}, 'mobile': {'columns': 2}})]},
            'theme': {'accent': '#24473c', 'chrome': {'announcement': words('Free shipping this week', 'Diese Woche versandkostenfrei'), 'navigation': [
                {'id': 'atelier', 'label': words('Our atelier', 'Unser Atelier'), 'link': {'kind': 'page', 'target': 'our-atelier'}},
                {'id': 'lookbook', 'label': words('Lookbook', 'Lookbook'), 'link': {'kind': 'page', 'target': 'lookbook'}}]}},
            'seo': None, 'author': None, 'category': None}


def page(slug, english, german, blocks, kind='page'):
    return {'channel': 'default', 'slug': slug, 'title': words(english, german), 'kind': kind, 'status': 'published', 'starts_at': None,
            'content': {'blocks': blocks}, 'theme': {}, 'seo': None, 'author': None, 'category': None}


ATELIER = page('our-atelier', 'Our atelier', 'Unser Atelier', [
    section('welcome', 'hero', 'Our atelier', 'Unser Atelier', image='/media/demo/fashion/blazer.webp'),
    section('sidebyside', 'columns', cells=[{'id': 'left', 'span': {'base': 3}, 'blocks': [CRAFT]},
                                            {'id': 'right', 'span': {'base': 3}, 'blocks': [
                                                section('repairs', 'text', 'Repaired for free', 'Kostenlos repariert', rich=paragraph(
                                                    'Send us a loose seam and we sew it.', 'Schick uns eine lose Naht, wir nähen sie.'), style={'base': {'tone': 'muted'}})]}]),
    goods('coats', 'Cut and sewn here', 'Hier geschnitten und genäht', ['coat', 'blazer', 'skirt'])])
LOOKBOOK = page('lookbook', 'Spring lookbook', 'Frühjahrs-Lookbook', [
    section('cover', 'hero', 'Light layers for longer days', 'Leichte Lagen für längere Tage', image='/media/demo/fashion/shirt.webp',
            link={'kind': 'page', 'target': 'spring-sale', 'label': words('See the sale', 'Zum Sale')}),
    goods('layers', 'Start with these', 'Fang damit an', ['shirt', 'jeans', 'sneakers']),
    goods('staffpicks', 'Staff picks', 'Unsere Lieblinge', ['scarf'])], 'landing')


class Stage:
    """A private sandbox of the shop with the page app."""

    def __init__(self, shop, name):
        self.shop, self.id = shop, shop.call('/api/environments', {'name': name})['id']
        self.headers = {**shop.owner, 'x-tenant': self.id}
        self.call('/api/apps', consent({'builtIn': 'site_builder'}))

    def call(self, path, body=None, method=None):
        return self.shop.call(path, body, self.headers, method=method)

    def save(self, name, *versions):
        """Saves the versions of a page one after the other."""
        for revision, fields in enumerate(versions):
            self.call(SITE + 'actions/save_page', {'id': name, 'revision': revision, 'fields': fields})

    def label(self, name, revision, label):
        self.call(f'{SITE}entities/pages/{name}/history/{revision}/label', {'label': label}, 'PUT')


def spring(shop):
    """The sandbox most pictures of the designer show: a home page with named versions and two more pages."""
    stage = Stage(shop, 'Spring collection')
    winter = home('Winter coats are in', 'Die Wintermäntel sind da')
    winter['content']['blocks'].pop(2)
    stage.save('home', winter, home('New arrivals for spring', 'Neu im Frühjahr'), home('The spring collection is here', 'Die Frühjahrskollektion ist da'))
    stage.label('home', 1, 'Winter')
    stage.label('home', 3, 'Spring launch')
    stage.save('atelier', ATELIER)
    stage.save('lookbook', LOOKBOOK)
    return stage


def page_test(shop):
    """A sandbox in which the home page is about to be tested against a variant."""
    stage = Stage(shop, 'Home page test')
    first = home('The spring collection is here', 'Die Frühjahrskollektion ist da')
    second = {**copy.deepcopy(home('Six pieces for all of spring', 'Sechs Teile für das ganze Frühjahr')), 'slug': 'home-b', 'theme': {}}
    stage.save('home', first)
    stage.save('home_b', second)
    stage.call('/api/intelligence/experiment.create', {'approve': True, 'design': {
        'title': 'home vs home-b', 'locale': 'en-GB', 'channel': 'default', 'control': 'page:home', 'treatment': 'page:home-b', 'currency': 'EUR',
        'durationHours': 168, 'settlementDays': 14, 'minimumPerArm': 100, 'outcomeCapMinor': 10000, 'cupedTheta': 0}})
    return stage


def product_texts(shop):
    """A sandbox with three finished product texts and a page; the shop takes over only what somebody selects."""
    stage = Stage(shop, 'Product texts')
    for product, text in {'coat': 'A camel wool-blend coat with a tie belt. Falls to the knee and leaves room for a thick knit underneath.',
                          'knit': 'An oatmeal crew-neck knit with ribbed cuffs. Wash cold, dry flat.',
                          'sneakers': 'Low leather sneakers with a cushioned insole. Runs true to size.'}.items():
        edit = stage.call('/api/merchant/products/' + product)
        edit['translations']['en']['description'] = text
        stage.call('/api/merchant/products/' + product, edit, 'PUT')
    stage.save('atelier', ATELIER)
    return stage


def fit_advice(shop, stage):
    """An app of the shop with a form at the product, advice on the product page and a note in the checkout."""
    manifest = json.loads((ROOT / 'extensions/apps/assistant-examples/combined.json').read_text())
    advice, (entries,), (editor, shopper) = everywhere('Fit advice'), manifest['entities'], manifest['surfaces']
    manifest.update(id='fit_advice', version='1.0.0', name=advice)
    entries['label'], editor['label'], shopper['label'] = advice, everywhere('Maintain fit advice'), advice
    fields = {field['name']: field for field in entries['fields']}
    fields['title']['label'], fields['body']['label'], fields['segment']['label'] = map(everywhere, ('Headline', 'Advice', 'Fit'))
    fields['segment']['choices'] = [{'value': value, 'label': everywhere(label)} for value, label in (
        ('true', 'True to size'), ('small', 'Runs small'), ('large', 'Runs large'))]
    form, cards = (view['blocks'][0] for view in manifest['views'])
    form['title'], cards['title'] = everywhere('Maintain fit advice'), advice
    manifest['surfaces'].append({'id': 'exchange', 'location': 'checkout.summary', 'label': everywhere('Exchange promise'), 'uiPath': 'native/exchange', 'actions': []})
    manifest['views'].append({'id': 'exchange', 'layout': 'stack', 'blocks': [
        {'id': 'promise', 'kind': 'text', 'title': everywhere('Wrong size?'), 'text': everywhere('Exchange any piece within 30 days, free of charge.')}]})
    return shop.call('/api/developer/import', {'environment': stage.id, 'prompt': 'Fit advice for every product', 'summary': advice, 'manifest': manifest})


def workspace(shop, headers):
    """The personal start page of a member who has settled in."""
    area = lambda name, title, cards: {'id': name, 'name': title, 'cards': cards, 'pins': []}
    shop.call('/api/studio/workspace', {'revision': 0, 'data': {
        'areas': [area('business', 'Business', ['overview', 'orders', 'channels', 'environments']),
                  area('spring', 'Spring launch', ['design', 'productData', 'environments', 'knowledge'])],
        'active': 'business', 'setup': {'version': 1, 'state': 'dismissed', 'step': 'basics', 'reviewed': []},
        'goals': [{'id': 'france', 'title': 'Prepare the summer collection for our French shop', 'status': 'planned', 'taskId': None},
                  {'id': 'images', 'title': 'Describe every product image for screen readers', 'status': 'working', 'taskId': None}]}}, headers, method='PUT')


def open_shop(host, answers):
    shop = Shopkeeper(host, 'nordatelier-design', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    for person, basket in zip(BUYERS, ([('coat', 1), ('scarf', 1)], [('knit', 2)], [('bag', 1)], [('shirt', 1), ('trousers', 1)], [('sneakers', 1)])):
        shop.order(person, basket)
    designer = shop.person('Ella Norberg', 'admin')
    workspace(shop, shop.owner)
    scarf = shop.call('/api/merchant/products/scarf')
    scarf['commerce']['stock'] = 0
    shop.call('/api/merchant/products/scarf', scarf, method='PUT')
    # Later releases are compared with this record of the shop.
    shop.call('/api/releases', {})
    stage = spring(shop)
    tested = page_test(shop)
    app = fit_advice(shop, stage)
    return {'id': shop.id, 'members': {'owner': shop.login, 'designer': designer}, 'spring': stage.id, 'tested': tested.id,
            'texts': product_texts(shop).id, 'build': app['id']}
