#!/usr/bin/env python3
"""The owner and the operator move a shop between two installations in the browser: every step of the way in Studio and on the platform, in German, and nothing over the API.

Two installations with different keys run side by side (`testing/installation.py`). The owner freezes the shop with a code of the
second factor, loads the archive and lets go; the operator of the target sends the file, reads the arrival code and opens the shop.
A wrong opening code changes nothing. Both screens are checked with axe and on a narrow display. What a moved shop owes, and that
it goes on exactly once, is the subject of `shop_move.py`. Screenshots stay in `artifacts/shop-move-screens/`.
"""
import json
import os
import subprocess
import sys
import tempfile
import uuid
from concurrent.futures import ThreadPoolExecutor

from testing.business_records import Shop
from testing.https_front import HttpsFront
from testing.installation import Installation
from testing.moving_business import second_factor
from testing.runtime import ROOT, artifact_path, browser_driver

MARK = uuid.uuid4().hex[:8]
MOVING = f'atelier-{MARK}'
PASSWORD = 'Synthetic-screens-password-2026!'


def account(host, workspace, email):
    return host.call('/api/auth/register', {'workspaceId': workspace, 'workspaceName': workspace, 'name': 'Synthetic Owner', 'email': email, 'password': PASSWORD})


def public(name, key, folder, **settings):
    """An installation behind HTTPS; a browser gets a session at its public address only."""
    front = HttpsFront(folder)
    host = Installation(name, key, COMMERCE_PUBLIC_ORIGIN=front.origin, **settings)
    address = host.env['BIND_ADDR'].split(':')
    front.address, host.front = (address[0], int(address[1])), front
    return host


def main():
    with tempfile.TemporaryDirectory() as folder:
        source, target = public('leaving', '33' * 32, folder), public('reached', '44' * 32, folder)
        try:
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(Installation.install, (source, target)))
            scenario(source, target, folder)
        finally:
            for host in (source, target):
                host.remove()
                host.front.close()


def scenario(source, target, folder):
    email, there = f'{MOVING}@example.test', f'{MOVING}-owner@example.test'
    shop = Shop(source.call, MOVING, account(source, MOVING, email))
    article = shop.product('Drill of the atelier')
    shop.key('settings.read')
    shop.owner, codes = second_factor(source, shop.owner, PASSWORD)
    account(target, f'person-{MARK}', there)
    node, module = browser_driver()
    fixture = f'{folder}/fixture.json'
    with open(os.open(fixture, os.O_CREAT | os.O_WRONLY, 0o600), 'w') as handle:
        json.dump({'shop': MOVING, 'archive': f'{folder}/shop.veyndo-move', 'axe': str(ROOT / 'frontend/node_modules/axe-core/axe.min.js'),
                   'source': {'base': source.front.origin, 'email': email, 'password': PASSWORD, 'codes': codes},
                   'target': {'base': target.front.origin, 'email': there, 'password': PASSWORD, 'operator': target.operator_login}}, handle)
    subprocess.run([node, str(ROOT / 'scripts/testing/shop_move_screens.mjs')], cwd=ROOT, check=True, timeout=300,
                   env={**os.environ, 'BROWSER_MODULE': module, 'MOVE_FIXTURE': fixture,
                        'MOVE_ARTIFACTS': str(artifact_path('shop-move-screens/.keep').parent)})
    session = target.call('/api/auth/login', {'email': there, 'password': PASSWORD})
    owner = {'x-tenant': MOVING, 'Authorization': 'Bearer ' + session['token']}
    arrived = target.call('/api/shop-moves', headers=owner)
    assert arrived['status'] == 'active' and [step['kind'] for step in arrived['arrival']['steps']] == ['key', 'person'], arrived
    assert target.call(f'/api/merchant/products/{article}', headers=owner)['id'] == article
    assert source.call('/api/shop-moves', headers=shop.owner)['status'] == 'moved'
    source.call('/store-api/checkout/cart', {}, shop.public, 503)
    print('PASS an owner and an operator moved a shop in the browser: it is open at the target and locked at the source')


if __name__ == '__main__':
    sys.exit(main())
