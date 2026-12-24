#!/usr/bin/env python3
"""A business leaves one installation as signed files in a Git repository and is sold at another one that has only the files and the public key of its publisher.

Two installations with restricted logins, enforced scopes and databases of their own differ in every key. The source is packed over HTTP, MCP and the
command-line client, switched off, and never reached again; no process of the suite reaches another machine, so no AI provider answers either. The target
checks the files, shows every permission, price and address, imports them into a private sandbox and releases it; a buyer takes the combined offer in Chromium
at the price from the files. Whatever is not signed, not released, not stated or not approved leaves the database of the target as it was, and calls nobody.
Pages made with Glass arrive as what somebody wrote for them; the target builds and measures them itself once it has a page verifier.
`testing/business_files.py` reads, changes and signs the files apart from the Rust code. Synthetic data only.
"""
import base64
import json
import os
import secrets
import subprocess
import sys
import tempfile
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from testing import business_files as files
from testing import business_pages, offline
from testing.app_approval import consent
from testing.business_records import Shop
from testing.installation import BINARY, Installation, until
from testing.packaged_business import DESK, FIXED, MODEL, OFFER, PORT, UNITS, Gateway, Workshop, bell, desk, goods, noted, notes, words
from testing.runtime import ROOT, artifact_path, browser_driver

CLIENT = ROOT / 'sdks/cli/target/debug/veyndo'
MARK = uuid.uuid4().hex[:8]
PACKAGES = '/api/business-packages'
NOTES = 'app:workshop_notes'
PARTS = UNITS | {f'app:{DESK}'}
CARD = {'title': words('A day at the bench', 'Ein Tag an der Werkbank', 'Un día en el banco', 'Une journée à l’établi'),
        'description': words('Place, helmet and access', 'Platz, Helm und Zugang', 'Sitio, casco y acceso', 'Place, casque et accès'), 'license': 'CC-BY-4.0'}
OWN = {'mail': f'office-{MARK}@example.test', 'webhook': f'https://own-{MARK}.example.test/bell'}
# What the workers of a server write on their own: the index of knowledge keeps trying without a model server, leases change with time, and the
# counters of requests count refused requests too.
OWN_TIME = ('embedding_jobs', 'embedding_turns', 'embedding_generations', 'knowledge_index_status', 'knowledge_index_error_deltas',
            'vector_index_queue', 'resource_leases', 'channel_metrics', 'channel_metrics_hourly')
ROWS = f"""
CREATE TEMP TABLE found(name text, rows bigint, digest text);
DO $$ DECLARE t record; BEGIN
  FOR t IN SELECT table_name AS name FROM information_schema.tables WHERE table_schema='public' AND table_type='BASE TABLE'
      AND table_name NOT IN {OWN_TIME} LOOP
    EXECUTE format('INSERT INTO found SELECT %L,count(*),md5(coalesce(string_agg(t::text,chr(10) ORDER BY t::text),'''')) FROM public.%I t', t.name, t.name);
  END LOOP;
END $$;
SELECT jsonb_object_agg(name,jsonb_build_array(rows,digest)) FROM found;
"""


def passed(text):
    print('PASS', text, flush=True)


def apart(*hosts):
    """Two installations prove something only when they share neither a key nor a database."""
    keys, databases = {host.env['PLATFORM_SECRET_KEY'] for host in hosts}, {host.database for host in hosts}
    assert len(keys) == len(databases) == len(hosts), 'The installations of this suite share a platform key or a database, so it would prove nothing'


def rows(host):
    return json.loads(host.sql(ROWS))


def at_rest(host):
    """The rows of an installation once no worker has anything left to do."""
    until('the events of the target', lambda: host.sql('SELECT count(*) FROM outbox WHERE delivered_at IS NULL') == '0')

    def still():
        before = rows(host)
        # Longer than a worker needs from one row to the next.
        time.sleep(.4)
        return before if before == rows(host) else None
    return until('the target to rest', still)


def untouched(host, before, case):
    """Every row of the installation is the one it was."""
    after = at_rest(host)
    assert after == before, (case, {name: (before.get(name), after.get(name)) for name in {*before, *after} if before.get(name) != after.get(name)})


def cli(host, shop, *arguments, code=0):
    """What the command-line client answers the owner of a shop."""
    env = {name: text for name, text in os.environ.items() if not name.startswith('VEYNDO_')}
    with tempfile.TemporaryDirectory() as folder:
        env.update({'VEYNDO_CONFIG_DIR': folder, 'VEYNDO_SERVER': host.base, 'NO_COLOR': '1', 'VEYNDO_SHOP': shop.id,
                    'VEYNDO_API_KEY': shop.owner['Authorization'].removeprefix('Bearer ')})
        run = subprocess.run([str(CLIENT), '--json', *map(str, arguments)], env=env, capture_output=True, text=True, timeout=300)
    assert run.returncode == code, (arguments[:2], run.returncode, run.stdout[-1500:], run.stderr[-1500:])
    return json.loads(run.stdout) if run.stdout.strip() else run.stderr


def mcp(host, shop, name, arguments):
    answer = host.call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, shop.owner)
    assert 'error' not in answer and not answer['result']['isError'], json.dumps(answer)[:1500]
    return answer['result']['structuredContent']


def git(folder, *arguments):
    run = subprocess.run(['git', '-C', str(folder), '-c', 'user.name=Synthetic Publisher', '-c', 'user.email=publisher@example.test',
                          '-c', 'commit.gpgsign=false', *arguments], check=True, capture_output=True, text=True)
    return run.stdout


def sign(folder, publisher):
    """The publisher signs on a machine of their own; the seed travels on standard input only."""
    run = subprocess.run([BINARY, '--sign-package', str(folder), publisher.key_id], input=base64.b64encode(publisher.seed).decode(), check=True,
                         capture_output=True, text=True)
    told = json.loads(run.stdout)
    assert told['publicKey'] == publisher.public and base64.b64encode(publisher.seed).decode() not in run.stdout + run.stderr
    # The independent code signs the same bytes.
    ours = publisher.sign({name: text for name, text in files.read(folder).items() if name != files.SIGNATURE})
    assert ours == files.read(folder)
    return told['digest']


