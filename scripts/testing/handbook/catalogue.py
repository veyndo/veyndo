"""Nord Atelier while it works on its catalogue: products, variants, media, categories, imports."""
import json
import subprocess
import time
import uuid

from testing.handbook.people import BUYERS, COMPANY, Shopkeeper
from testing.runtime import ROOT

CATALOGUE = True
FASHION = ROOT / 'frontend/public/media/demo/fashion'
# Product number, stock and price of each main product of the demo catalogue.
RANGE = {'bag': ('NA-7010', 14, 169), 'blazer': ('NA-2110', 22, 179), 'coat': ('NA-2040', 26, 249), 'dress': ('NA-3020', 9, 159),
         'jeans': ('NA-4015', 41, 109), 'knit': ('NA-5030', 3, 119), 'scarf': ('NA-7025', 37, 59), 'shirt': ('NA-5110', 28, 89),
         'skirt': ('NA-4060', 0, 99), 'sneakers': ('NA-8005', 19, 139), 'tee': ('NA-5200', 64, 39), 'trousers': ('NA-4030', 17, 129)}
BASKETS = [[('coat', 1), ('scarf', 1)], [('knit', 2)], [('bag', 1)], [('shirt', 1), ('trousers', 1)], [('sneakers', 1)], [('dress', 1), ('scarf', 2)]]
COAT = {
    'en': ('Harbor Wool Coat', 'A camel wool-blend coat with a tie belt and a relaxed knee-length silhouette.',
           ['Made for the walk along the harbour: dense wool keeps the wind out, the wide lapel closes up to the chin.',
            ['Double-faced wool blend, lined sleeves', 'Two slanted pockets, deep enough for gloves', 'Tie belt with loops at the waist']]),
    'de': ('Harbor Wollmantel', 'Ein camelfarbener Wollmix-Mantel mit Bindegürtel und entspannter, knielanger Silhouette.',
           ['Gemacht für den Weg am Hafen: Dichte Wolle hält den Wind ab, das breite Revers schließt bis zum Kinn.',
            ['Doubleface-Wollmischung, gefütterte Ärmel', 'Zwei schräge Taschen, tief genug für Handschuhe', 'Bindegürtel mit Schlaufen in der Taille']]),
    'fr': ('Manteau en laine Harbor', 'Un manteau camel en laine mélangée avec ceinture à nouer et coupe décontractée jusqu’au genou.',
           ['Pensé pour la promenade au port : la laine dense coupe le vent, le large revers se ferme jusqu’au menton.',
            ['Laine mélangée double face, manches doublées', 'Deux poches obliques, assez profondes pour des gants', 'Ceinture à nouer avec passants à la taille']])}
REVIEWS = [('Clara Winter', 5, 'Warm without being heavy', 'I wore it on the ferry in December and did not need a second layer. The belt stays where I tie it.', True),
           ('Jonas Keller', 4, 'Good cut, long sleeves', 'My sister wears an M and the sleeves cover her hands. The colour matches the pictures.', True),
           ('Noemi Costa', 5, 'The pockets are deep', 'Phone, keys and gloves fit in one of them. I would like a navy version.', False)]


