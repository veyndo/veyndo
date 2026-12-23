#!/usr/bin/env python3
"""Two owners take over a new version of their business in Studio, decide what stays and take the release back, with nothing over the API.

Both shops run at an installation that received the business as files; each changed a page and the amount of a promotion. The first owner works in
German on a wide window with the mouse, reads that one place waits, keeps the own amount, releases, sees the new text in the storefront and takes the
release back again. The second one works in Spanish on a phone with the keyboard alone and goes from the first version to the third: the place and the
new version of the model wait, both are taken from the origin; then somebody buys and somebody else fills a cart, the review names both, and the
earlier version is on sale again. Every screen is checked with axe and may not scroll sideways. What the merge decides and that no record of value
changes is the subject of `business_upgrade.py`. Screenshots stay in `artifacts/business-upgrade-screens/`. Synthetic data only.
"""
import json
import os
import subprocess
import tempfile
import uuid
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from testing import business_files as files
from testing.https_front import public
from testing.installation import Installation, until
from testing.packaged_business import Gateway
from testing.runtime import ROOT, artifact_path, browser_driver
from testing.upgraded_business import HELMET, Heir, Origin

MARK = uuid.uuid4().hex[:8]
OWN_TEXT = {'de-DE': 'Bau, was du willst', 'en-GB': 'Build what you like', 'es-ES': 'Construye lo que quieras'}
PEOPLE = {
    'mouse': {'locale': 'de-DE', 'width': 1280, 'version': '2.0.0'},
    'keyboard': {'locale': 'es-ES', 'width': 375, 'version': '3.0.0'},
}


def archive(package, folder, version):
    path = Path(folder) / f'bench-day-{version}.zip'
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_DEFLATED) as write:
        for name, text in package.items():
            write.writestr(f'bench-day/{name}', text)
    return str(path)


def person(target, heir, hand, step, **given):
    """One owner at the screen; the browser script checks what it reads and does everything by hand."""
    node, module = browser_driver()
    fixture = {'base': target.front.origin, 'shop': heir.shop.id, 'email': f'{heir.shop.id}@example.test', 'password': 'Synthetic-records-password-2026!',
               'axe': str(ROOT / 'frontend/node_modules/axe-core/axe.min.js'), 'hand': hand, 'step': step, 'helmet': heir.shop.products[1],
               **PEOPLE[hand], **given}
    subprocess.run([node, str(ROOT / 'scripts/testing/business_upgrade_screens.mjs')], cwd=ROOT, check=True, timeout=400,
                   env={**os.environ, 'BROWSER_MODULE': module, 'UPGRADE_FIXTURE': json.dumps(fixture),
                        'UPGRADE_ARTIFACTS': str(artifact_path('business-upgrade-screens/.keep').parent)})


def version(heir):
    [known] = heir.shop.req('/api/business-packages', headers=heir.shop.owner)['businesses']
    return known['version']


def keeps_the_amount(target, heir, packages):
    """One place waits and stays as the shop has it; the release goes back with the values of the app."""
    person(target, heir, 'mouse', 'take', archive=packages['2.0.0'], text=HELMET['de-DE'], waits=1)
    assert (version(heir), heir.saves()) == ('2.0.0', 7) and heir.page(heir.shop.owner)['content']['blocks'][0]['text']['de-DE'] == OWN_TEXT['de-DE']
    order = heir.buy('place', 'helmet', 'member')
    until('the flows', lambda: target.sql(f"SELECT count(*) FROM flow_jobs WHERE tenant='{heir.shop.id}' AND flow='tag_workshop' AND state='completed'") != '0')
    heir.note('attic', place='Under the roof')
    cart = heir.cart('place', 'helmet', 'member')
    person(target, heir, 'mouse', 'back', text=HELMET['de-DE'])
    assert (version(heir), heir.saves()) == ('1.0.0', 7)
    assert heir.shop.place(cart, uuid.uuid4().hex) != order
    print('PASS an owner took a new version over, kept the own amount and page and took the release back, in German with the mouse', flush=True)


def takes_the_model(target, heir, packages):
    """The amount and the new version of the model are taken from the origin; the way back names who bought and whose cart is open."""
    before = heir.sold()['version']
    person(target, heir, 'keyboard', 'take', archive=packages['3.0.0'], text=HELMET['es-ES'], waits=2)
    assert (version(heir), heir.saves(), before, heir.sold()['version']) == ('3.0.0', 6, '1.0.0', '2.0.0')
    order = heir.buy('place', 'helmet')
    heir.cart('place', 'helmet')
    person(target, heir, 'keyboard', 'back', text=HELMET['es-ES'])
    assert (version(heir), heir.saves(), heir.sold()['version']) == ('1.0.0', 7, '1.0.0')
    agreed = heir.shop.req(f'/api/merchant/orders/{order}/projection', headers=heir.shop.owner)['agreement']['modelLockId']
    assert agreed.endswith('@2.0.0'), agreed
    print('PASS an owner took the third version over with the keyboard alone on a phone, in Spanish, and sold the first one again after it', flush=True)


def main():
    gateways, publisher = [Gateway(), Gateway()], files.Publisher('werkstatt', '2026')
    with tempfile.TemporaryDirectory() as folder:
        source = Installation('writing', '88' * 32, APP_SERVICES=gateways[0].services())
        # The storefront of a shop is reached by its id here, not by a domain of its own.
        target = public('renewing', '99' * 32, folder, SHOP_DOMAIN_SUFFIX='', APP_SERVICES=gateways[1].services(),
                        APP_PUBLISHERS=json.dumps({publisher.name: {publisher.key_id: publisher.public}}))
        try:
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(Installation.install, (source, target)))
            origin, packages = Origin(source.call, f'origin-{MARK}'), {}
            for number, improve in (('1.0.0', None), ('2.0.0', origin.improve), ('3.0.0', origin.reshape)):
                if improve:
                    improve()
                packages[number] = origin.pack(publisher, number)
            source.stop()
            archives = {number: archive(package, folder, number) for number, package in packages.items()}
            for hand, use in (('mouse', keeps_the_amount), ('keyboard', takes_the_model)):
                heir = Heir(target, f'{hand}-{MARK}', origin.products, main=PEOPLE[hand]['locale'])
                heir.adopt(packages['1.0.0'], OWN_TEXT, 7)
                use(target, heir, archives)
        finally:
            for host in (source, target):
                host.remove()
            target.front.close()
            for gateway in gateways:
                gateway.close()
    print('PASS business upgrade screens')


if __name__ == '__main__':
    main()