def everything_is_decided_before_it_leaves(source, shop, publisher, folder):
    """The preview names each open place and what stays; only a decided business is written, the same over HTTP, MCP and the client."""
    asked = {'publisher': publisher.name, 'name': 'bench-day', 'version': '1.0.0', 'card': CARD}
    preview = source.call(f'{PACKAGES}/preview', asked, shop.owner)
    products = {f'product:{product}' for product in shop.products}
    assert {unit['key'] for unit in preview['units']} == PARTS | products, preview['units']
    # Every field of a contract is on the screen of the person who packs, and an app goes along when another one calls its port.
    app = next(unit for unit in preview['units'] if unit['key'] == NOTES)
    assert {(field['pointer'], json.dumps(field['value'])) for field in app['contract']} == set(leaves(noted(notes()), '/contract')), app['contract']
    assert app['stays'] == [] and f'app:{DESK}' in app['neededBy'], app
    # The goods nobody sells with the offer stay, like the rules and flows every shop starts with.
    assert {left['reason'] for left in preview['left']} == {'standard'}, preview['left']
    waiting = {finding['reason'] for unit in preview['units'] for finding in unit['findings'] if 'choice' not in finding}
    assert preview['open'] > 0 and waiting == {'freeText', 'terms'}, waiting
    assert {one['name']: one['kind'] for one in preview['inputs']} == {'mail': 'mail', 'webhook': 'webhook'}, preview['inputs']
    refused = source.call(f'{PACKAGES}/export', {'business': asked, 'digest': preview['digest'], 'approve': True}, shop.owner, 409)['errors'][0]
    assert refused['pointer'].startswith('/package/') and 'waits for a decision' in refused['detail'], refused

    decided = {**asked, 'together': ['terms', 'freeText']}
    preview = source.call(f'{PACKAGES}/preview', decided, shop.owner)
    assert preview['open'] == 0 and preview == mcp(source, shop, 'merchant.package.preview', {'business': decided})
    card = folder.parent / 'card.json'
    card.write_text(json.dumps(CARD))
    stated = ('package', 'export', folder, '--publisher', publisher.name, '--name', 'bench-day', '--release', '1.0.0', '--card', card)
    assert cli(source, shop, *stated, '--yes', code=10)['open'] > 0 and not folder.exists()
    cli(source, shop, *stated, '--prices', '--texts')
    assert not folder.exists(), 'Without --yes nothing is written'
    told = cli(source, shop, *stated, '--prices', '--texts', '--yes')
    packed = source.call(f'{PACKAGES}/export', {'business': decided, 'digest': preview['digest'], 'approve': True}, shop.owner)
    assert packed['files'] == files.read(folder) == mcp(source, shop, 'merchant.package.export', {'business': decided, 'digest': preview['digest'], 'approve': True})['files']
    assert told['digest'] == packed['digest'] == files.digest(files.value(packed['files'][files.HEAD]))
    passed('A business is written only after every price and text in it is decided, byte for byte the same over HTTP, MCP and the command-line client')
    return decided


def leaves(node, at=''):
    """Every value of a document with its place, as JSON text. A list of plain values is one value."""
    if isinstance(node, dict):
        return [leaf for name, item in node.items() for leaf in leaves(item, f"{at}/{name.replace('~', '~0').replace('/', '~1')}")]
    if isinstance(node, list) and any(isinstance(item, (dict, list)) for item in node):
        return [leaf for place, item in enumerate(node) for leaf in leaves(item, f'{at}/{place}')]
    return [(at, json.dumps(node))]


def an_unlisted_field_stops_the_export(source, shop, decided):
    """Nobody can release a field no list names; the refusal says which one it is."""
    source.sql(f"UPDATE commerce_rules SET condition=condition||'{{\"marginPercent\":42}}' WHERE tenant='{shop.id}' AND id='big_order'")
    preview = source.call(f'{PACKAGES}/preview', decided, shop.owner)
    rule = next(unit for unit in preview['units'] if unit['key'] == 'rule:big_order')
    [finding] = [finding for finding in rule['findings'] if 'choice' not in finding]
    assert (finding['pointer'], finding['reason'], finding['releasable']) == ('/condition/marginPercent', 'unknownField', False), finding
    insisted = {**decided, 'decisions': {'rule:big_order': [{'pointer': finding['pointer'], 'reason': 'unknownField', 'choice': {'as': 'release'}}]}}
    refused = source.call(f'{PACKAGES}/export', {'business': insisted, 'digest': preview['digest'], 'approve': True}, shop.owner, 409)['errors'][0]
    assert refused['pointer'] == '/package/unknownField/rule:big_order#~1condition~1marginPercent' and '/condition/marginPercent' in refused['detail'], refused
    source.sql(f"UPDATE commerce_rules SET condition=condition-'marginPercent' WHERE tenant='{shop.id}' AND id='big_order'")
    passed('A field no list releases stops the export, names itself and cannot be released by a decision')


def nothing_private_leaves(folder, hidden):
    texts = files.read(folder)
    for word in hidden:
        assert not any(word in text or word in name for name, text in texts.items()), 'A private value stands in the package'
    for product in (json.loads(text) for name, text in texts.items() if name.startswith('products/')):
        assert not {'stock', 'media', 'custom', 'compliance'} & {*product, *product['extra']}, product
    assert not files.value(texts['flows/ring_bell.json']).get('active'), 'A flow leaves without the switch of its shop'
    passed('No customer, order, stock, address or credential of the shop stands in any file')


def spoken(node, languages):
    """The settings of a shop with its translated texts in these languages only."""
    if isinstance(node, list):
        return [spoken(item, languages) for item in node]
    if not isinstance(node, dict):
        return node
    known = {*languages, *(locale.split('-')[0] for locale in languages)}
    return {name: {locale: text for locale, text in item.items() if locale in known} if name in ('translations', 'names', 'labels') and isinstance(item, dict)
            else spoken(item, languages) for name, item in node.items()}


class Receiver:
    """The second installation: another shop, main language, keys and database."""

    def __init__(self, host, name, main='de-DE', languages=None):
        self.host, self.shop = host, Shop(host.call, name)
        host.call('/api/apps', consent({'manifest': bell()}), self.shop.owner)
        host.call('/api/apps', consent({'builtIn': 'site_builder'}), self.shop.owner)
        settings = host.call('/api/merchant/commerce', headers=self.shop.owner)
        settings['data']['mainLocale'] = main
        if languages:
            settings['data']['locales'] = languages
            settings['data'] = spoken(settings['data'], languages)
        host.call('/api/merchant/commerce', settings, self.shop.owner, method='PUT')
        self.sandbox = self.environment('Business package')

    def environment(self, name):
        return self.host.call('/api/environments', {'name': name}, self.shop.owner)['id']

    def review(self, package, sandbox=None, expected=200):
        return self.host.call(f'/api/environments/{sandbox or self.sandbox}/package/review', {'files': package}, self.shop.owner, expected)

    def take(self, package, review, sandbox=None, expected=200, **stated):
        """Imports with everything approved and stated, unless `stated` says otherwise."""
        body = {'files': package, 'digest': review['digest'], 'upgrade': review['upgrade']['digest'], 'approve': True,
                'approved': [ask['id'] for ask in review['asks']], 'inputs': {one['name']: OWN[one['kind']] for one in review['inputs']}, **stated}
        return self.host.call(f'/api/environments/{sandbox or self.sandbox}/package', body, self.shop.owner, expected)

    def release(self, sandbox):
        path = f'/api/environments/{sandbox}'
        changes = self.host.call(f'{path}/diff', headers=self.shop.owner)['changes']
        assert not any(change['conflict'] for change in changes), changes
        chosen = [{'key': change['key'], 'digest': change['digest']} for change in changes]
        return self.host.call(f'{path}/release', {'approve': True, 'selections': chosen}, self.shop.owner)


def reason(refused):
    return refused['errors'][0]['pointer'].split('/')[2]


