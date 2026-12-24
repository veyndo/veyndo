#!/usr/bin/env python3
"""Two owners take a business from one installation to another in Studio: nothing over the API, in German, on a wide and a narrow window, while a third reads it in English.

The first one names the business, looks at every part, decides about prices and texts and downloads the files. The suite unpacks the archive with
another reader, signs the folder as the publisher and packs it into a repository of its own. The second one chooses that archive, reads who signed
it, agrees to every permission, contract, page source and price, states a value of the own shop, imports into a new sandbox and releases it. A changed
file and a missing approval are explained on the screen and write nothing. The page made with Glass is built from there, measured by the page verifier
and put online. The third owner reads the same review before the installation has a page verifier. All screens are checked with axe. What a package
may hold, and that it is sold at its price, is the subject of `business_package.py`. Screenshots stay in `artifacts/business-package-screens/`. Synthetic data only.
"""
import json
import os
import secrets
import subprocess
import tempfile
import uuid
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from testing import business_files as files
from testing import business_pages
from testing.app_approval import consent
from testing.business_records import Shop
from testing.https_front import public
from testing.installation import Installation
from testing.moving_business import measure
from testing.packaged_business import MODEL, UNITS, Gateway, Workshop, bell
from testing.runtime import ROOT, artifact_path, browser_driver

MARK = uuid.uuid4().hex[:8]
PASSWORD = 'Synthetic-screens-password-2026!'


def account(host, name):
    return host.call('/api/auth/register', {'workspaceId': name, 'workspaceName': name, 'name': 'Synthetic Owner', 'email': f'{name}@example.test',
                                            'password': PASSWORD})


def received(host, name, main):
    """A shop of this main language with the apps the business needs."""
    shop = Shop(host.call, name, account(host, name))
    host.call('/api/apps', consent({'manifest': bell()}), shop.owner)
    host.call('/api/apps', consent({'builtIn': 'site_builder'}), shop.owner)
    settings = host.call('/api/merchant/commerce', headers=shop.owner)
    settings['data']['mainLocale'] = main
    host.call('/api/merchant/commerce', settings, shop.owner, method='PUT')
    return shop


def with_a_page(host, shop):
    """A storefront page somebody wrote for the business, online after its own measurement."""
    model = f'{MODEL}@1.0.0'
    business_pages.may_act(host, shop)
    operations = business_pages.build(host, shop, model, 'storefront')['run']['checks']['mandatoryOperations']
    written = business_pages.write(host, shop, model, 'storefront', operations, business_pages.APP % 'at the bench')
    business_pages.put_online(host, shop, {'storefront': written})


def repacked(archive, publisher, target):
    """The archive as a compressed one of a repository around the signed folder."""
    with zipfile.ZipFile(archive) as read:
        assert read.testzip() is None
        unpacked = {name: read.read(name).decode() for name in read.namelist()}
    head = files.value(unpacked[files.HEAD])
    assert {unit['file'] for unit in head['units']} | {files.HEAD} == set(unpacked), sorted(unpacked)
    signed = publisher.sign(unpacked)
    with zipfile.ZipFile(target, 'w', zipfile.ZIP_DEFLATED) as write:
        write.writestr('repository/README.md', '# A business\n')
        for name, text in signed.items():
            write.writestr(f'repository/bench-day/{name}', text)
    return signed


def main():
    gateways = [Gateway(), Gateway()]
    publisher = files.Publisher('werkstatt', '2026')
    with tempfile.TemporaryDirectory() as folder:
        source = public('drawing', '77' * 32, folder, APP_SERVICES=gateways[0].services())
        target = public('adopting', '88' * 32, folder, APP_SERVICES=gateways[1].services(), GLASS_QA_SIGNING_KEY='',
                        APP_PUBLISHERS=json.dumps({publisher.name: {publisher.key_id: publisher.public}}))
        try:
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(Installation.install, (source, target)))
            scenario(source, target, publisher, Path(folder))
        finally:
            for host in (source, target):
                host.remove()
                host.front.close()
            for gateway in gateways:
                gateway.close()


def scenario(source, target, publisher, folder):
    first, second, third = f'workshop-{MARK}', f'receiver-{MARK}', f'reader-{MARK}'
    with_a_page(source, Workshop(source.call, first, account(source, first)))
    receiver = received(target, second, 'de-DE')
    business_pages.may_act(target, receiver)
    received(target, third, 'en-GB')
    node, module = browser_driver()
    fixture = {'archive': str(folder / 'packed.zip'), 'signed': str(folder / 'signed.zip'), 'changed': str(folder / 'changed'),
               'axe': str(ROOT / 'frontend/node_modules/axe-core/axe.min.js'), 'password': PASSWORD, 'mail': f'office-{MARK}@example.test',
               'source': {'base': source.front.origin, 'shop': first}, 'target': {'base': target.front.origin, 'shop': second},
               'reader': {'base': target.front.origin, 'shop': third}}

    def person(step):
        subprocess.run([node, str(ROOT / 'scripts/testing/business_package_screens.mjs')], cwd=ROOT, check=True, timeout=300,
                       env={**os.environ, 'BROWSER_MODULE': module, 'PACKAGE_STEP': step, 'PACKAGE_FIXTURE': json.dumps(fixture),
                            'PACKAGE_ARTIFACTS': str(artifact_path('business-package-screens/.keep').parent)})

    person('pack')
    signed = repacked(fixture['archive'], publisher, fixture['signed'])
    source.stop()
    changed = Path(fixture['changed'])
    for name, text in signed.items():
        place = changed / name
        place.parent.mkdir(parents=True, exist_ok=True)
        place.write_text(text.replace('60', '61') if name.startswith('products/') else text)
    person('read')
    target.stop()
    target.env['GLASS_QA_SIGNING_KEY'] = secrets.token_hex(32)
    target.start()
    person('take')
    listed = target.call('/api/business-packages', headers=receiver.owner)['businesses']
    assert listed == [{'publisher': 'werkstatt', 'name': 'bench-day', 'version': '1.0.0', 'digest': files.digest(files.value(signed[files.HEAD]))}], listed
    [release] = [one for one in target.call('/api/environments', headers=receiver.owner)['releases'] if one['environment']]
    assert UNITS < set(release['selections']), release
    assert len(measure(target, second)) == 1
    person('online')
    assert target.call('/store-api/commerce/glass/active?surface=storefront', headers=receiver.public)['active'] is True
    print('PASS two owners took a business from one installation to another in Studio, and the shop there sells it')


if __name__ == '__main__':
    main()
