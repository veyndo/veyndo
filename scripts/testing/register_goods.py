"""What a merchant records at a register sale after it was made: goods the buyer brings back, and the hand-over of goods that still wait for their buyer."""
import uuid

from testing import kernel_ledger
from testing.counter_offers import COMMERCE, product


def verify(call, command, owner, member, foreign, address):
    """`call(path, body, headers, status=)` and `command(operation, body, headers, status=)` belong to the suite; `member` may read orders but not change them."""
    shop, tag = owner['x-tenant'], uuid.uuid4().hex[:8]
    mug, vase = product(call, owner, 'Register mug'), product(call, owner, 'Register vase')
    account = next(method['id'] for method in command('context')['options']['payments'] if method['mode'] == 'manual')

    def sell(items, on_account=False):
        cart = command('create')['cart']
        lines = [{'id': id, 'quantity': quantity} for id, quantity in items]
        cart = command('replace', {'cartToken': cart['token'], 'revision': cart['revision'], 'items': lines})
        paid = {'tenderMinor': cart['price']['totalMinor']}
        if on_account:
            wanted = {**cart['checkout'], 'paymentMethodId': account, 'customerEmail': f'goods{tag}@example.test', 'billingAddress': address}
            cart, paid = command('select', {'cartToken': cart['token'], 'revision': cart['revision'], 'checkout': wanted}), {}
        return command('complete', {'cartToken': cart['token'], 'revision': cart['revision'], 'requestKey': 'goods-' + cart['id'],
                                    'totalMinor': cart['price']['totalMinor'], **paid})['id']

    def read(order):
        return call('/api/merchant/orders/' + order, None, owner)

    def step(order, id):
        return next((action for action in read(order)['workflow']['actions'] if action['id'] == id), None)

    def move(order, kind, state, status=200, headers=owner, **more):
        return call(f'/api/merchant/orders/{order}/transition', {'revision': read(order)['revision'], 'kind': kind, 'state': state, **more}, headers, status=status)

    def stock(id):
        return command('catalog', {'productIds': [id], 'cartToken': command('create')['cart']['token']})['elements'][0]['stock']

    def owes(order):
        steps = call(f'{COMMERCE}orders/{order}/obligations', None, owner)['obligations']
        return {entry['nodeKey'] for entry in steps if entry['state'] in ('ready', 'pending')}

    # A completed cash sale: two of three mugs come back, one of them broken. The stock gets one, the drawer pays both.
    sale = sell([(mug, 3), (vase, 1)])
    order, on_hand = read(sale), (stock(mug), stock(vase))
    assert (order['state'], order['workflow']['atRegister'], order['workflow']['openObligations']) == ('completed', True, []), order['workflow']
    offer = step(sale, 'goods_back')
    assert sorted((part['id'], part['quantity'], part['restock']) for part in offer['positions']) == sorted([(mug, 3, 3), (vase, 1, 1)]), offer
    assert offer['refunds'] == ['paid', 'owed'], offer
    back = {'positions': [{'id': mug, 'quantity': 2}], 'restock': [{'id': mug, 'quantity': 1}], 'refund': 'paid'}
    move(sale, 'return', 'received', 403, member, **back)
    call(f'/api/merchant/orders/{sale}/transition', {'revision': order['revision'], 'kind': 'return', 'state': 'received', **back}, foreign, status=404)
    would = move(sale, 'return', 'received', preview=True, **back)
    assert would['returns'][-1]['refundMinor'] == 5000 and read(sale)['revision'] == order['revision'] and (stock(mug), stock(vase)) == on_hand
    # A wrong flag is named and never read as "take the step".
    refused = move(sale, 'return', 'received', 400, preview='yes', **back)
    assert 'preview' in refused['errors'][0]['detail'] and read(sale)['revision'] == order['revision'], refused
    request = {'revision': order['revision'], 'requestKey': 'back-' + tag, **back}
    first, again = (move(sale, 'return', 'received', **request) for _ in range(2))
    assert first == again and (stock(mug), stock(vase)) == (on_hand[0] + 1, on_hand[1])
    order = read(sale)
    assert (order['state'], order['payment']['state'], order['payment']['refundedMinor']) == ('completed', 'partially_refunded', 5000), order['payment']
    assert owes(sale) == set() and sorted((part['id'], part['quantity']) for part in step(sale, 'goods_back')['positions']) == sorted([(mug, 1), (vase, 1)])
    # The history names the person, the pieces, those the stock has again, and the money.
    entry = next(entry for entry in order['activity'] if entry['kind'] == 'return')
    assert entry['actorName'] == 'Cashier test owner' and entry['data']['restocked'] == back['restock'], entry
    assert [part['quantity'] for part in entry['data']['coming']] == [2]
    assert any(entry['data'].get('kind') == 'payment' and entry['data'].get('state') == 'partially_refunded' for entry in order['activity']), order['activity']
    # An exchange: the vase comes back, nobody gets money, and the finished sale stays as it is.
    move(sale, 'return', 'received', preview=None, positions=[{'id': vase, 'quantity': 1}], restock=[{'id': vase, 'quantity': 1}])
    assert (stock(mug), stock(vase)) == (on_hand[0] + 1, on_hand[1] + 1) and read(sale)['payment']['refundedMinor'] == 5000
    move(sale, 'return', 'received', 409, positions=[{'id': vase, 'quantity': 1}], restock=[{'id': vase, 'quantity': 1}])
    kernel_ledger.check(shop, [sale])
    print('PASS goods that come back after a completed register sale are recorded at it: the stock gets the sellable pieces once, the buyer the money, and the history the person')

    # Ten euros went back before the goods did. They are part of the price, so the drawer pays only the rest, and the preview says so.
    sale = sell([(mug, 2)])
    move(sale, 'payment', 'refunded', amountMinor=1000)
    back = {'positions': [{'id': mug, 'quantity': 2}], 'restock': [{'id': mug, 'quantity': 2}]}
    would = move(sale, 'return', 'received', preview=True, refund='owed', **back)
    assert [step['owed']['amountMinor'] for step in would['workflow']['openObligations'] if step.get('owed')] == [4000], would['workflow']
    done = move(sale, 'return', 'received', refund='paid', **back)
    assert (done['returns'][-1]['refundMinor'], done['payment']['refundedMinor'], done['payment']['state']) == (5000, 5000, 'refunded'), done['payment']
    assert owes(sale) == set()
    kernel_ledger.check(shop, [sale])

    def shipping(order):
        """The steps of an order that are about a carrier: shipping itself, a parcel of its own, and what the agreement waits for."""
        flow = read(order)['workflow']
        steps = [action['id'] for action in flow['actions'] if action['state'] == 'shipped']
        steps += [f"split_{split['deliveryIndex']}" for split in flow.get('shipmentSplits') or [] if split['enabled']]
        return steps + [entry['obligation'] for entry in flow['openObligations'] if entry['obligation'] == 'veyndo:obligation:shipment']

    # A sale on account is settled later. Whether its goods left is for the merchant to say, so it can be shipped or handed over.
    later = sell([(mug, 1)], on_account=True)
    assert step(later, 'hand_over') is None and shipping(later) and not read(later)['workflow']['atRegister'], read(later)['workflow']
    move(later, 'payment', 'paid')
    order = read(later)
    assert (order['state'], order['deliveries'][0]['state']) == ('placed', 'open') and shipping(later) and step(later, 'hand_over')['enabled']
    # The same state with money that was taken at the register is what a sale before the automatic hand-over looks like.
    earlier = sell([(mug, 1)], on_account=True)
    move(earlier, 'payment', 'paid')
    kernel_ledger.query("""UPDATE orders SET data=jsonb_set(data,'{payment,provider}','"cash"') WHERE tenant=:'shop' AND id=:'order' RETURNING 1;""", shop=shop, order=earlier)
    assert shipping(earlier) == [] and read(earlier)['workflow']['atRegister'] and step(earlier, 'hand_over')['enabled'], read(earlier)['workflow']
    assert 'takenAlong' in str(move(earlier, 'delivery', 'shipped', 409))
    # The list of what its agreement still waits for says the same: the hand-over, and no parcel.
    agreed = call(f'{COMMERCE}orders/{earlier}/obligations', None, owner)
    waits = [(step['nodeKey'], step['waitsFor']) for step in agreed['obligations'] if step['state'] in ('ready', 'pending')]
    assert (agreed['open'], waits) == (1, [('attest_delivery', [])]), waits
    for sold in (later, earlier):
        move(sold, 'delivery', 'delivered', 403, member, action='hand_over')
        done = move(sold, 'delivery', 'delivered', action='hand_over')
        assert (done['state'], done['deliveries'][0]['state'], owes(sold)) == ('completed', 'delivered', set()), (done['state'], owes(sold))
        assert step(sold, 'hand_over') is None and shipping(sold) == [] and step(sold, 'goods_back')
        move(sold, 'delivery', 'delivered', 409, action='hand_over')
        handed = next(entry for entry in read(sold)['activity'] if entry['data'].get('takenAlong'))
        assert handed['actorName'] == 'Cashier test owner', handed
    print('PASS a sale paid at the register asks for no shipping, and goods that still wait for their buyer are handed over in one step')