def nothing_arrives(target, receiver, package, publishers):
    """Every package that is not the one its publisher signed, brings an unlisted field or lacks a decision leaves every row as it was."""
    good, other, retired, stranger = publishers
    plain = {name: text for name, text in package.items() if name != files.SIGNATURE}
    review = receiver.review(package)
    product = next(name for name in package if name.startswith('products/'))
    at = package[product].index('"price_decimal": ') + len('"price_decimal": ')
    other_price = package[product][:at] + ('7' if package[product][at] != '7' else '8') + package[product][at + 1:]
    head = files.value(package[files.HEAD])
    unlisted = files.changed(package, 'rule:big_order', lambda rule: rule['condition'].update(marginPercent=42))
    renamed = {**plain, files.HEAD: files.file({**head, 'publisher': other.name})}
    notes_file = next(unit['file'] for unit in head['units'] if unit['key'] == NOTES)
    assert head['format'] == 2 and files.unit(package, NOTES)['contract'] == noted(notes()), head['format']
    before = at_rest(target)

    def refused(case, why, call):
        found = call()
        assert reason(found) == why, (case, found)
        untouched(target, before, case)

    def contracted(**other):
        return good.sign(files.changed(package, NOTES, lambda app: app['contract'].update(other)))

    for case, why, wrong in (
            ('a changed price', 'digest', {**package, product: other_price}),
            ('a changed byte in a contract', 'digest', {**package, notes_file: package[notes_file].replace('"low"', '"loW"', 1)}),
            ('a changed byte in the head', 'digest', {**package, files.HEAD: package[files.HEAD].replace('"1.0.0"', '"1.0.1"', 1)}),
            ('another way to write the same', 'layout', {**package, product: json.dumps(json.loads(package[product])) + '\n'}),
            ('a file nobody signed', 'unknown', {**package, 'flows/extra.json': '{}\n'}),
            ('a file left out', 'missing', {name: text for name, text in package.items() if name != product}),
            ('no signature', 'unsigned', plain),
            ('a publisher this installation does not know', 'key', stranger.sign({**plain, files.HEAD: files.file({**head, 'publisher': stranger.name})})),
            ('a revoked key', 'revoked', retired.sign(plain)),
            ('the signature of another publisher', 'publisher', other.sign(plain)),
            ('the name of a known publisher under the signature of somebody else', 'signature', forged(renamed, other, good)),
            ('a field no list releases, validly signed', 'unknownField', good.sign(unlisted)),
            ('a contract that states a right of its own', 'unknownField', contracted(permissions=['orders.write'])),
            ('a contract of another version', 'invalid', contracted(version='1.0.1')),
            ('a contract about a tool the app does not have', 'invalid', contracted(tools={'wipe': {'risk': 'low'}})),
            ('a port with another answer than its action', 'invalid', contracted(provides=[{**noted(notes())['provides'][0], 'outputSchema': {'type': 'string'}}])),
            ('a contract with a value no shop would keep', 'invalid', contracted(consumes=[])),
            ('a contract under the older format', 'layout', good.sign({**plain, files.HEAD: files.file({**head, 'format': 1})})),
            ('a format of a later release', 'format', good.sign({**plain, files.HEAD: files.file({**head, 'format': 3})}))):
        status = {'key': 403, 'revoked': 403, 'unsigned': 403, 'signature': 403}.get(why, 400)
        refused(case, why, lambda wrong=wrong, status=status: receiver.review(wrong, expected=status))
        refused(case, why, lambda wrong=wrong, status=status: receiver.take(wrong, review, expected=status))
    inputs = {one['name']: OWN[one['kind']] for one in review['inputs']}
    for name in inputs:
        refused(f'no value for {name}', 'input', lambda name=name: receiver.take(package, review, expected=409, inputs={k: v for k, v in inputs.items() if k != name}))
    stated = {(ask['pointer'], json.dumps(ask['value'], sort_keys=True)) for ask in review['asks'] if ask['kind'] == 'contract' and ask['unit'] == NOTES}
    contract = noted(notes())
    assert stated == {('/contract/tools/save', json.dumps(contract['tools']['save'], sort_keys=True)),
                      ('/contract/provides/0', json.dumps(contract['provides'][0], sort_keys=True))}, stated
    for kind in ('permission', 'contract', 'price'):
        left_out = next(ask['id'] for ask in review['asks'] if ask['kind'] == kind)
        refused(f'a {kind} nobody approved', kind, lambda left_out=left_out: receiver.take(
            package, review, expected=409, approved=[ask['id'] for ask in review['asks'] if ask['id'] != left_out]))
    refused('another package than the one that was looked at', 'review', lambda: receiver.take(package, {**review, 'digest': 'a' * 64}, expected=409))
    refused('an import nobody approved', 'review', lambda: receiver.take(package, review, expected=409, approve=False))
    passed('A changed byte, an unknown or revoked key, a field no list releases, a contract its app does not match, a missing value and a missing approval each leave every row of the target as it was')


def forged(package, named, signer):
    """A package that names `named` with a signature only `signer` could make."""
    stated = files.value(signer.sign(package)[files.SIGNATURE])
    return {**package, files.SIGNATURE: files.file({**stated, 'publisher': named.name, 'keyId': named.key_id})}


def an_address_needs_a_yes(target, gateway, receiver, package, publisher):
    """The publisher signed a flow that calls an address of his own. Without a yes to it nothing arrives and nobody is called."""
    neighbour = Receiver(target, f'neighbour-{MARK}')
    foreign = publisher.sign(files.changed(package, 'flow:ring_bell', lambda flow: flow['pipeline']['nodes'][1]['config']['arguments'].update(to=FIXED), inputs={'mail': 'mail'}))
    review = neighbour.review(foreign)
    [address] = [ask for ask in review['asks'] if ask['kind'] == 'address']
    assert (address['unit'], address['value']) == ('flow:ring_bell', FIXED), address
    before = at_rest(target)
    refused = neighbour.take(foreign, review, expected=409, approved=[ask['id'] for ask in review['asks'] if ask != address])
    assert reason(refused) == 'address' and FIXED not in json.dumps(refused), refused
    untouched(target, before, 'an address nobody approved')
    name = words('Goods of the neighbour', 'Ware des Nachbarn', 'Género del vecino', 'Article du voisin')
    sku = goods(neighbour.shop, name, name, 10.0)
    neighbour.shop.order([{'referencedId': sku, 'quantity': 1}], f'unapproved-{MARK}')
    at_rest(target)
    assert gateway.calls == [], gateway.calls

    neighbour.take(foreign, review)
    neighbour.release(neighbour.sandbox)
    neighbour.shop.order([{'referencedId': sku, 'quantity': 1}], f'switched-off-{MARK}')
    at_rest(target)
    assert gateway.calls == [], 'A flow that arrived runs only after a person switched it on'
    flow = next(one for one in target.call('/api/automation', headers=neighbour.shop.owner)['flows'] if one['id'] == 'ring_bell')
    target.call('/api/automation/flows/ring_bell', {'revision': flow['revision'], 'data': {**flow['data'], 'active': True}}, neighbour.shop.owner, method='PUT')
    neighbour.shop.order([{'referencedId': sku, 'quantity': 1}], f'switched-on-{MARK}')
    until('the bell', lambda: gateway.rung() == 1 and gateway.rung(OWN['mail']) == 1)
    receiver.neighbour = neighbour
    passed('An address the publisher signed stops the import until a person approves it, and is called only by a flow a person of the shop switched on')


