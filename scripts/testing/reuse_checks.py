"""What holds an offer back, and the way of a flow and a business model from one shop to another."""
import copy
import hashlib
import json
import uuid

from testing.reuse_shops import BASE, CARD, decided, held

GROUP = {'id': 'trade_tier_2', 'priceBasis': 'business', 'translations': {
    'de-DE': {'name': 'Großhandel'}, 'en-GB': {'name': 'Wholesale'}, 'es-ES': {'name': 'Mayoristas'}, 'fr-FR': {'name': 'Grossistes'}}}

# A product only the offering shop has, by its number and its id.
NUMBER, METER = 'NW-4711', str(uuid.uuid4())
INVOICE = 'RG-2026-0815'


def token():
    """A made-up credential in the form of a real one, put together here so that no scanner takes it for one."""
    return 'sk' + '_live_' + 'Zq7' * 8


def guest(shop, name):
    """An order of somebody without an account, whom only the order knows. Returns its number."""
    visitor = {'x-tenant': shop.id}
    cart = shop.server.call('/store-api/checkout/cart', {}, visitor)
    visitor['sw-context-token'] = cart['token']
    cart = shop.server.call('/store-api/checkout/cart/line-item', {'items': [{'referencedId': 'coat', 'quantity': 1}]}, visitor)
    address = {'name': name, 'street': 'Weg 1', 'postalCode': '48624', 'city': 'Ort', 'country': 'DE'}
    chosen = {**cart['checkout'], 'customerEmail': 'guest@example.test', 'billingAddress': address, 'address': address,
              'billingAddressId': None, 'shippingAddressId': None}
    shop.server.call('/store-api/checkout/context', {'revision': cart['revision'], 'checkout': chosen}, visitor, method='PUT')
    order = shop.server.call('/store-api/checkout/order', {}, {**visitor, 'Idempotency-Key': 'guest-of-the-reuse-suite'})
    assert order['orderCustomer']['customerId'] is None and order['orderCustomer']['name'] == name, order['orderCustomer']
    return order['orderNumber']


def values(shop, person):
    """The kinds of values that must not leave unseen: each with the reason it is held for and what may not be shown."""
    issued = shop.call('/api/workspace/integrations', {'name': 'Import', 'expiresInDays': 1, 'permissions': ['catalog.read']})['key']
    buyer = 'Gustav Gastbesteller'
    order = shop.server.sql(f"SELECT data->>'orderNumber' FROM orders WHERE tenant='{shop.id}' LIMIT 1") or guest(shop, buyer)
    # A document of that order, with a number no customer or order has.
    shop.server.sql(f"INSERT INTO order_receipts(id,tenant,order_id,kind,number,locale,snapshot,request_key,fingerprint) SELECT 'reuse-receipt',tenant,id,"
                    f"'invoice','{INVOICE}','de-DE','{{}}'::jsonb,'reuse-receipt','reuse' FROM orders WHERE tenant='{shop.id}' LIMIT 1 ON CONFLICT DO NOTHING")
    first, last = person.split(' ')
    return [('mailAddress', 'Fragen an anna@werkstatt.example.test', None), ('secret', 'Schlüssel ' + token(), token()),
            ('secret', 'Import mit ' + issued, issued), ('phoneNumber', 'Rückfragen unter 0255512345', None),
            ('person', f'Wie bei {person} besprochen', None), ('person', f'Wie bei {last}, {first}', None),
            ('person', f'Wie bei {buyer} besprochen', None), ('ownRecord', f'Zuerst für {NUMBER} gebaut', None),
            ('ownRecord', f'Zuerst für {order} gebaut', None), ('ownRecord', f'Siehe {INVOICE}', None)]


def refused(shop, kind, id, version, pointer, reason, decisions=(), hidden=None):
    """Neither the look nor the publication lets the field pass, and both name it. A credential is not repeated."""
    seen = shop.preview(kind, id, version, decisions=decisions)['offer']
    assert (pointer, reason) in held(seen), (pointer, reason, seen['findings'])
    assert not hidden or hidden not in json.dumps(seen), 'The answer repeats a credential'
    said = shop.offer(kind, id, version, seen['offerDigest'], decisions=decisions, expected=409)
    assert f'{pointer} ({reason})' in said['detail'], said
    assert {'pointer': pointer, 'reason': reason} in [{k: r[k] for k in ('pointer', 'reason')} for r in said['reasons']], said
    return seen


