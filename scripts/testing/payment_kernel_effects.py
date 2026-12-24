"""Kernel money effects run through the shop's own payment ledger: one provider call, its reference, and no invented confirmation."""
import hashlib
import json
import time
import uuid

from testing.eis_contract_suite import DTC_BLUEPRINT

EIS = '/api/merchant/commerce/eis/'


def run(ctx):
    call, purchase, wait, sql, ah, reference, calls, base = (
        ctx[k] for k in ('call', 'purchase', 'wait', 'sql', 'ah', 'reference', 'calls', 'base'))
    model = 'effect-' + uuid.uuid4().hex[:8]
    shop, email = {'x-tenant': 'workshop'}, f'effect-buyer-{uuid.uuid4().hex[:8]}@example.test'
    address = {'name': 'Effect Buyer', 'firstName': 'Effect', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
               'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
    signed_in = call('/store-api/account/register', {'name': 'Effect Buyer', 'firstName': 'Effect', 'lastName': 'Buyer', 'email': email,
                                                     'password': 'Synthetic-effects-2026!', 'billingAddress': address, 'shippingAddress': address}, shop)
    account = sql(f"SELECT id FROM customers WHERE tenant='workshop' AND email='{email}';")
    parties = {'effect-merchant': 'party:effect-merchant', 'effect-colleague': 'party:effect-colleague', 'effect-buyer': account}
    call(EIS + 'setup', {
        'principals': [{'id': i, 'partyRef': parties[i], 'displayKind': kind, 'active': True}
                       for i, kind in (('effect-merchant', 'operator'), ('effect-colleague', 'operator'), ('effect-buyer', 'customer'))],
        'mandates': [{'id': 'effect-' + i, 'principalId': i, 'role': role, 'allowedActions': ['*'], 'active': True}
                     for i, role in (('effect-merchant', 'merchant'), ('effect-colleague', 'merchant'), ('effect-buyer', 'buyer'))],
        'blueprints': [{**DTC_BLUEPRINT, 'modelId': model, 'version': '1.0.0'}],
        'offers': [{'id': model, 'modelLockId': model + '@1.0.0', 'offerVersion': 1,
                    'parameters': {'unitMinor': 2500, 'currency': 'EUR'}, 'active': True}],
    }, ah)

    def execute(verb, args, principal='effect-merchant', key=None, headers=None, expected=200, prefix=EIS):
        return call(prefix + 'execute', {'verb': verb, 'args': args, 'principalId': principal,
                                         'idempotencyKey': key or uuid.uuid4().hex}, headers or ah, expected=expected)

    def ready_obligation():
        quote = execute('request_quote', {'offerId': model, 'offerVersion': 1, 'valuationInput': {
            'selectionKey': uuid.uuid4().hex, 'unitMinor': 2500, 'quantity': 1, 'usageUnits': 0, 'taxBps': 0, 'currency': 'EUR'}})
        agreement = execute('commit_agreement', {'quoteId': quote['result']['quote']['id']}, 'effect-buyer')['result']['agreement']['id']
        space = call(EIS + 'action-space?agreementId=' + agreement + '&principalId=effect-merchant', h=ah)
        return next(a['defaults'] for a in space['actions'] if a['verb'] == 'submit_attestation')

    def attest(action, payload, key=None, node=None, **how):
        node = node or ready_obligation()
        return execute('submit_attestation', {
            'agreementId': node['agreementId'], 'obligationId': node['obligationId'], 'attestationType': node['attestationType'],
            'proofDigest': hashlib.sha256(action.encode()).hexdigest(),
            'outboxEffect': {'adapterId': 'effect.psp', 'action': action, 'payload': payload, 'dispatchOutsideTx': True},
        }, key=key, **how)

    def settled(effect):
        """Reconciliation reads the job; it never sends a second payment command."""
        for _ in range(100):
            answer = execute('reconcile_effect', {'effectId': effect['id']})
            if answer['externalStatus'] != 'unknown':
                return answer['result']['outboxEffect']
            time.sleep(.1)
        raise AssertionError(answer)

    def provider_calls(attempt, operation):
        return [c for c in calls if c.get('attemptId') == attempt and c['operation'] == operation]

    order, shopper = purchase()
    attempt = order['payment']['attemptId']
    wait(attempt, shopper, 'ready')
    reference[attempt] = 'approved'
    call('/store-api/payments/' + attempt + '/reconcile', {}, {**shopper, 'Idempotency-Key': uuid.uuid4().hex})
    total = wait(attempt, shopper, 'authorized')['amountMinor']

    # The effect is only as far as the ledger job; the provider's reference confirms it.
    key, node = uuid.uuid4().hex, ready_obligation()
    queued = attest('capture', {'orderId': order['id'], 'currency': 'EUR'}, key, node)
    assert queued['externalStatus'] in ('unknown', 'confirmed'), queued
    effect = queued['result']['outboxEffect']
    captured = settled(effect)
    assert captured['state'] == 'confirmed' and captured['externalRef'] == 'CAP-' + attempt, captured
    wait(attempt, shopper, 'captured')
    assert len(provider_calls(attempt, 'capture')) == 1, provider_calls(attempt, 'capture')
    # A repeat finds the confirmed effect done, and the key of one person starts nothing for another one.
    assert attest('capture', {'orderId': order['id'], 'currency': 'EUR'}, key, node)['result']['outboxEffect'] == captured
    attest('capture', {'orderId': order['id'], 'currency': 'EUR'}, key, node, principal='effect-colleague', expected=409)
    assert len(provider_calls(attempt, 'capture')) == 1

    refund = settled(attest('refund', {'paymentId': attempt, 'amountMinor': 100})['result']['outboxEffect'])
    assert refund['state'] == 'confirmed' and refund['externalRef'].startswith('REFUND-'), refund
    assert wait(attempt, shopper, 'partially_refunded')['refundedMinor'] == 100
    before = len(calls)
    for payload, reason in [
        ({'paymentId': attempt, 'amountMinor': total}, 'remaining captured amount'),
        ({'paymentId': attempt, 'amountMinor': 1, 'currency': 'USD'}, 'another currency'),
        ({'paymentId': 'no-such-payment', 'amountMinor': 1}, 'not found'),
        # The former default: no provider and no payment used to be reported as confirmed money.
        ({'amountMinor': 2500, 'currency': 'EUR', 'sandboxUrl': base}, 'No payment provider'),
    ]:
        refused = attest('refund', payload)
        row = refused['result']['outboxEffect']
        assert refused['externalStatus'] == 'failed' and row.get('externalRef') is None and reason in row['lastError'], refused
        assert execute('reconcile_effect', {'effectId': row['id']})['externalStatus'] == 'failed'
    assert attest('authorize_capture', {'paymentId': attempt})['externalStatus'] == 'failed'
    assert len(calls) == before and wait(attempt, shopper, 'partially_refunded')['refundedMinor'] == 100

    # Nobody speaks for the buyer without signing in, least of all to move money. `eis_access_checks` covers the signed-in buyer.
    node = ready_obligation()
    asked = {'node': node, 'principal': 'effect-buyer', 'prefix': '/store-api/commerce/eis/'}
    payment = {'paymentId': attempt, 'amountMinor': 1}
    denied = attest('refund', payment, headers={**shop, 'x-customer-token': signed_in['customerToken']}, expected=403, **asked)
    assert 'external effect' in json.dumps(denied), denied
    # Without that customer's login nobody even acts in their name.
    attest('refund', payment, headers=shop, expected=401, **asked)
    assert sql("SELECT count(*) FROM kernel_outbox_effects WHERE tenant='workshop' AND adapter_id='effect.psp' AND state='confirmed';") == '2'
    print('PASS kernel capture and refund effects run once through the payment ledger, confirm only with the provider reference and refuse missing payments, foreign amounts and callers who only name the buyer')