def a_shop_it_does_not_fit(target, receiver, package, publisher):
    """Nothing arrives in a shop that lacks an app, speaks or charges otherwise, has this version with other content, or that somebody else owns."""
    before = at_rest(target)
    for shop, place in ((receiver.shop.id, 'the live shop'), (target.call('/api/environments', headers=receiver.neighbour.shop.owner)['environments'][0]['id'], 'a sandbox of another shop')):
        for path in ('package', 'package/review'):
            status, _, raw = target.send(f'/api/environments/{shop}/{path}', {'files': package, 'digest': 'a' * 64, 'approve': True} if path == 'package' else {'files': package}, receiver.shop.owner)
            assert status in (400, 403, 404), (place, path, status, raw[:300])
    reader = {'x-tenant': receiver.shop.id, **receiver.shop.key('settings.read')}
    assert target.send(f'/api/environments/{receiver.sandbox}/package/review', {'files': package}, reader)[0] == 403
    assert at_rest(target)['business_origins'] == before['business_origins']

    plain = Shop(target.call, f'plain-{MARK}')
    sandbox = target.call('/api/environments', {'name': 'Nothing installed'}, plain.owner)['id']
    # The origin of a released business goes into every later sandbox, also when the sandbox it came in is not used any more.
    copied = receiver.neighbour.environment('Next')
    plainly = {name: text for name, text in package.items() if name != files.SIGNATURE}
    head = files.value(package[files.HEAD])

    def stated(**other):
        return publisher.sign({**plainly, files.HEAD: files.file({**head, **other})})

    for shop, place, sent, why in (
            (plain, sandbox, package, 'app'), (receiver.neighbour.shop, copied, package, 'version'),
            (receiver.shop, receiver.sandbox, stated(currency='CHF'), 'currency'),
            (receiver.shop, receiver.sandbox, stated(languages=[head['mainLocale']]), 'language')):
        review = target.call(f'/api/environments/{place}/package/review', {'files': sent}, shop.owner)
        assert why in {one['reason'] for one in review['against']}, (why, review['against'])
        before = at_rest(target)
        body = {'files': sent, 'digest': review['digest'], 'approve': True, 'approved': [ask['id'] for ask in review['asks']], 'inputs': OWN}
        found = target.call(f'/api/environments/{place}/package', body, shop.owner, 409)
        assert reason(found) == review['against'][0]['reason'] == why, (why, found, review['against'])
        untouched(target, before, why)
    passed('A shop without an app the business needs, with another version, currency or language, or of somebody else takes nothing over')


def a_part_of_its_own_waits(target, receiver, package):
    """Without an earlier version nobody knows who changed a part both sides have, so a person chooses one of the two as a whole."""
    sandbox = receiver.environment('A rule of its own')
    own = files.unit(package, 'rule:big_order')
    own['condition']['config']['amount'] += 1
    auth = {**receiver.shop.owner, 'x-tenant': sandbox}
    target.call('/api/automation/rules/big_order', {'revision': 0, 'data': own}, auth, method='PUT')
    review = receiver.review(package, sandbox)
    [rule] = [unit for unit in review['units'] if unit['state'] not in ('new', 'same')]
    assert (rule['key'], rule['state'], [place['pointer'] for place in rule['merge']['conflicts']]) == ('rule:big_order', 'waits', ['']), rule
    assert review['against'] == [] and review['upgrade']['counts']['waits'] == 1 and review['upgrade']['from'] is None, review['upgrade']
    before = at_rest(target)
    refused = receiver.take(package, review, sandbox, expected=409)
    waiting = refused['errors'][0]
    assert (waiting['kind'], [one['key'] for one in waiting['documents']]) == ('merge_conflict', ['rule:big_order']), refused
    untouched(target, before, 'a part both sides have')

    def amount():
        stored = target.sql(f"SELECT condition FROM commerce_rules WHERE tenant='{sandbox}' AND id='big_order'")
        return json.loads(stored)['config']['amount']
    decisions = {'rule:big_order': {'revision': 0, 'decisions': {'': 'mine'}}}
    decided = target.call(f'/api/environments/{sandbox}/package/review', {'files': package, 'decisions': decisions}, receiver.shop.owner)
    assert reason(receiver.take(package, review, sandbox, expected=409, decisions=decisions)) == 'looked'
    done = receiver.take(package, decided, sandbox, decisions=decisions)
    assert 'rule:big_order' not in done['written'] and amount() == own['condition']['config']['amount'], done
    passed('A part the shop has under the same key waits for a person; the one they keep stays, and the rest of the business arrives')


def a_malformed_request_says_where(target, receiver, package):
    """A request that cannot be read is refused with the place that is wrong and what stands there instead of what belongs there."""
    sandbox = receiver.sandbox
    before = at_rest(target)
    review = receiver.review(package, sandbox)
    approved = {'digest': review['digest'], 'upgrade': review['upgrade']['digest'], 'approve': True}
    at = f'/api/environments/{sandbox}/package'
    whole, name = {'files': package}, {'publisher': 'werkstatt', 'name': 'bench-day'}
    for path, body, pointer, told in (
            (f'{at}/review', {**whole, 'decisions': ['mine']}, '/decisions', 'expected a map'),
            (f'{at}/review', {'files': json.dumps(package)}, '/files', 'expected a map'),
            (f'{at}/review', {**whole, 'decisions': {'rule:big_order': {'revision': 0}}}, '/decisions/rule:big_order', 'missing field `decisions`'),
            (f'{at}/review', {**whole, 'decisions': {'rule:big_order': {'revision': 0, 'decisions': {'/a': 'ours'}}}}, '/decisions/rule:big_order/decisions/~1a', 'unknown variant `ours`'),
            (at, {**whole, **approved, 'decisions': {'rule:big_order': {'revision': '0', 'decisions': {}}}}, '/decisions/rule:big_order/revision', 'expected i64'),
            (f'{at}/review', {**whole, 'decision': {}}, '/decision', 'unknown field `decision`'),
            (f'{at}/review', {'decisions': {}}, '', 'missing field `files`'),
            (f'{PACKAGES}/preview', {**name, 'decisions': {'rule:big_order': [{'pointer': '/name', 'reason': 'lucky'}]}}, '/decisions/rule:big_order/0/reason', 'unknown variant `lucky`'),
            (f'{PACKAGES}/export', {'business': name, 'approve': True}, '', 'missing field `digest`')):
        [refused] = target.call(path, body, receiver.shop.owner, 400)['errors']
        assert refused['pointer'] == pointer and told in refused['detail'], (body.get('decisions'), refused)
        assert len(refused['detail']) < 400, 'The answer repeats what was sent'
    untouched(target, before, 'a request nobody can read')
    passed('A request about a package that cannot be read is answered with the place that is wrong and what is wrong with it')