def open_shop(host, answers):
    shop = Shopkeeper(host, 'nordatelier-catalogue', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    for person, basket in zip(BUYERS, BASKETS):
        shop.order(person, basket)
    shelves = categories(shop)
    channels(shop)
    for product, (number, stock, price) in RANGE.items():
        edit(shop, product, lambda draft: (draft['catalog'].update(productNumber=number), draft['commerce'].update(stock=stock, price=price)))
    coat(shop, shelves)
    history(shop)
    reviews(shop)
    stool = furniture(shop, shelves)
    imports(shop, shelves)
    return {'id': shop.id, 'members': {'owner': shop.login, 'evening': shop.person('Jonas Weber', 'admin')},
            'stool': stool, 'sandbox': sandbox(shop)}


def known_id(name):
    """The same ID in every run, because lists sort by it."""
    return str(uuid.uuid5(uuid.NAMESPACE_URL, name))


def edit(shop, product, change):
    """Changes a product as the editor saves it: the whole document with the revision that was read."""
    draft = shop.call(f'/api/merchant/products/{product}')
    change(draft)
    kept = {key: draft[key] for key in ('revision', 'contentRevision', 'catalog', 'commerce', 'extra', 'translations')}
    return shop.call(f'/api/merchant/products/{product}', kept, method='PUT')


def upload(shop, product, name, mime, content, public=True):
    """A file of a product: uploaded privately and then published, as in the media and download sections."""
    mark = uuid.uuid4().hex
    fields = ''.join(f'--{mark}\r\nContent-Disposition: form-data; name="{key}"\r\n\r\n{value}\r\n'
                     for key, value in {'kind': 'attachment', 'title': json.dumps({'en': name})}.items())
    file = f'--{mark}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: {mime}\r\n\r\n'
    asset = shop.call(f'/api/merchant/products/{product}/assets', (fields + file).encode() + content + f'\r\n--{mark}--\r\n'.encode(),
                      {**shop.owner, 'Content-Type': f'multipart/form-data; boundary={mark}'})
    if public:
        shop.call(f"/api/merchant/assets/{asset['id']}", {'digest': asset['digest'], 'public': True}, method='PUT')
    return {'id': asset['id'], 'url': f"/store-api/assets/{asset['id']}?shop={shop.id}"}


def categories(shop):
    """Sub-categories below the ones of the demo catalogue, by their English name."""
    known = {row['data']['translations']['en']['name']: row['id'] for row in shop.call('/api/merchant/categories')['elements']}
    for position, (parent, en, de, fr, visible) in enumerate([
            ('Outerwear', 'Coats', 'Mäntel', 'Manteaux', False), ('Outerwear', 'Blazers', 'Blazer', 'Blazers', False),
            ('Accessories', 'Scarves', 'Schals', 'Écharpes', False), ('Accessories', 'Bags', 'Taschen', 'Sacs', False),
            ('Catalog', 'Home', 'Zuhause', 'Maison', False), ('Home', 'Small gifts', 'Kleine Geschenke', 'Petits cadeaux', True)]):
        about = 'Presents up to 60 euros, wrapped on request.' if en == 'Small gifts' else None
        names = {'en': {'name': en, 'description': about, 'slug': en.lower().replace(' ', '-')},
                 'de': {'name': de, 'description': None, 'slug': None}, 'fr': {'name': fr, 'description': None, 'slug': None}}
        known[en] = shop.call('/api/merchant/categories', {'revision': None, 'parentId': known[parent], 'position': position + 1, 'data': {
            'active': True, 'visible': visible, 'type': 'page', 'translations': names}})['id']
    return known


def channels(shop):
    for channel, name, kind, active in (('wholesale', 'Wholesale catalogue', 'headless', True), ('popup', 'Pop-up store Hamburg', 'storefront', False)):
        shop.call(f'/api/automation/channels/{channel}', {'id': channel, 'revision': 0, 'data': {
            'name': {'en-GB': name}, 'kind': kind, 'active': active, 'visibility': 'private', 'locales': ['en-GB', 'de-DE'], 'productIds': []}}, method='PUT')


def detail(crop):
    """A part of the coat's studio picture as a JPEG."""
    return subprocess.run(['ffmpeg', '-loglevel', 'error', '-i', str(FASHION / 'coat.webp'), '-vf', f'crop={crop},scale=1000:1000:flags=lanczos',
                           '-q:v', '3', '-f', 'mjpeg', '-'], check=True, capture_output=True).stdout


def coat(shop, shelves):
    """The product most pictures open: every section of its editor has something to show."""
    views = [{**upload(shop, 'coat', name, 'image/jpeg', detail(crop)), 'view': view, 'alt': {'en': view}} for name, view, crop in (
        ('coat-lapel.jpg', 'Lapel', '400:400:330:40'), ('coat-belt.jpg', 'Tie belt', '400:400:360:330'), ('coat-pocket.jpg', 'Pocket', '300:300:310:360'))]
    for title, lines in (('Wool care guide', ['Air the coat after wearing, brush it once a week.', 'Dry clean only.']),
                         ('Size chart coats', ['S: chest 88 cm', 'M: chest 92 cm', 'L: chest 98 cm'])):
        upload(shop, 'coat', title.lower().replace(' ', '-') + '.pdf', 'application/pdf', sheet(title, lines), title != 'Size chart coats')

    def change(draft):
        draft['commerce']['media'] = [{**draft['commerce']['media'][0], 'view': 'Front', 'alt': {'en': 'Front'}}, *views]
        draft['commerce'].update(listPrice=299, properties={'brand': 'Nord Atelier', 'color': 'camel', 'material': 'wool-blend'})
        draft['catalog'].update(categoryIds=[shelves['Outerwear'], shelves['Coats']], salesChannelIds=['default', 'wholesale'])
        for language, (name, short, _) in COAT.items():
            draft['translations'][language] = {'name': name, 'description': short}
        draft['extra'].update(
            richDescription={language: [{'type': 'document', 'doc': text(*rich)}] for language, (_, _, rich) in COAT.items()},
            crossSelling=['scarf', 'bag', 'knit'], automation={'weight': 1.4, 'length': 104},
            specifications={'en': {'Fit': 'Relaxed, knee length', 'Lining': 'Cupro', 'Care': 'Dry clean only'},
                            'de': {'Passform': 'Locker, knielang', 'Futter': 'Cupro', 'Pflege': 'Nur chemisch reinigen'}},
            seo={'en': {'title': 'Harbor Wool Coat in camel | Nord Atelier', 'slug': 'camel-wool-coat',
                        'description': 'Knee-length camel coat in a dense wool blend, with a tie belt and deep pockets. Sizes S to XL.'}})
        draft['extra'].setdefault('optionValues', {})['size'] = {size: {'en': name, 'de': name} for size, name in (('S', 'Small'), ('M', 'Medium'), ('L', 'Large'), ('XL', 'Extra large'))}

    edit(shop, 'coat', change)
    for size, stock in (('S', 12), ('L', 7)):
        edit(shop, f'coat-{size.lower()}', lambda draft: (draft['catalog'].update(productNumber=f'NA-2040-{size}'), draft['commerce'].update(stock=stock)))
    large = shop.call('/api/merchant/products/coat-l')
    large['catalog'].update(productNumber='NA-2040-XL', options={'color': 'camel', 'size': 'XL'})
    large['commerce'].update(stock=4, price=259)
    shop.call('/api/merchant/products', {'id': known_id('coat-xl'), 'revision': 0, **{key: large[key] for key in ('catalog', 'commerce', 'extra', 'translations')}})


def text(paragraph, points):
    words = lambda value: {'type': 'paragraph', 'content': [{'type': 'text', 'text': value}]}
    return {'type': 'doc', 'content': [words(paragraph), {'type': 'bulletList', 'content': [{'type': 'listItem', 'content': [words(point)]} for point in points]}]}


def sheet(title, lines):
    """A one-page PDF with a heading and a few lines."""
    drawn = f'BT /F1 22 Tf 60 760 Td ({title}) Tj /F1 12 Tf ' + ' '.join(f'0 -26 Td ({line}) Tj' for line in lines) + ' ET'
    objects = ['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>',
               '<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>',
               f'<</Length {len(drawn)}>>stream\n{drawn}\nendstream', '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>']
    return ('%PDF-1.4\n' + ''.join(f'{number} 0 obj{body}endobj\n' for number, body in enumerate(objects, 1)) + 'trailer<</Root 1 0 R>>\n%%EOF').encode()


def history(shop):
    """Two saved versions of the scarf; the second one is what somebody wants to take back."""
    edit(shop, 'scarf', lambda draft: draft['translations']['en'].update(description='A soft wool scarf in warm gray, long enough to wrap twice.'))
    edit(shop, 'scarf', lambda draft: (draft['translations']['en'].update(description='Scarf, gray.'), draft['commerce'].update(price=49)))


def reviews(shop):
    for author, rating, title, content, published in REVIEWS:
        visitor = {**shop.public, 'sw-context-token': shop.call('/store-api/checkout/cart', {}, shop.public)['token']}
        written = shop.call('/store-api/product/coat/reviews', {'author': author, 'rating': rating, 'title': title, 'content': content}, visitor)
        if published:
            shop.call(f"/api/merchant/reviews/{written['id']}", {'approved': True}, method='PUT')


def furniture(shop, shelves):
    """A stool with a 3D model: the oak one, and a wider blue one as its variant."""
    def article(number, options, parent, stock):
        return {'id': known_id(number), 'revision': 0, 'extra': {'priceCurrency': 'EUR'},
                'catalog': {'active': True, 'parentId': parent, 'productNumber': number, 'options': options, 'categoryIds': [shelves['Home']]},
                'commerce': {'price': 129, 'taxRate': 19, 'stock': stock, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 4,
                             'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {'material': 'oak'}},
                'translations': {'en': {'name': 'Atelier Stool', 'description': 'A solid stool for the hallway, in oiled oak or in ocean blue.'},
                                 'de': {'name': 'Atelier Hocker', 'description': 'Ein massiver Hocker für den Flur, in geölter Eiche oder in Ozeanblau.'}}}

    def model(product, file, material):
        asset = upload(shop, product, file, 'model/gltf-binary', (ROOT / 'fixtures/media' / file).read_bytes())
        return [{**asset, 'type': 'model', 'view': 'Atelier Stool', 'modelVariant': material, 'alt': {'en': f'Atelier Stool in {material.lower()}'},
                 'caption': {'en': 'Turn it to see the legs.'}}]

    stool = shop.call('/api/merchant/products', article('NA-9100', {'color': 'oak'}, None, 11))['id']
    blue = shop.call('/api/merchant/products', article('NA-9100-B', {'color': 'ocean'}, stool, 6))['id']
    edit(shop, stool, lambda draft: (draft['commerce'].update(media=model(stool, '3d-stool.glb', 'Oak')),
                                     draft['extra'].update(optionValues={'color': {'oak': {'en': 'Oak'}, 'ocean': {'en': 'Ocean'}}})))
    edit(shop, blue, lambda draft: draft['commerce'].update(media=model(blue, '3d-stool-wide.glb', 'Ocean')))
    return {'oak': stool, 'ocean': blue}


def imports(shop, shelves):
    """A cancelled import and one that waits for its publication with three rejected rows; two articles of an earlier delivery are still inactive."""
    def row(name, number, price, shelf, active=True):
        return {'id': known_id(number), 'extra': {}, 'translations': {'en': {'name': name, 'description': f'{name} from the spring delivery.'}},
                'catalog': {'active': active, 'productNumber': number, 'categoryIds': [shelf]},
                'commerce': {'price': price, 'taxRate': 19, 'stock': 20, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None, 'deliveryDays': 3,
                             'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}}}

    def job(source, rows):
        made = shop.call('/api/merchant/catalog-imports', {'source': source})['id']
        shop.call(f'/api/merchant/catalog-imports/{made}/rows', {'offset': 0, 'rows': rows})
        shop.call(f'/api/merchant/catalog-imports/{made}/validate', {})
        reach(shop, made, 'prepared')
        return made

    shelf = shelves['Accessories']
    for draft in (row('Merino Beanie', 'NA-7110', 35, shelf, False), row('Wool Gloves', 'NA-7155', 45, shelf, False)):
        shop.call('/api/merchant/products', {**draft, 'revision': 0})
    goods = [(f'{colour} {thing}', price) for thing, price in (('Silk Twill Scarf', 79), ('Leather Belt', 55), ('Ribbed Socks', 14), ('Canvas Tote', 29))
             for colour in ('Oat', 'Ink', 'Moss', 'Clay', 'Rust', 'Chalk')]
    rows = [row(name, f'NA-72{place:02}', price, shelf) for place, (name, price) in enumerate(goods)]
    shop.call(f"/api/merchant/catalog-imports/{job('spring-accessories-draft.json', rows[:6])}/cancel", {})
    rows[4]['catalog']['productNumber'] = 'NA-2040'
    rows[11]['catalog']['categoryIds'] = ['spring-looks']
    rows[17]['translations']['en']['name'] = None
    job('spring-accessories.ndjson', rows)


def reach(shop, job, state):
    for _ in range(200):
        if shop.call(f'/api/merchant/catalog-imports/{job}')['state'] == state:
            return
        time.sleep(0.2)
    raise AssertionError(f'The import did not become {state}')


def sandbox(shop):
    """A private copy of the shop with products from a supplier's CSV that nobody has published."""
    stage = shop.call('/api/environments', {'name': 'Spring collection'})['id']
    inside = {**shop.owner, 'x-tenant': stage}
    source = ('name,price,description,productNumber\n"Wool care brush",24.00,"Beech wood with natural bristles, lifts lint without pulling the fibres.",CARE-01\n'
              '"Cedar hanger set",32.00,"Three hangers of cedar wood, wide at the shoulder.",CARE-02\n')
    prepared = shop.call('/api/merchant/catalog/intake', {'mode': 'csv', 'source': source, 'count': 3}, inside)
    for draft in prepared['drafts']:
        shop.call('/api/merchant/catalog/intake/save', {
            'id': known_id(draft['productNumber']), 'approve': True, 'settingsRevision': prepared['settingsRevision'], 'mainLocale': prepared['mainLocale'],
            'currency': prepared['currency'], 'taxRate': 19, 'demo': False, 'draft': draft}, inside)
    return stage
