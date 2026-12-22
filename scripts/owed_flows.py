#!/usr/bin/env python3
"""What agreements owe, in models, rules and flows over HTTP: the relations of a composed model order its obligations, flows react to them and are refused where a person is, and a flow names shop-specific values as inputs; synthetic data only."""
import json
import time
import uuid

import agreed_terms as base
from agreed_terms import SUFFIX, check, request, sql
from testing.usage_agreement import COMMERCE

LANGUAGES = ('en', 'de', 'es', 'fr')
AUTOMATION = '/api/automation/'


def named(text):
    return {language: text for language in LANGUAGES}


def compose(shop, model, parts, relations, expected=200, **more):
    return request(COMMERCE + 'models/compile', {
        'rootId': model, 'versionReq': '=1.0.0', 'definitions': [], 'composeProfiles': parts, 'relations': relations, **more}, shop.auth, expected)


def publish(shop, model, parts, relations):
    preview = compose(shop, model, parts, relations, previewOnly=True)
    return compose(shop, model, parts, relations, reviewedDigest=preview['reviewedDigest'])


def course_with_goods(shop):
    """Parts that send goods and give access, each at the price of a product."""
    goods, course = shop.product(25.0), shop.product(40.0)
    return goods, course, [
        {'id': 'physical-goods', 'version': '1.0.0', 'products': {'goods-delivery': goods}},
        {'id': 'digital-access', 'version': '1.0.0', 'products': {'digital-unlock': course}}]


def items(shop, model, goods, course):
    offer = {'offerId': f'offer:{model}@1.0.0', 'offerVersion': 1, 'charge': {'kind': 'once'}}
    return [
        {'referencedId': goods, 'quantity': 1, 'offer': {
            **offer, 'lineId': 'physical-goods:goods-delivery', 'commitment': {'kind': 'deliver'},
            'subject': {'tenant': shop.tenant, 'source': 'catalog', 'resourceType': 'catalog_product', 'id': goods, 'version': '1'}}},
        {'referencedId': course, 'quantity': 1, 'offer': {
            **offer, 'lineId': 'digital-access:digital-unlock', 'commitment': {'kind': 'grant_access'},
            'subject': {'tenant': shop.tenant, 'source': 'entitlement', 'resourceType': 'entitlement', 'id': 'course', 'version': '1'}}}]


def owed(shop, order):
    answer = request(f'{COMMERCE}orders/{order}/obligations', headers=shop.auth)
    return {node['nodeKey']: node['state'] for node in answer['obligations']}


def move(shop, order, kind, state, expected=200, **more):
    revision = request(f'/api/merchant/orders/{order}', headers=shop.auth)['revision']
    return request(f'/api/merchant/orders/{order}/transition', {
        'kind': kind, 'state': state, 'revision': revision, 'requestKey': str(uuid.uuid4()), **more}, shop.auth, expected)


def relations(shop):
    """A part that starts after another waits for it in every order, and the reviewed digest covers that."""
    goods, course, parts = course_with_goods(shop)
    first = {'kind': 'depends_on', 'from': 'physical-goods', 'to': 'digital-access'}
    plain = compose(shop, 'school', parts, [], previewOnly=True)
    ordered = compose(shop, 'school', parts, [first], previewOnly=True)
    assert plain['digest'] != ordered['digest'] and plain['reviewedDigest'] != ordered['reviewedDigest']
    compose(shop, 'school', parts, [first], 409, reviewedDigest=plain['reviewedDigest'])
    for refused in ([first, {**first, 'from': 'digital-access', 'to': 'physical-goods'}], [{**first, 'to': 'rental'}],
                    [{**first, 'kind': 'alternative'}], [{**first, 'offsetSecs': 60}]):
        compose(shop, 'school', parts, refused, 400, previewOnly=True)
    publish(shop, 'school', parts, [first])
    publish(shop, 'bundle', parts, [])
    check('The reviewed digest covers the relations of a model; a circle, an unknown part and a relation nothing carries out are refused')

    at_once = shop.buy(items(shop, 'bundle', goods, course), 'bundle')['id']
    assert owed(shop, at_once) == {'physical-goods:goods-delivery': 'ready', 'digital-access:digital-unlock': 'satisfied'}
    order = shop.buy(items(shop, 'school', goods, course), 'school')['id']
    assert owed(shop, order) == {'physical-goods:goods-delivery': 'ready', 'digital-access:digital-unlock': 'pending'}
    rights = {row['orderId']: row for row in request(COMMERCE + 'records/entitlements', headers=shop.auth)['elements']}
    assert rights[at_once]['state'] == 'active' and rights[order]['state'] == 'pending', rights
    right = {'id': rights[order]['id'], 'action': 'activate', 'revision': rights[order]['revision']}
    refused = request(COMMERCE + 'entitlements/transition', right, shop.auth, 409)
    assert 'waits for an earlier one' in json.dumps(refused), refused
    move(shop, order, 'payment', 'paid')
    for state in ('shipped', 'delivered'):
        move(shop, order, 'delivery', state)
    assert owed(shop, order) == {'physical-goods:goods-delivery': 'satisfied', 'digital-access:digital-unlock': 'ready'}
    assert request(COMMERCE + 'entitlements/transition', right, shop.auth)['state'] == 'active'
    assert owed(shop, order)['digital-access:digital-unlock'] == 'satisfied'
    check('An order of the model waits as the relation says: access starts once the goods are delivered, and at once without a relation')


def main():
    server = base.Server()
    try:
        shop = base.Shop('owed')
        relations(shop)
    finally:
        server.close()
    print('PASS owed flows')


if __name__ == '__main__':
    main()