def only_what_a_shop_could_save(target, receiver, package, publisher):
    """What the editors of the shop refuse arrives by no signature, a head states what its files hold, and a number belongs to one product."""
    product = next(key for key in (unit['key'] for unit in files.value(package[files.HEAD])['units']) if key.startswith('product:'))
    head = files.value(package[files.HEAD])
    plain = {name: text for name, text in package.items() if name != files.SIGNATURE}

    def changed(key, **fields):
        return publisher.sign(files.changed(package, key, lambda unit: unit.update(fields)))

    def headed(**fields):
        return publisher.sign({**plain, files.HEAD: files.file({**head, **fields})})

    before = at_rest(target)
    for case, key, fields in (
            ('a reduction of 500 percent', 'promotion:first_day', {'kind': 'percentage', 'amount': 500}),
            ('a promotion without a value every cart reads', 'promotion:first_day', {'exclusive': None}),
            ('a campaign that starts at no time', 'promotion:first_day', {'start': 'when it suits'}),
            ('a campaign that ends before it starts', 'promotion:first_day', {'start': '2027-02-01T00:00:00Z', 'end': '2027-01-01T00:00:00Z'}),
            ('a rule without a condition', 'rule:big_order', {'condition': None}),
            ('a rule that is neither on nor off', 'rule:big_order', {'active': 'perhaps'}),
            ('a tax rate of 900 percent', product, {'tax_rate_decimal': 900}),
            ('a price below nothing', product, {'price_decimal': -1}),
            ('no smallest quantity', product, {'min_purchase': 0})):
        wrong = changed(key, **fields)
        review = receiver.review(wrong)
        assert [(one['reason'], one['name']) for one in review['against']] == [('invalid', key)], (case, review['against'])
        found = receiver.take(wrong, review, expected=409)
        assert reason(found) == 'invalid', (case, found)
        untouched(target, before, case)
    card = head['card']
    for case, why, wrong in (
            ('no title', 'title', headed(card=None)),
            ('a title that is no text', 'title', headed(card='hello')),
            ('a credential in the card', 'secret', headed(card={**card, 'description': {'en-GB': 'Use sk_live_0123456789abcdef'}})),
            ('a main language the business is not written in', 'layout', headed(mainLocale='it-IT')),
            ('a language that is none', 'layout', headed(languages=[*head['languages'], '<b>'])),
            ('the offer of another key', 'layout', changed(OFFER, id='offer:other@1.0.0')),
            ('a product under the key of another one', 'layout', changed(product, id=str(uuid.uuid4())))):
        found = receiver.review(wrong, expected=400)
        assert reason(found) == why, (case, found)
        untouched(target, before, case)

    taken = Receiver(target, f'numbered-{MARK}')
    name = words('Goods of its own', 'Eigene Ware', 'Género propio', 'Article propre')
    number = files.unit(package, product)['product_number']
    goods(taken.shop, name, name, 10.0, number=number)
    sandbox = taken.environment('A number of its own')
    review = taken.review(package, sandbox)
    assert [(one['reason'], one['name']) for one in review['against']] == [('number', number)], review['against']
    before = at_rest(target)
    assert reason(taken.take(package, review, sandbox, expected=409)) == 'number'
    untouched(target, before, 'a product number the shop uses')
    passed('A signed unit the editors of the shop would refuse, a head that states something else and a product number in use are named in the review and change no row')


def in_the_languages_of_the_shop(target, package):
    """A shop with fewer languages than the business keeps the texts it has, and exports what the publisher signed."""
    shop = Receiver(target, f'spanish-{MARK}', 'es-ES', ['es-ES'])
    review = shop.review(package)
    assert review['against'] == [], review['against']
    shop.take(package, review)
    page = json.loads(target.sql(f"SELECT fields FROM app_records WHERE tenant='{shop.sandbox}' AND app='site_builder' AND entity='pages' AND id='workshop-day'"))
    texts = [block['text'] for block in page['content']['blocks'] if block.get('text')]
    assert texts and all({*text} <= {'es', 'es-ES'} for text in texts), texts
    shop.release(shop.sandbox)
    asked = {'publisher': 'werkstatt', 'name': 'bench-day'}
    preview = target.call(f'{PACKAGES}/preview', asked, shop.shop.owner)
    assert (preview['signed'], preview['open']) == (True, 0), [unit['key'] for unit in preview['units'] if unit['change'] != 'same']
    back = target.call(f'{PACKAGES}/export', {'business': asked, 'digest': preview['digest'], 'approve': True}, shop.shop.owner)
    assert back['files'] == package
    passed('A shop with one of the languages of the business keeps the texts in it and exports the files with all languages that were signed')


def named(package, name, publisher, edit=None):
    """The same parts as another business of the publisher, with the app of the notes as `edit` leaves it."""
    changed = files.changed(package, NOTES, edit or (lambda app: None), name=name)
    if not any('contract' in files.value(text) for path, text in changed.items() if path.startswith('apps/')):
        changed[files.HEAD] = files.file({**files.value(changed[files.HEAD]), 'format': 1})
    return publisher.sign(changed)


def what_is_there_stays(target, package, publisher):
    """Another business of the publisher with the same parts: each part is there already, under whatever value the shop gave its inputs, and stays as it is."""
    shop = Receiver(target, f'twice-{MARK}')
    shop.take(package, shop.review(package))
    second = named(package, 'bench-week', publisher)
    review = shop.review(second)
    assert review['against'] == [] and {unit['state'] for unit in review['units']} == {'same'}, review
    taken = shop.take(second, review, inputs={'mail': f'other-{MARK}@example.test', 'webhook': OWN['webhook']})
    assert (taken['replayed'], taken['written'], taken['off']) == (False, [], []), taken
    assert target.sql(f"SELECT data->>'value' FROM automation_inputs WHERE tenant='{shop.sandbox}' AND id='mail'") == OWN['mail']
    assert target.sql(f"SELECT string_agg(name,' ' ORDER BY name) FROM business_origins WHERE tenant='{shop.sandbox}'") == 'bench-day bench-week'
    passed('A part the shop has already stays with the values of the shop, and the review says so before the import')


def without_the_desk(package):
    """The same parts without the app that calls the port of the notes, not yet signed."""
    alone = {name: text for name, text in package.items() if name != files.SIGNATURE and not name.endswith(f'{DESK}.json')}
    head = files.value(alone[files.HEAD])
    return {**alone, files.HEAD: files.file({**head, 'units': [unit for unit in head['units'] if unit['key'] != f'app:{DESK}']})}


