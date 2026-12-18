#!/usr/bin/env python3
"""Exercise real task dispatch, instance isolation, approval, validation and cross-channel receipts on an isolated test server."""
from pathlib import Path
import os
import sys
import uuid

sys.path.append(str(Path(__file__).resolve().parents[1]))
from modular_commerce_p03 import req


def same_receipt_across_channels():
    suffix = uuid.uuid4().hex[:12]
    account = req('/api/auth/register', {
        'workspaceId': 'tasks-' + suffix, 'workspaceName': 'Task contract suite', 'name': 'Task owner',
        'email': f'tasks-{suffix}@example.test', 'password': 'Synthetic-task-test-2026!',
    })
    shop = account['workspace']
    merchant = {'x-tenant': shop, 'Authorization': 'Bearer ' + account['token']}
    buyer = {'x-tenant': shop, 'x-commerce-buyer-token': uuid.uuid4().hex}
    model = {'id': 'training-' + suffix, 'version': '1.0.0', 'entries': [
        {'kind': 'capability', 'entryId': key, 'capability': 'orders.fulfilment', 'version': '^1'}
        for key in ('lecture', 'laboratory')]}
    model_id = model['id']
    lock = req('/api/merchant/commerce/models/compile', {'rootId': model_id, 'definitions': [model]}, merchant)
    plans = {channel: req(f'/api/merchant/commerce/tasks/{model_id}/{channel}', headers=merchant)
             for channel in ('agent', 'admin', 'embed', 'storefront')}
    for channel, plan in plans.items():
        assert not plan['missingBindings'] and {t['instanceId'] for t in plan['tasks']} == {'lecture', 'laboratory'}
        assert len({t['id'] for t in plan['tasks']}) == len(plan['tasks'])
        for task in plan['tasks']:
            for action in task['actions']:
                binding = action['contract']
                assert action['operation'] == binding['name'] and binding['outputSchema']['required']
                if channel in ('embed', 'storefront'):
                    assert binding['facts']['audience'] == 'shopper'
    assert req('/store-api/commerce/tasks/' + model_id, headers=buyer)['surface'] == plans['storefront']
    embed = req('/store-api/commerce/tasks/' + model_id + '?channel=embed', headers=buyer)
    assert embed['surface'] == plans['embed'] and f'tenant="{shop}"' in embed['embedTag']
    req('/store-api/commerce/tasks/' + model_id + '?channel=admin', headers=buyer, expected=400)

    def mcp(name, args, headers=merchant):
        result = req('/mcp', {'jsonrpc': '2.0', 'id': 42, 'method': 'tools/call',
                               'params': {'name': name, 'arguments': args}}, headers)['result']
        assert not result.get('isError'), result
        return result['structuredContent']

    assert mcp('commerce.tasks.plan', {'profileId': model_id, 'channel': 'agent'}) == plans['agent']
    discover = {'q': 'commerce.offers.request', 'profileId': model_id, 'channel': 'storefront', 'includeSchema': True}
    tools = mcp('commerce.tools.discover', discover)['tools']
    assert len(tools) == 2 and all(t['contract']['name'] == discover['q'] for t in tools)
    assert mcp('commerce.tools.discover', {**discover, 'state': 'not-valid'})['tools'] == []

    executed = set()

    def call(channel, name, args, confirm=False, expected=200, headers=None):
        task, action = next((t, a) for t in plans[channel]['tasks'] for a in t['actions']
                            if a['operation'] == name and t['instanceId'] == 'lecture')
        public = channel in ('storefront', 'embed')
        path = ('/store-api' if public else '/api/merchant') + '/commerce/tasks/invoke'
        response = req(path, {'profileId': model_id, 'channel': channel, 'taskId': task['id'],
                          'actionId': action['id'], 'arguments': args, 'confirm': confirm,
                          'state': task['initialState']}, headers or (buyer if public else merchant), expected=expected)
        if response.get('status') == 'ok':
            executed.add(name)
        return response

    offer = {'offerId': 'class', 'offerVersion': 1, 'modelId': model_id, 'modelVersion': '1.0.0',
             'compiledDigest': lock['digest'], 'currency': 'EUR', 'ttlSeconds': 180, 'lines': [
                 {'entry': 'lecture', 'subject': {'tenant': shop, 'source': 'app:course', 'resourceType': 'access',
                                                  'id': 'class-1', 'version': '1'},
                  'commitment': {'kind': 'grant_access'},
                  'charge': {'kind': 'recurring', 'period': 'month', 'timing': 'advance'},
                  'grossMinor': 119, 'taxRateBasisPoints': 1900}]}
    assert call('admin', 'commerce.offers.publish', offer)['status'] == 'requiresApproval'
    assert call('storefront', 'commerce.offers.list', {'profileId': 'other'})['status'] == 'rejected'
    assert call('storefront', 'commerce.offers.list', {'profileId': model_id})['data']['offers'] == []
    call('admin', 'commerce.offers.publish', offer, True, 401, headers=buyer)
    assert call('admin', 'commerce.offers.publish', offer, True)['status'] == 'ok'
    assert len(call('storefront', 'commerce.offers.list', {'profileId': model_id})['data']['offers']) == 1
    assert call('embed', 'commerce.offers.request', {})['status'] == 'needsInput'
    quote = call('storefront', 'commerce.offers.request', {'offerId': 'class', 'offerVersion': 1, 'quantity': 2})
    assert quote['status'] == 'ok' and quote['data']['terms']['dueNowMinor'] == 238, quote
    key = {'quoteId': quote['data']['quoteId'], 'idempotencyKey': 'same-receipt-' + suffix}
    assert call('storefront', 'commerce.quotes.confirm', key)['status'] == 'requiresApproval'
    result = call('embed', 'commerce.quotes.confirm', key, True)
    assert result['status'] == 'ok' and result['nextState'] == 'committed', result
    assert call('storefront', 'commerce.quotes.confirm', key, True) == result
    assert call('storefront', 'commerce.quotes.receipt', key)['data'] == result['data']
    assert mcp('commerce.quotes.receipt', key, {**merchant, **buyer}) == result['data']
    assert call('embed', 'commerce.quotes.receipt', key,
                headers={**buyer, 'x-commerce-buyer-token': uuid.uuid4().hex})['status'] == 'rejected'
    assert req('/api/merchant/commerce/agreements/' + result['data']['agreementId'],
               headers=merchant)['acceptance'] == result['data']
    prepared = call('agent', 'commerce.offers.quote', {'offerId': 'class', 'offerVersion': 1, 'quantity': 1})['data']
    accepted = call('admin', 'commerce.quotes.accept',
                    {'quoteId': prepared['quoteId'], 'idempotencyKey': 'merchant-' + suffix}, True)['data']
    agreement = req('/api/merchant/commerce/agreements/' + accepted['agreementId'], headers=merchant)
    assert call('agent', 'commerce.agreements.settle', {'agreementId': accepted['agreementId'],
                                                       'revision': agreement['revision']})['status'] == 'conflict'
    manual = req('/api/merchant/commerce/agreements',
                 {'modelId': model_id, 'modelVersion': '1.0.0', 'compiledDigest': lock['digest'],
                  'obligations': ['manual-review'], 'openObligations': 1}, merchant)
    assert call('agent', 'commerce.agreements.settle', {'agreementId': manual['agreementId'],
                                                       'revision': manual['revision']})['data']['status'] == 'settled'
    req('/api/merchant/commerce/models/compile',
        {'rootId': model_id, 'definitions': [{**model, 'version': '2.0.0'}]}, merchant)
    call('storefront', 'commerce.quotes.confirm', key, True, 403)
    print('PASS task bindings, two instances, scoped views, validation, approval, persisted receipt and replay')

    # Resolve all channels and prove that every distinct action reaches the shared validator.
    operations = {}
    fixtures = Path(__file__).resolve().parents[2] / 'crates/host/profiles'
    for fixture in sorted(fixtures.glob('*.json')):
        for channel in ('agent', 'admin', 'embed', 'storefront'):
            plan = req(f'/api/merchant/commerce/tasks/{fixture.stem}/{channel}', headers=merchant)
            assert plan['tasks'] and not plan['missingBindings'], (fixture, channel)
            for task in plan['tasks']:
                for action in task['actions']:
                    operations.setdefault(action['operation'], (plan, task, action))
    def exercise(operation, args, expected='ok', headers=None):
        plan, task, action = operations[operation]
        body = {'profileId': plan['profileId'], 'channel': plan['channel'], 'taskId': task['id'],
                'state': task['initialState'], 'actionId': action['id'], 'arguments': args, 'confirm': True}
        result = req('/api/merchant/commerce/tasks/invoke', body, headers or merchant)
        assert result['status'] == expected, (operation, result)
        if expected == 'ok':
            executed.add(operation)
            assert result['nextState'] == action['toState']
            assert set(action['contract']['outputSchema']['required']) <= result['data'].keys()
            return result['data']
    for operation in operations:
        exercise(operation, [], 'needsInput')
    for name in ('catalog.search', 'merchant.products'):
        page = exercise(name, {'limit': 2})
        assert isinstance(page['elements'], list) and len(page['elements']) <= 2
    product = next(p['id'] for p in exercise('catalog.search', {'limit': 50})['elements'] if p.get('stock', 0) >= 3)
    cart = exercise('cart.create', {})
    shopper = {**merchant, 'sw-context-token': cart['token']}
    cart = exercise('cart.replace', {'revision': cart['revision'], 'items': [{'id': product, 'quantity': 3}]}, headers=shopper)
    assert exercise('cart.quote', {}, headers=shopper)['revision'] == cart['revision']
    address = {'name': 'Test Buyer', 'firstName': 'Test', 'lastName': 'Buyer', 'street': 'Testweg 1',
               'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
    checkout = {'address': address, 'billingAddress': address, 'customerEmail': f'buyer-{suffix}@example.test'}
    exercise('checkout.select', {'revision': cart['revision'], 'checkout': checkout}, headers=shopper)
    purchase = {'idempotency_key': 'purchase-' + suffix}
    order = exercise('checkout.complete', purchase, headers=shopper)
    assert exercise('checkout.complete', purchase, headers=shopper)['id'] == order['id']
    split_delivery = {'id': order['id'], 'revision': order['revision'], 'deliveryIndex': 0,
                      'positions': [{'id': product, 'quantity': 1}], 'requestKey': 'delivery-' + suffix}
    assert len(exercise('merchant.delivery.split', split_delivery)['deliveries']) == 2
    pool = {'resourceKey': 'bench'}
    exercise('commerce.capacity.pool.save', {**pool, 'unit': 'seat', 'totalCapacity': 1})
    window = {**pool, 'startsAt': 1000, 'endsAt': 2000, 'quantity': 1}
    allocation = exercise('commerce.capacity.reserve', window)
    exercise('commerce.capacity.reserve', window, 'conflict')
    assert exercise('commerce.capacity.release', {'id': allocation['id']})['released']
    order = {'orderId': 'test-order'}
    rental = exercise('commerce.rentals.create', {**order, **pool, 'depositMinor': 100})
    transition = {'id': rental['id'], 'revision': rental['revision'], 'action': 'handover'}
    exercise('commerce.rentals.transition', transition)
    exercise('commerce.rentals.transition', transition, 'conflict')
    grant = exercise('commerce.entitlements.grant', {**order, 'subjectId': 'class', 'holderId': 'buyer', 'paid': True})
    exercise('commerce.entitlements.transition', {'id': grant['id'], 'revision': grant['revision'], 'action': 'suspend'})
    assert not exercise('commerce.reconcile', {**order, 'openBalanceMinor': 100})['settled']
    usage = {'subscriptionId': 'meter', 'periodKey': '2026-01', 'meterUnit': 'reading'}
    event = {**usage, 'externalEventId': 'original', 'source': 'gateway', 'quantity': 6}
    assert exercise('commerce.metering.record', event)['acceptedAsNew']
    assert not exercise('commerce.metering.record', event)['acceptedAsNew']
    rate = {**usage, 'tariffVersion': 'v1', 'currency': 'EUR',
            'tariff': {'baseMinor': 10, 'includedUnits': 1, 'minorPerUnit': 2}}
    assert exercise('commerce.metering.rate', rate)['rated']['totalMinor'] == 20
    split = {'currency': 'EUR', 'currencyScale': 2, 'grossMinor': 100, 'shares': [
        {'partyId': 'seller', 'role': 'executor', 'obligationId': 'seller', 'shareMinor': 90, 'providerVerified': True},
        {'partyId': 'operator', 'role': 'commission', 'obligationId': 'fee', 'shareMinor': 10, 'providerVerified': False}]}
    revision = exercise('commerce.splits.record', {**order, 'split': split})['revision']
    exercise('commerce.splits.release', {**order, 'partyId': 'operator', 'revision': revision}, 'conflict')
    assert exercise('commerce.splits.release', {**order, 'partyId': 'seller', 'revision': revision})['releasedMinor'] == 90
    refund = exercise('commerce.splits.refund', {**order, 'refundMinor': 30, 'revision': revision + 1})
    assert sum(line[1] for line in refund['parts']) == 30
    assert executed == set(operations), set(operations) - executed
    print(f'PASS {len(operations)} distinct actions executed and rejected malformed inputs, live effects checked')


if __name__ == '__main__':
    assert os.environ.get('BASE_URL'), 'Set BASE_URL to an isolated local test server'
    same_receipt_across_channels()