def app_plants(shop, manifest, person, passed):
    """Versions of an app of the shop, each with one value or field that must not leave."""
    shop.call('/api/merchant/products', {
        'id': METER, 'revision': 0,
        'catalog': {'active': True, 'parentId': None, 'productNumber': NUMBER, 'options': {}, 'categoryIds': []},
        'commerce': {'price': 19, 'taxRate': 19, 'stock': 50, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                     'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
        'extra': {}, 'translations': {'de': {'name': 'Messplatz', 'description': 'Ablesung'}}})
    manifest = {**manifest, 'id': 'shelf_care', 'name': {'de-DE': 'Regalpflege', 'en-GB': 'Shelf care'}}
    number = 0

    def saved(change):
        nonlocal number
        number += 1
        changed = copy.deepcopy(manifest)
        changed['version'] = f'1.0.{number}'
        change(changed)
        return shop.imported(changed)

    clean = saved(lambda m: None)
    for reason, text, hidden in values(shop, person):
        build = saved(lambda m: m['entities'][0]['label'].update({'de-DE': text}))
        pointer = '/entities/0/label/de-DE'
        seen = refused(shop, 'app', build['id'], build['version'], pointer, reason, hidden=hidden)
        finding = next(f for f in seen['findings'] if (f['pointer'], f['reason']) == (pointer, reason))
        # A credential is neither repeated nor ever released; the others need the owner's word.
        assert finding['releasable'] == (reason != 'secret') and ('excerpt' in finding) == (reason != 'secret'), finding
        decision = [{'pointer': pointer, 'reason': reason, 'choice': {'as': 'release'}}]
        after = held(shop.preview('app', build['id'], build['version'], decisions=decision)['offer'])
        assert ((pointer, reason) in after) == (reason == 'secret'), after
    # The name of a field leaves like its value.
    for reason, name in (('person', person.replace(' ', '_').lower()), ('ownRecord', METER)):
        build = saved(lambda m: m['actions'][0].setdefault('inputSchema', {}).setdefault('properties', {}).update({name: {'type': 'string'}}))
        refused(shop, 'app', build['id'], build['version'], f'/actions/0/inputSchema/properties/{name}', reason)
    # Whoever lets a web address go has not let the credential inside it go.
    key = token()
    build = saved(lambda m: m.update({'presentation': {**m.get('presentation', {}), 'icon': 'https://cdn.example.test/i.png?key=' + key}}))
    release = [{'pointer': '/presentation/icon', 'reason': 'webAddress', 'choice': {'as': 'release'}}]
    refused(shop, 'app', build['id'], build['version'], '/presentation/icon', 'secret', release, key)
    build = saved(lambda m: m.update({'runtime': 'service', 'events': ['order.placed'], 'eventDelivery': {'batchSize': 5},
                                      'permissions': sorted({*m['permissions'], 'orders.read', 'events:order.placed'})}))
    release = [{'pointer': '/eventDelivery', 'reason': 'unknownField', 'choice': {'as': 'release'}}]
    refused(shop, 'app', build['id'], build['version'], '/eventDelivery', 'unknownField', release)
    # The card is checked like the document it describes.
    card = {**CARD, 'description': {'de-DE': f'Für {person} gebaut'}, 'publisher': 'Nord nord@werkstatt.example.test'}
    seen = shop.preview('app', clean['id'], clean['version'], card)['offer']
    assert {('/card/description/de-DE', 'person'), ('/card/publisher', 'mailAddress')} <= held(seen), seen['findings']
    passed('a mail address, a phone number, a token, a key of this platform, the name of a customer or guest, a record id and an unlisted field each stop the publication of an app by name')
    return {'id': clean['id'], 'app': 'shelf_care', 'digest': clean['digest']}


def grouped(shop):
    settings = shop.call('/api/merchant/commerce')
    if not any(g['id'] == GROUP['id'] for g in settings['data']['customerGroups']):
        settings['data']['customerGroups'].append(GROUP)
        shop.call('/api/merchant/commerce', settings, method='PUT')


def notice(text, **more):
    """A flow that writes a note for orders of one customer group."""
    names = {'de-DE': 'Hinweis für den Großhandel', 'en-GB': 'Wholesale note', 'es-ES': 'Aviso a mayoristas'}
    said = {'de-DE': text, 'en-GB': 'Check the wholesale order', 'es-ES': 'Revisar el pedido mayorista'}
    return {'name': names, 'active': True, 'event': 'order.placed', 'condition': {'type': 'alwaysValid'}, 'action': 'pipeline',
            'instruction': {}, 'locale': 'de-DE', 'pipeline': {'entry': 'who', 'nodes': [
                {'kind': 'condition', 'id': 'who', 'on_true': 'tell', 'on_false': 'end',
                 'condition': {'type': 'customerGroup', 'values': [GROUP['id']], 'operator': '='}},
                {'kind': 'action', 'id': 'tell', 'action': 'note', 'config': {'instruction': said, **more}, 'next': 'end'},
                {'kind': 'stop', 'id': 'end'}]}}


def flow_story(north, south, server, person, indexed, passed):
    """A flow leaves with a named input in the place of the customer group and arrives switched off in the sandbox."""
    grouped(north)
    place = '/pipeline/nodes/1/config/instruction/de-DE'
    for reason, text, hidden in values(north, person):
        refused(north, 'flow', 'wholesale_note', north.flow('wholesale_note', notice(text)), place, reason, hidden=hidden)
    revision = north.flow('wholesale_note', notice('Bestellung prüfen', ticket='intern 7'))
    refused(north, 'flow', 'wholesale_note', revision, '/pipeline/nodes/1/config/ticket', 'unknownField')
    revision = north.flow('wholesale_note', notice('Bestellung prüfen'))
    group = '/pipeline/nodes/0/condition/values/0'
    seen = refused(north, 'flow', 'wholesale_note', revision, group, 'shopValue')
    finding = next(f for f in seen['findings'] if f['pointer'] == group)
    # Saving named the group after its id, and that name would give the id away.
    assert finding['excerpt'] == f"input:customerGroup:group_{GROUP['id']}", finding
    assert finding['input'] == 'customerGroup' and not finding['releasable'], finding
    assert set(seen['stays']) == {'/active', '/actor'}, seen['stays']
    card = {**CARD, 'title': {'de-DE': 'Hinweis für Bestellungen einer Kundengruppe'}, 'description': {}}
    decisions = decided(seen, {'customerGroup': 'group'})
    ready = north.preview('flow', 'wholesale_note', revision, card, decisions)
    assert ready['offer']['open'] == 0 and not ready['reviews']['releasable'], ready
    north.offer('flow', 'wholesale_note', revision, ready['offer']['offerDigest'], card, decisions, expected=409)
    reviews = north.call(BASE + '/reviews', {'kind': 'flow', 'id': 'wholesale_note', 'version': revision})
    assert reviews['releasable'] and len(reviews['reviews']) == 5, reviews
    made = north.share('flow', 'wholesale_note', revision, card, {'customerGroup': 'group'})
    indexed(server, made['id'])
    entry = south.found('Queremos un aviso para el grupo mayorista')['shared']
    assert [e['id'] for e in entry] == [made['id']] and entry[0]['kind'] == 'flow', entry
    released = south.call(f"{BASE}/{made['id']}")
    assert released['offer']['inputs'] == {'group': 'customerGroup'}, released['offer']
    text = str(released['document'])
    assert GROUP['id'] not in text and 'input:customerGroup:group' in text and 'active' not in released['document'], released
    missing = south.take(made['id'], made['digest'], expected=409)
    assert 'group' in missing['detail'], missing
    south.take(made['id'], made['digest'], {'group': 'no_such_group'}, expected=400)
    taken = south.take(made['id'], made['digest'], {'group': 'business'})['taken']
    there = south.call('/api/automation', session=south.stage)
    mine = next(f['data'] for f in there['flows'] if f['id'] == taken['targetId'])
    # The value the person chose is an input of this shop now, under a name of its own.
    assert mine['active'] is False and mine['pipeline']['nodes'][0]['condition']['values'] == ['input:customerGroup:group_business'], mine
    # The record of its origin names the definition as this shop stores it.
    raw = json.dumps(mine, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
    assert taken['targetDigest'] == hashlib.sha256(raw.encode()).hexdigest(), taken
    assert {i['id']: i['data'] for i in there['inputs']} == {'group_business': {'kind': 'customerGroup', 'value': 'business'}}, there['inputs']
    assert taken['targetId'] not in {f['id'] for f in south.call('/api/automation')['flows']}, 'The flow reached the live shop'
    assert south.take(made['id'], made['digest'], {'group': 'business'})['replayed'] is True
    # Deleted by a person, the flow can be taken over once more; its first record does not stand in the way.
    revision = next(f['revision'] for f in south.call('/api/automation', session=south.stage)['flows'] if f['id'] == taken['targetId'])
    south.call(f"/api/automation/flows/{taken['targetId']}", {'revision': revision}, method='DELETE', session=south.stage)
    again = south.take(made['id'], made['digest'], {'group': 'business'})
    assert again['replayed'] is False and again['taken']['targetId'] == taken['targetId'], again
    assert [t['capability'] for t in south.call(BASE)['taken']].count(made['id']) == 1
    # What came from another shop is not offered again as work of this one.
    changes = south.call(f'/api/environments/{south.environment}/diff')['changes']
    wanted = [{'key': c['key'], 'digest': c['digest']} for c in changes if taken['targetId'] in c['key'] or c['key'].startswith('input:')]
    assert len(wanted) == 2, changes
    south.call(f'/api/environments/{south.environment}/release', {'approve': True, 'selections': wanted})
    live = {f['id']: str(f['revision']) for f in south.call('/api/automation')['flows']}
    again = {'kind': 'flow', 'id': taken['targetId'], 'version': live[taken['targetId']]}
    south.call(BASE + '/reviews', again)
    seen = south.preview(**again, card={**card, 'title': {'es-ES': 'Aviso'}})['offer']
    choices = decided(seen, {'customerGroup': 'group'})
    ready = south.preview(**again, card={**card, 'title': {'es-ES': 'Aviso'}}, decisions=choices)['offer']
    said = south.offer(**again, seen=ready['offerDigest'], card={**card, 'title': {'es-ES': 'Aviso'}}, decisions=choices, expected=409)
    assert 'took this capability over' in said['detail'], said
    passed('a flow leaves with a named input instead of the customer group, arrives switched off in the sandbox and is released there')
    return made


def model_story(north, south, server, indexed, passed):
    """A business model leaves with its price only after a decision, and with inputs for the products it charges."""
    commerce = '/api/merchant/commerce/models/compile'
    line = {'id': 'usage-billing', 'version': '1.0.0', 'products': {'usage-meter': METER},
            'tariffs': {'usage-meter': {'unit': 'reading', 'baseMinor': 1900, 'includedUnits': 100, 'minorPerUnit': 3}}}
    body = {'rootId': 'device-care', 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': [line]}
    preview = north.call(commerce, {**body, 'previewOnly': True})
    published = north.call(commerce, {**body, 'reviewedDigest': preview['reviewedDigest']})
    card = {**CARD, 'title': {'de-DE': 'Abo mit Verbrauch'}, 'description': {'de-DE': 'Monatliches Abo, das nach Nutzung abrechnet'}}
    seen = north.preview('model', 'device-care', '1.0.0', card)['offer']
    reasons = {reason for _, reason in held(seen)}
    assert {'terms', 'shopValue'} <= reasons and 'unknownField' not in reasons, seen['findings']
    decisions = decided(seen, {'product': 'charged_product'})
    ready = north.preview('model', 'device-care', '1.0.0', card, decisions)
    assert ready['offer']['open'] == 0, ready['offer']['findings']
    north.offer('model', 'device-care', '1.0.0', ready['offer']['offerDigest'], card, decisions, expected=409)
    reviews = north.call(BASE + '/reviews', {'kind': 'model', 'id': 'device-care', 'version': '1.0.0'})
    assert reviews['releasable'], reviews
    made = north.share('model', 'device-care', '1.0.0', card, {'product': 'charged_product'})
    indexed(server, made['id'])
    entry = south.found('Una suscripción que cobra según el consumo')['shared']
    assert [e['id'] for e in entry] == [made['id']] and entry[0]['kind'] == 'model', entry
    south.take(made['id'], made['digest'], expected=409)
    taken = south.take(made['id'], made['digest'], {'charged_product': 'coat'})['taken']
    assert taken['targetId'] == 'device-care@1.0.0', taken
    known = south.server.sql(f"SELECT tenant FROM business_model_definitions WHERE model_id='device-care' ORDER BY 1").splitlines()
    assert sorted(known) == sorted([north.id, south.environment]), known
    assert published['digest'], published
    passed('a business model leaves after a decision about its price, with an input for the product it charges, and is published in the sandbox')
    return made


def partner_story(north, south, indexed, passed):
    """A model that pays a partner leaves without a word about who that is; the shop that takes it over names its own."""
    commerce, secret = '/api/merchant/commerce/models/compile', 'partner-of-the-north'
    parts = [{'id': 'digital-access', 'version': '1.0.0', 'products': {'digital-unlock': METER}},
             {'id': 'services', 'version': '1.0.0', 'products': {'service-milestone': 'coat'}}]
    bill = {'kind': 'shared_settlement', 'from': 'digital-access', 'to': 'services', 'settlementGroup': 'bill',
            'shares': [{'partyId': secret, 'role': 'care', 'shareBps': 1250}]}
    body = {'rootId': 'care-with-partner', 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': [bill]}
    preview = north.call(commerce, {**body, 'previewOnly': True})
    published = north.call(commerce, {**body, 'reviewedDigest': preview['reviewedDigest']})
    card = {**CARD, 'title': {'de-DE': 'Pflege mit Partner'}, 'description': {'de-DE': 'Zugang und Pflege durch einen Partner auf einer Rechnung'}}
    model = ('model', 'care-with-partner', '1.0.0')
    seen = north.preview(*model, card)['offer']
    [party] = [finding for finding in seen['findings'] if finding.get('input') == 'partner']
    assert (party['reason'], party['releasable']) == ('shopValue', False) and party['pointer'].endswith('/shares/0/partyId'), party
    decisions, named = decided(seen), {}
    for one in decisions:
        kind = next(finding.get('input') for finding in seen['findings'] if finding['pointer'] == one['pointer'] and finding['reason'] == one['reason'])
        if kind:
            value = seen_value(seen, one['pointer'])
            one['choice'] = {'as': 'input', 'name': named.setdefault((kind, value), f'{kind}_{len(named)}')}
    north.call(BASE + '/reviews', dict(zip(('kind', 'id', 'version'), model)))
    ready = north.preview(*model, card, decisions)
    assert ready['offer']['open'] == 0 and ready['reviews']['releasable'], ready
    made = north.offer(*model, ready['offer']['offerDigest'], card, decisions)
    indexed(north.server, made['id'])
    detail = south.call(f"{BASE}/{made['id']}")
    said = json.dumps(detail)
    assert secret not in said and published['digest'] not in said, 'The offer tells who the publisher pays'
    asked = {kind: name for (kind, _), name in named.items() if kind == 'partner'}
    assert detail['shares'] == [{'model': 'care-with-partner@1.0.0', 'input': asked['partner'], 'role': 'care', 'shareBps': 1250}], detail['shares']
    own = [one['id'] for one in south.call('/api/merchant/products?limit=5')['elements']]
    products = [name for (kind, _), name in named.items() if kind == 'product']
    values = {**dict(zip(products, own)), asked['partner']: 'partner-of-the-south'}
    for wrong in ('merchant', 'input:partner:care', 'two words', 'care@example.test'):
        refused = south.take(made['id'], made['digest'], {**values, asked['partner']: wrong}, expected=400)
        assert refused['pointer'] == '/inputs/' + asked['partner'], (wrong, refused)
    south.take(made['id'], made['digest'], values)
    paid = south.server.sql(f"SELECT DISTINCT definition#>>'{{values,relations,0,shares,0,partyId}}' FROM business_model_definitions WHERE model_id='care-with-partner' AND tenant='{south.environment}'")
    assert paid == 'partner-of-the-south', paid
    passed('a model with a share for a partner leaves without the name; the other shop sees role and size and names a partner of its own')


def seen_value(offer, pointer):
    """The value at a place of an offer, as its owner sees it."""
    return next((json.dumps(field['value']) for field in offer['leaving'] if field['pointer'] == pointer), pointer)