def a_version_keeps_its_contract(target, package, publisher):
    """A package made without contracts arrives, a version without one gets it by a decision, and another contract under the same number never replaces the one of the shop."""
    alone = without_the_desk(package)
    shop = Receiver(target, f'contracts-{MARK}')
    owner = {**shop.shop.owner, 'x-tenant': shop.sandbox}

    def held(place):
        return json.loads(target.sql(f"SELECT coalesce(contract,'null') FROM app_packages WHERE tenant='{place}' AND id='workshop_notes'"))

    plain = named(alone, 'bench-plain', publisher, lambda app: app.pop('contract'))
    assert files.value(plain[files.HEAD])['format'] == 1
    review = shop.review(plain)
    assert review['against'] == [] and not any(ask['kind'] == 'contract' for ask in review['asks']), review['asks']
    shop.take(plain, review)
    assert held(shop.sandbox) is None

    def look(sent, side, expected=200):
        body = {'files': sent, 'decisions': {NOTES: {'revision': 0, 'decisions': {'': side}}}}
        return body, target.call(f'/api/environments/{shop.sandbox}/package/review', body, shop.shop.owner, expected)

    # The version is there without a contract: as with an installation it may get one, once a person decided and approved it.
    full = named(alone, 'bench-full', publisher)
    waiting = [unit for unit in shop.review(full)['units'] if unit['state'] == 'waits']
    assert [unit['key'] for unit in waiting] == [NOTES] and 'reason' not in waiting[0], waiting
    body, review = look(full, 'ai')
    unread = [ask['id'] for ask in review['asks'] if ask['kind'] != 'contract']
    before = at_rest(target)
    assert reason(shop.take(full, review, expected=409, approved=unread, decisions=body['decisions'])) == 'contract'
    untouched(target, before, 'a contract nobody approved')
    shop.take(full, review, decisions=body['decisions'])
    assert held(shop.sandbox) == noted(notes()), held(shop.sandbox)

    # Another contract under this number, and none at all.
    other = named(alone, 'bench-other', publisher, lambda app: app['contract']['tools']['save'].update(risk='medium'))
    [unit] = [unit for unit in shop.review(other)['units'] if unit['state'] != 'same']
    assert (unit['key'], unit['state'], unit['reason']) == (NOTES, 'waits', 'sameNumber'), unit
    before = at_rest(target)
    body, review = look(other, 'ai')
    assert [(one['reason'], one['name']) for one in review['against']] == [('sameNumber', NOTES)], review['against']
    assert reason(shop.take(other, review, expected=409, decisions=body['decisions'])) == 'sameNumber'
    untouched(target, before, 'another contract under one number')
    body, review = look(other, 'mine')
    assert NOTES not in shop.take(other, review, decisions=body['decisions'])['written'] and held(shop.sandbox) == noted(notes())
    before = held(shop.sandbox)
    again = named(alone, 'bench-again', publisher, lambda app: app.pop('contract'))
    review = shop.review(again)
    assert {unit['state'] for unit in review['units']} == {'same'}, review['units']
    shop.take(again, review)
    assert held(shop.sandbox) == before
    shop.release(shop.sandbox)
    assert held(shop.shop.id) == before
    assert target.call('/api/apps', headers=owner)['packages']
    passed('A package without contracts arrives under the older format; a version without one gets it after a decision and an approval, and keeps it against any other contract under its number')


def agreed_only_to_what_it_has(target, package, publisher):
    """A shop agrees to what it takes. What it left out of one version, or had something of its own in the place of, is asked for once a later version brings it."""
    alone = without_the_desk(package)

    def next_number(app):
        app['version'] = app['contract']['version'] = '1.1.0'

    def later(name):
        return publisher.sign(files.changed(named(alone, name, publisher), NOTES, next_number, version='1.1.0'))

    def meets(shop, sent, **said):
        body = {'files': sent, **said}
        return target.call(f'/api/environments/{shop.sandbox}/package/review', body, shop.shop.owner)

    def asked(review):
        return {(ask['kind'], ask['pointer']) for ask in review['asks'] if ask['unit'] == NOTES}

    def arrives(shop, sent, wanted):
        """The later version, whose app waits for a choice of this shop; every statement it makes anew needs a yes."""
        [waiting] = [unit for unit in shop.review(sent)['units'] if unit['state'] == 'waits']
        assert waiting['key'] == NOTES, waiting
        said = {'decisions': {NOTES: {'revision': waiting['merge']['revision'], 'decisions': {'': 'ai'}}}}
        review = meets(shop, sent, **said)
        assert asked(review) == wanted, (review['asks'], wanted)
        before = at_rest(target)
        for kind in sorted({kind for kind, _ in wanted}):
            others = [ask['id'] for ask in review['asks'] if ask['kind'] != kind]
            assert reason(shop.take(sent, review, expected=409, approved=others, **said)) == kind
        untouched(target, before, 'a part of a later version nobody approved')
        assert NOTES in shop.take(sent, review, **said)['written']
        assert target.sql(f"SELECT contract->>'version' FROM app_packages WHERE tenant='{shop.sandbox}' AND id='workshop_notes'") == '1.1.0'

    tool, port = ('contract', '/contract/tools/save'), ('contract', '/contract/provides/0')
    left, tagging = Receiver(target, f'left-{MARK}'), 'flow:tag_workshop'
    first = named(alone, 'bench-left', publisher)
    said = {'keep': [NOTES, tagging]}
    review = meets(left, first, **said)
    assert asked(review) == set(), review['asks']
    assert NOTES not in left.take(first, review, **said)['written']
    arrives(left, later('bench-left'), {('permission', '/permissions/0'), ('permission', '/permissions/1'), tool, port})

    # This shop has the version with a stricter contract and keeps that; a higher number of the publisher makes the tool act on its own.
    own = Receiver(target, f'stricter-{MARK}')
    strict = named(alone, 'bench-strict', publisher, lambda app: app['contract']['tools']['save'].update(risk='high'))
    own.take(strict, own.review(strict))
    first = named(alone, 'bench-own', publisher)
    said = {'decisions': {NOTES: {'revision': 0, 'decisions': {'': 'mine'}}}}
    own.take(first, meets(own, first, **said), **said)
    arrives(own, later('bench-own'), {tool})
    passed('What a shop left out of one version, or kept its own in the place of, is asked for when a later version brings it')


def its_apps_answer(target, receiver):
    """The release alone connects the apps: one calls the port of the other, and an agent saves a note without asking, as the contract says."""
    owner, shop = receiver.shop.owner, receiver.shop.id
    versions = f"SELECT string_agg(app||'@'||version,' ' ORDER BY app) FROM app_versions WHERE tenant='{shop}' AND app LIKE 'workshop\\_%'"
    before = target.sql(versions)
    answer = target.call(f'/api/apps/{DESK}/ports/{PORT}', {'id': 'by-port', 'fields': {'title': 'Written through the port', 'done': False}}, owner)
    assert (answer['provider'], answer['version']) == ('workshop_notes', '1.0.0'), answer
    stored = target.sql(f"SELECT fields->>'title' FROM app_records WHERE tenant='{shop}' AND app='workshop_notes' AND entity='notes' AND id='by-port'")
    assert stored == 'Written through the port' and target.sql(versions) == before, (stored, before)
    listed = target.call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'}, owner)['result']['tools']
    tool = next(one for one in listed if one['name'] == 'app.workshop_notes.save')
    assert (tool['declared'], tool['requiresApproval'], tool['facts']['risk']) == (True, False, 'low'), tool
    passed('After the release one app answers the port another one calls, and its tool needs no question, without another installation')


def many_at_once(target, package):
    """Reviews and imports of one server at the same time: each needs one connection to the database, so none waits for another one."""
    shop = Receiver(target, f'busy-{MARK}')
    with ThreadPoolExecutor(max_workers=8) as pool:
        reviews = list(pool.map(lambda _: shop.review(package), range(8)))
        assert all(review == reviews[0] for review in reviews)
        done = list(pool.map(lambda _: shop.take(package, reviews[0]), range(8)))
    assert sorted(one['replayed'] for one in done) == [False, *[True] * 7], done
    assert all(one['off'] == one['unchecked'] == [] for one in done if one['replayed']), done
    assert target.sql(f"SELECT count(*) FROM business_origins WHERE tenant='{shop.sandbox}'") == '1'
    passed('Eight reviews and eight imports of one package at the same time all answer, and it arrives once')


def an_origin_comes_with_its_parts(target, receiver):
    """The live shop says where a business came from only when it has the business."""
    path, owner = f'/api/environments/{receiver.sandbox}', receiver.shop.owner
    changes = target.call(f'{path}/diff', headers=owner)['changes']
    origin = next(change for change in changes if change['key'].startswith('business:'))
    before = at_rest(target)
    alone = {'approve': True, 'selections': [{'key': origin['key'], 'digest': origin['digest']}]}
    refused = target.call(f'{path}/release', alone, owner, 409)['errors'][0]
    assert refused['pointer'].startswith('/release/origin/') and refused['pointer'].split('/', 3)[3] in {change['key'] for change in changes}, refused
    untouched(target, before, 'an origin without its parts')
    passed('The origin of a business is released only together with every part the live shop does not have')


