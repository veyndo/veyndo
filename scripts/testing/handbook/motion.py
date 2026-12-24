"""Nord Atelier with pages that move: a launch page, a lookbook, a seasonal campaign and a brand story from the templates of the shop designer, live and in a private sandbox."""
import json
import os
import subprocess

from testing.app_approval import consent
from testing.handbook.people import COMPANY, Shopkeeper
from testing.runtime import ROOT

CATALOGUE = True
# The template of each page and the products it shows first.
PAGES = {'launch': ['coat', 'blazer', 'bag'], 'lookbook': ['blazer', 'trousers', 'bag'], 'season': ['knit', 'scarf', 'sneakers', 'skirt'],
         'brand': ['bag', 'dress', 'shirt']}
# Where the products of the look are on its picture, in percent.
HOTSPOTS = {'blazer': (42, 34), 'trousers': (51, 82), 'bag': (73, 66)}


def templates(products):
    """The pages the designer creates from its templates; its own module fills them, bundled for Node the way the frontend is built."""
    source = '''import { templatePage } from "./extensions/apps/site-builder/cinematic/templates";
        const { pages, products } = JSON.parse(process.env.TEMPLATE_INPUT);
        const shown = (first) => [...first.map((id) => products.find((p) => p.id === id)), ...products.filter((p) => !first.includes(p.id))];
        console.log(JSON.stringify(Object.entries(pages).map(([name, first]) => templatePage(name, {
            products: shown(first), locales: ["en-GB"], mainLocale: "en-GB", channel: "default", now: Date.now() }))));'''
    environment = {**os.environ, 'NODE_PATH': str(ROOT / 'frontend/node_modules')}
    bundle = subprocess.run([str(ROOT / 'frontend/node_modules/.bin/esbuild'), '--bundle', '--platform=node', '--format=esm', '--jsx=automatic', '--loader=ts'],
                            input=source, cwd=ROOT, env=environment, check=True, capture_output=True, text=True).stdout
    pages = subprocess.check_output(['node', '--input-type=module'], input=bundle, text=True,
                                    env={**os.environ, 'TEMPLATE_INPUT': json.dumps({'pages': PAGES, 'products': products})})
    return dict(zip(PAGES, json.loads(pages)))


def section(page, element):
    return next(block for block in page['content']['blocks'] if block['part']['id'] == f'cinema-{element}')


def open_shop(host, answers):
    shop = Shopkeeper(host, 'nordatelier-motion', 'Nord Atelier', 'Mara Lindqvist')
    shop.call('/api/settings/master-data', {'revision': 0, 'data': COMPANY}, method='PUT')
    sandbox = shop.call('/api/environments', {'name': 'Winter edit'})['id']
    private = {**shop.owner, 'x-tenant': sandbox}
    shop.call('/api/apps', consent({'builtIn': 'site_builder'}), private)

    def save(name, page):
        fields = {key: value for key, value in page.items() if key not in ('id', 'revision')}
        shop.call('/api/apps/site_builder/actions/save_page', {'id': name, 'revision': 0, 'fields': {**fields, 'slug': name, 'status': 'published'}}, private)

    pages = templates(shop.call('/api/merchant/site/context?channel=default', headers=private)['catalogue']['elements'])
    for spot in section(pages['lookbook'], 'lookbook')['part']['config']['hotspots']:
        spot['x'], spot['y'] = HOTSPOTS[spot['productId']]
    for name, page in pages.items():
        save(name, page)
    changes = shop.call(f'/api/environments/{sandbox}/diff')['changes']
    shop.call(f'/api/environments/{sandbox}/release', {'approve': True, 'selections': [{key: change[key] for key in ('key', 'digest')} for change in changes]})
    unfinished(shop, private, pages, save)
    return {'id': shop.id, 'members': {'owner': shop.login}, 'sandbox': sandbox}


def unfinished(shop, private, pages, save):
    """What waits in the sandbox only: a home page of ordinary sections and a campaign whose motion and quote still need work."""
    save('home', {'channel': 'default', 'title': {'en-GB': 'Home'}, 'kind': 'landing', 'starts_at': None, 'theme': {}, 'seo': None, 'author': None, 'category': None,
                  'content': {'blocks': [
                      {'id': 'opening', 'kind': 'hero', 'text': {'en-GB': 'The winter collection is here'}, 'image': '/media/demo/fashion/coat.webp',
                       'link': {'kind': 'product', 'target': 'coat', 'label': {'en-GB': 'See the coat'}}},
                      {'id': 'favourites', 'kind': 'products', 'text': {'en-GB': 'Winter favourites'}, 'products': ['knit', 'scarf', 'blazer'], 'productMode': 'selected'}]}})
    commands = [
        {'op': 'setStyle', 'target': section(pages['season'], 'hero')['id'], 'breakpoint': 'base',
         'style': {'scroll': {'start': 0, 'end': 40, 'from': {'opacity': 0, 'blur': 16}, 'to': {}}}},
        {'op': 'insertSection', 'at': 3, 'block': section(pages['brand'], 'quote')},
        {'op': 'insertSection', 'at': 6, 'block': {'id': 'favourites', 'kind': 'products', 'text': {'en-GB': 'Winter favourites'},
                                                   'products': ['knit', 'scarf', 'blazer'], 'productMode': 'selected',
                                                   'style': {'base': {'scroll': {'start': 0, 'end': 45, 'from': {'opacity': 0, 'x': -320}, 'to': {}}}}}}]
    shop.call('/api/merchant/site/commands', {'id': 'season', 'revision': 1, 'commands': commands}, private)