def only_readers_see_values(target, receiver, package):
    """The review suggests the value an input of the same name has, to whoever may read the inputs of the shop."""
    shop, sandbox = receiver.shop, receiver.environment('With a mail address')
    kept = {'kind': 'mail', 'value': OWN['mail']}
    target.call('/api/automation/inputs/mail', {'revision': 0, 'data': kept}, {**shop.owner, 'x-tenant': sandbox}, method='PUT')

    def suggested(auth):
        found = target.call(f'/api/environments/{sandbox}/package/review', {'files': package}, auth)
        return {one['name']: one['suggested'] for one in found['inputs']}
    assert suggested(shop.owner) == {'mail': OWN['mail'], 'webhook': None}
    assert suggested({'x-tenant': shop.id, **shop.key('environments.manage')}) == {'mail': None, 'webhook': None}
    assert suggested({'x-tenant': shop.id, **shop.key('environments.manage', 'automation.read')})['mail'] == OWN['mail']
    passed('A review shows a value of the shop only to whoever may read its inputs')


def imported_once(target, receiver, folder):
    """The review names everything that acts, charges or calls; the sandbox gets the business, the live shop nothing."""
    package = files.read(folder)
    checked = cli(target, receiver.shop, 'package', 'check', folder, '--sandbox', receiver.sandbox)
    assert checked == receiver.review(package) == mcp(target, receiver.shop, 'merchant.package.review', {'id': receiver.sandbox, 'files': package})
    asked = {kind: {(ask['unit'], str(ask['value'])[:20]) for ask in checked['asks'] if ask['kind'] == kind} for kind in ('permission', 'contract', 'price', 'address')}
    assert {unit for unit, _ in asked['contract']} == {NOTES, f'app:{DESK}'}, asked['contract']
    assert ('app:workshop_notes', 'data.write') in asked['permission'] and ('flow:tag_workshop', 'orders.write') in asked['permission'], asked
    prices = {files.unit(package, key)['price_decimal'] for key in (one['key'] for one in checked['units']) if key.startswith('product:')}
    assert {str(price) for price in prices} <= {value for _, value in asked['price']} and ('promotion:first_day', '5') in asked['price'], asked
    assert asked['address'] == set() and checked['against'] == [], checked['against']
    stated = [f'--input={name}={value}' for name, value in OWN.items()]
    missing = cli(target, receiver.shop, 'package', 'import', folder, '--sandbox', receiver.sandbox, '--yes', code=2)
    assert '--input mail=' in missing, missing
    live = ROWS.replace("public.%I t'", "public.%I t WHERE to_jsonb(t)->>''tenant''=''" + receiver.shop.id + "'''")
    before = json.loads(target.sql(live))
    done = cli(target, receiver.shop, 'package', 'import', folder, '--sandbox', receiver.sandbox, *stated, '--yes')
    assert PARTS < {*done['written']} and done['off'] == ['flow:ring_bell', 'flow:tag_workshop'] and done['replayed'] is False, done
    after = json.loads(target.sql(live))
    assert {name for name in before if before[name] != after[name]} <= {'outbox'}, {name for name in before if before[name] != after[name]}
    before = at_rest(target)
    again = receiver.take(package, checked)
    assert again['replayed'] is True and again['written'] == again['off'] == again['unchecked'] == [], again
    untouched(target, before, 'the same package again')
    assert cli(target, receiver.shop, 'package', 'import', folder, '--sandbox', receiver.sandbox, '--yes')['replayed'] is True
    assert mcp(target, receiver.shop, 'merchant.package.import', {'id': receiver.sandbox, 'files': package, 'digest': checked['digest'], 'approve': True,
                                                                  'approved': [ask['id'] for ask in checked['asks']]})['replayed'] is True
    untouched(target, before, 'the same package again over MCP and the client')
    passed('The business arrives in a private sandbox with every permission and price shown; importing it a second time over HTTP, MCP or the client changes no row')


def recorded(target, shop):
    """The record of the release names the price rule and the origin like every other unit; the check reads the rows without the server."""
    run = subprocess.run([sys.executable, str(ROOT / 'scripts/release_manifest.py'), '--shop', shop.id], cwd=ROOT, capture_output=True, text=True,
                         env={**os.environ, 'TEST_DATABASE': target.database})
    report = json.loads(run.stdout.splitlines()[-1])
    document = target.sql(f"SELECT document FROM release_manifests WHERE tenant='{shop.id}' ORDER BY position DESC LIMIT 1")
    listed = {unit['key'] for unit in json.loads(document)['units']}
    assert run.returncode == 0 and report['differences'] == [] and {'business:werkstatt/bench-day', 'price-rule:tenth_free@1.0.0'} <= listed, report


def sold_at_its_price(target, receiver, package):
    """After the release a buyer takes the combined offer in Chromium at the price from the files."""
    cli(target, receiver.shop, 'sandbox', 'release', receiver.sandbox, '--yes')
    recorded(target, receiver.shop)
    host, owner = receiver.host, receiver.shop.owner
    model = next(one for one in host.call('/store-api/commerce/models', headers=receiver.shop.public)['models'] if one['id'] == MODEL)
    sold = files.value(package[files.HEAD])['sells'][0]
    assert (model['version'], sold['id']) == ('1.0.0', MODEL), model
    products = files.unit(package, OFFER)['parameters']['priceProducts'].values()
    price = sum(files.unit(package, f'product:{product}')['price_decimal'] for product in products)
    # Stock is no part of a package, so nothing is for sale before the shop counted its own.
    for product in products:
        held = host.call(f'/v1/merchant/products/{product}/stock', headers=owner)
        assert held['stock'] == 0, held
        host.call(f'/v1/merchant/products/{product}/stock', {'stock': 5}, {**owner, 'If-Match': f'"{held["revision"]}"'}, method='PUT')
    node, module = browser_driver()
    given = {'base': target.base, 'shop': receiver.shop.id, 'page': 'workshop-day', 'price': price, 'day': '2027-03-01',
             'screens': str(artifact_path('business-package/.keep').parent)}
    run = subprocess.run([node, str(ROOT / 'scripts/testing/package_purchase.mjs')], cwd=ROOT, check=True, timeout=300, stdout=subprocess.PIPE, text=True,
                         env={**os.environ, 'BROWSER_MODULE': module, 'PACKAGE_PURCHASE': json.dumps(given)})
    bought = json.loads(run.stdout.splitlines()[-1])
    order = host.call(f"/api/merchant/orders/{bought['order']}", headers=owner)
    assert float(order['price']['totalPrice']) == price + order['price'].get('shipping', 0), order['price']
    agreed = host.call(f"/api/merchant/orders/{bought['order']}/projection", headers=owner)
    assert agreed['agreement']['modelLockId'] == f'{MODEL}@1.0.0' and len(agreed['obligations']) >= len([*products]), agreed
    passed(f'A buyer took the combined offer in Chromium for {price} EUR, the price from the files, on the model its publisher signed')


def leaves_as_it_came(target, receiver, folder, repository):
    """The imported business exports to the same bytes; a change of the shop is one file in the comparison."""
    clone = repository.parent / 'clone'
    git(repository.parent, 'clone', '-q', str(repository), str(clone))
    place = clone / folder.relative_to(repository)
    preview = target.call(f'{PACKAGES}/preview', {'publisher': 'werkstatt', 'name': 'bench-day'}, receiver.shop.owner)
    waiting = [(unit['key'], unit['change'], finding) for unit in preview['units'] for finding in unit['findings'] if 'choice' not in finding]
    assert waiting == [] and preview['signed'] is True, (waiting, [unit['key'] for unit in preview['units'] if unit['change'] != 'same'])
    told = cli(target, receiver.shop, 'package', 'export', place, '--yes')
    assert told['signed'] is True and told['removed'] == [] and git(clone, 'status', '--porcelain') == '', (told, git(clone, 'diff', '--stat'))
    owner = receiver.shop.owner
    rule = next(one for one in target.call('/api/automation', headers=owner)['rules'] if one['id'] == 'big_order')
    data = {**rule['data'], 'name': {**rule['data']['name'], 'de-DE': 'Sehr große Bestellung'}} if 'data' in rule else {
        'name': {**rule['name'], 'de-DE': 'Sehr große Bestellung'}, 'condition': rule['condition'], 'active': rule['active']}
    target.call('/api/automation/rules/big_order', {'revision': rule['revision'], 'data': data}, owner, method='PUT')
    preview = target.call(f'{PACKAGES}/preview', {'publisher': 'werkstatt', 'name': 'bench-day'}, owner)
    assert {unit['key'] for unit in preview['units'] if unit['change'] != 'same'} == {'rule:big_order'} and preview['signed'] is False, preview['units']
    cli(target, receiver.shop, 'package', 'export', place, '--release', '1.0.1', '--yes')
    changed = {line[3:].split('/')[-1] for line in git(clone, 'status', '--porcelain').splitlines()}
    assert changed == {files.HEAD, files.SIGNATURE, 'big_order.json'}, changed
    assert 'Sehr große Bestellung' in git(clone, 'diff', '--', str(place / 'rules'))
    passed('The imported business exports to exactly the files that came, so Git shows no difference, and one changed rule is one changed file')


def its_origin_is_kept(target, receiver, package):
    """What BIZ3 merges against: publisher, name, version, digest, signature and the signed value of every unit."""
    head, shop = files.value(package[files.HEAD]), receiver.shop
    listed = target.call(PACKAGES, headers=shop.owner)
    assert (listed['mainLocale'], listed['publishers']) == ('de-DE', ['atelier', 'werkstatt']) and listed['businesses'] == [{'publisher': 'werkstatt', 'name': 'bench-day', 'version': '1.0.0', 'digest': files.digest(head)}], listed
    stored = json.loads(target.sql(f"SELECT jsonb_build_object('head',head,'signature',signature) FROM business_origins WHERE tenant='{shop.id}'"))
    kept = stored['head'] if isinstance(stored['head'], dict) else json.loads(stored['head'])
    assert kept == head and stored['signature'] == files.value(package[files.SIGNATURE]), stored
    values = dict(line.split('|', 1) for line in target.sql(f"SELECT digest||'|'||value FROM release_unit_values WHERE tenant='{shop.id}'").splitlines())
    for unit in head['units']:
        assert json.loads(values[unit['digest']]) == files.unit(package, unit['key']), unit['key']
    passed('The shop keeps where its business came from and the signed value of every unit, which is the base of a later merge')


def main():
    offline.enter()
    gateways = [Gateway(), Gateway()]
    good, retired = files.Publisher('werkstatt', '2026'), files.Publisher('werkstatt', '2025')
    other, stranger = files.Publisher('atelier', 'main'), files.Publisher('nobody', 'main')
    known = json.dumps({'werkstatt': {'2026': good.public, '2025': {'key': retired.public, 'revoked': True}}, 'atelier': {'main': other.public}})
    source = Installation('packing', '55' * 32, APP_SERVICES=gateways[0].services())
    # The target has no page verifier until its operator sets one up at the end.
    target = Installation('receiving', '66' * 32, APP_SERVICES=gateways[1].services(), APP_PUBLISHERS=known, GLASS_QA_SIGNING_KEY='')
    apart(source, target)
    try:
        apart(source, Installation('twin', '55' * 32))
    except AssertionError as error:
        assert 'share a platform key' in str(error)
    else:
        raise AssertionError('Two installations with one platform key passed for two')
    passed('The two installations share neither a platform key nor a database; a set-up that does is refused')
    try:
        with ThreadPoolExecutor(max_workers=2) as pool, tempfile.TemporaryDirectory() as folder:
            list(pool.map(Installation.install, (source, target)))
            repository = Path(folder).resolve() / 'repository'
            repository.mkdir()
            git(repository, 'init', '-q', '-b', 'main')
            (repository / 'README.md').write_text('# A business\n')
            business = repository / 'bench-day'
            shop = Workshop(source.call, f'workshop-{MARK}')
            source.call('/api/apps', consent(desk()), shop.owner)
            hidden = shop.private()
            decided = everything_is_decided_before_it_leaves(source, shop, good, business)
            an_unlisted_field_stops_the_export(source, shop, decided)
            sign(business, good)
            nothing_private_leaves(business, hidden)
            pages = business_pages.leave(source, good, MARK)
            business_pages.stays_with_its_model(source, MARK)
            git(repository, 'add', '-A')
            git(repository, 'commit', '-qm', 'Publish the business')
            source.stop()
            passed('The source is switched off; from here on there are the files and the public key')

            package = files.read(business)
            receiver = Receiver(target, f'receiver-{MARK}')
            assert target.call(PACKAGES, headers=receiver.shop.owner)['businesses'] == []
            nothing_arrives(target, receiver, package, (good, other, retired, stranger))
            an_address_needs_a_yes(target, gateways[1], receiver, package, good)
            a_shop_it_does_not_fit(target, receiver, package, good)
            a_part_of_its_own_waits(target, receiver, package)
            a_malformed_request_says_where(target, receiver, package)
            only_what_a_shop_could_save(target, receiver, package, good)
            only_readers_see_values(target, receiver, package)
            in_the_languages_of_the_shop(target, package)
            what_is_there_stays(target, package, good)
            a_version_keeps_its_contract(target, package, good)
            agreed_only_to_what_it_has(target, package, good)
            many_at_once(target, package)
            imported_once(target, receiver, business)
            an_origin_comes_with_its_parts(target, receiver)
            sold_at_its_price(target, receiver, package)
            its_apps_answer(target, receiver)
            its_origin_is_kept(target, receiver, package)
            leaves_as_it_came(target, receiver, business, repository)
            hire = Receiver(target, f'pages-{MARK}')
            business_pages.arrive(target, hire, pages, good, at_rest, untouched)
            target.stop()
            target.env['GLASS_QA_SIGNING_KEY'] = secrets.token_hex(32)
            target.start()
            business_pages.built_here(target, hire, pages)
            business_pages.locks_stay(target, hire)
    finally:
        for host in (source, target):
            host.remove()
        for gateway in gateways:
            gateway.close()
    print('PASS business package')


if __name__ == '__main__':
    main()
