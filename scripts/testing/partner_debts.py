"""Money a partner owes back after a refund: recorded as it is paid back, or set off against another payout; the list, the order, the report, the history, the events and the ledger name the same amounts."""
import json
import uuid
from concurrent.futures import ThreadPoolExecutor

COMMERCE = '/api/merchant/commerce'
OWNER = 'Record Owner'


def said(refused):
    return refused['errors'][0]['detail']


class Books:
    """What a shop says about its splits, read where a member reads it."""

    def __init__(self, shop, sql):
        self.shop, self.sql = shop, sql

    def split(self, order, headers=None):
        [row] = self.shop.records('splits', order=order, headers=headers)['elements']
        return row

    def share(self, order, party):
        return next(share for share in self.split(order)['shares'] if share['partyId'] == party)

    def step(self, order, party, name):
        return next(one for one in self.share(order, party)['actions'] if one['id'] == name)

    def owed(self, order, party):
        """The state of the split and what the partner owes for it, by the list and by the order."""
        row, share = self.split(order), self.share(order, party)
        after = [one for one in self.shop.owed(order)[0].get('afterPayout', []) if one['partyId'] == party]
        assert not after or {key: after[0].get(key) for key in ('state', 'owedBackMinor', 'repaidMinor', 'waitsMinor')} == {
            key: share.get(key) for key in ('state', 'owedBackMinor', 'repaidMinor', 'waitsMinor')}, (after, share)
        return row['state'], share.get('owedBackMinor')

    def account(self, party):
        """What the shop owes a partner in all its orders; below zero the partner owes."""
        rows = json.loads(self.sql(self.shop.id, f"""SELECT coalesce(jsonb_object_agg(kind, minor), '{{}}') FROM (
            SELECT split_part(account_id, ':', 2) AS kind, sum(credit_minor-debit_minor) AS minor FROM kernel_ledger_entries
            WHERE tenant=:'shop' AND account_id LIKE 'acct:%:{party}:EUR' GROUP BY 1) a;"""))
        return rows.get('party', 0), rows.get('settled', 0)

    def report(self):
        figure = self.shop.req('/api/merchant/reports/business', headers=self.shop.owner)['owedBack']
        return figure['shares'], sum(row['amountMinor'] for row in figure['amounts'])

    def told(self, kind, order):
        return json.loads(self.sql(self.shop.id, f"""SELECT coalesce(jsonb_agg(data ORDER BY id), '[]') FROM outbox
            WHERE tenant=:'shop' AND kind='{kind}' AND data->>'orderId'='{order}';"""))

    def rows(self):
        """A number that changes with every row a step at a split writes."""
        return self.sql(self.shop.id, """SELECT (SELECT coalesce(sum(revision),0) FROM order_settlement_splits WHERE tenant=:'shop')||':'
            ||(SELECT count(*) FROM order_settlement_repayments WHERE tenant=:'shop')||':'||(SELECT count(*) FROM kernel_ledger_entries WHERE tenant=:'shop')
            ||':'||(SELECT count(*) FROM outbox WHERE tenant=:'shop' AND kind LIKE 'payout.%')||':'||(SELECT count(*) FROM order_activity WHERE tenant=:'shop' AND kind LIKE 'partner.%');""")

    def refund(self, order, minor):
        self.shop.post('/splits/refund', {'orderId': order, 'refundMinor': minor, 'revision': self.split(order)['revision']})

    def pay_back(self, order, party, minor, expected=200, headers=None, **more):
        body = {'id': uuid.uuid4().hex, 'orderId': order, 'partyId': party, 'amountMinor': minor, 'revision': self.split(order)['revision'], **more}
        return self.shop.post('/splits/recover', body, headers=headers, expected=expected)

    def release(self, order, party, expected=200, **more):
        return self.shop.post('/splits/release', {'orderId': order, 'partyId': party, 'revision': self.split(order)['revision'], **more}, expected=expected)

    def debt(self, divide, party, owed):
        """An order whose share of 80.00 was paid out before a refund; the partner owes `owed` for it."""
        order = self.shop.shared()
        divide(self.shop, order, [(party, 8000), ('hall', 2000)], own=('hall',))
        self.release(order, party)
        self.refund(order, owed * 10000 // 8000)
        assert self.owed(order, party) == ('to_recover', owed), self.split(order)
        return order


def once(call, others):
    """Two people do the same at the same moment: one answer counts, the other one is refused."""
    def press(at):
        try:
            return call(at, 200)
        except AssertionError:
            assert call(at, 409)
            return None
    with ThreadPoolExecutor(max_workers=2) as pool:
        done = [answer for answer in pool.map(press, range(2)) if answer]
    assert len(done) == 1 and others(), done
    return done[0]


def verify(shop, other, sql, divide, check):
    books = Books(shop, sql)
    paid_back(books, other, divide, check)
    set_off(books, divide, check)
    sandbox(books, divide, check)


def paid_back(books, other, divide, check):
    """A partner pays back what a refund took from a share that was paid out: whole or part, never more than is owed."""
    shop, party = books.shop, f'mill-{uuid.uuid4().hex[:6]}'
    before = books.report()
    order = shop.shared()
    divide(shop, order, [(party, 8000), ('hall', 2000)], own=('hall',))
    assert 'owes nothing back' in said(books.pay_back(order, party, 1, 409))
    books.release(order, party)
    assert [offer['id'] for share in books.split(order)['shares'] for offer in share['actions']] == []
    assert 'owes nothing back' in said(books.pay_back(order, party, 1, 409)) and 'afterPayout' not in shop.owed(order)[0]
    books.refund(order, 5000)
    assert books.owed(order, party) == ('to_recover', 4000) and books.account(party) == (-4000, 8000)
    assert books.report() == (before[0] + 1, before[1] + 4000), (before, books.report())
    offer = books.step(order, party, 'recover')
    amount, reference = offer['fields']
    assert offer['operation'] == 'commerce.splits.recover' and (amount['min'], amount['max'], amount['value'], amount['currency']) == (1, 4000, 4000, 'EUR'), offer
    assert reference['name'] == 'reference' and not reference['required'], offer
    assert [one['id'] for one in shop.owed(order)[0]['afterPayout'][0]['actions']] == ['recover'], shop.owed(order)[0]

    held = books.rows()
    assert 'more than the partner still owes' in said(books.pay_back(order, party, 4001, 409))
    assert 'more than zero' in said(books.pay_back(order, party, 0, 400))
    assert 'stays with the shop' in said(books.pay_back(order, 'hall', 1, 409))
    assert 'Unknown beneficiary' in said(books.pay_back(order, 'nobody', 1, 400))
    assert 'Stale' in said(books.pay_back(order, party, 1, 409, revision=1))
    assert 'at most 200' in said(books.pay_back(order, party, 1, 400, reference='x' * 201))
    books.pay_back(order, party, 1, 400, id='two words')
    clerk, reader = shop.key('orders.read', 'orders.write'), shop.key('payments.read', 'orders.read')
    for headers in (clerk, reader):
        books.pay_back(order, party, 1, 403, headers=headers)
    assert [offer for share in books.split(order, headers=reader)['shares'] for offer in share['actions']] == []
    foreign = {'id': 'foreign', 'orderId': order, 'partyId': party, 'amountMinor': 1, 'revision': books.split(order)['revision']}
    assert 'Nothing covers this record' in said(other.post('/splits/recover', foreign, expected=409))
    assert 'zero character' in said(shop.post('/splits/recover', {**foreign, 'orderId': order + '\x00'}, expected=400))
    assert (now := books.rows()) == held, (held, now)
    check('What nobody owes, more than is owed, the share of the shop, another shop, an old page and a member without the right are refused with a sentence, and nothing is written')

    offer['arguments']['id'] = f'back-{uuid.uuid4().hex}'
    # Text copied from a bank statement is kept as one line without control characters.
    first = shop.run(offer, {'amountMinor': 1500, 'reference': ' Bank\x00\r\n12\t'})
    assert (first['amountMinor'], first['owedMinor'], first['currency'], first['recorded']) == (1500, 2500, 'EUR', True), first
    assert books.owed(order, party) == ('to_recover', 2500) and books.account(party) == (-2500, 6500), books.account(party)
    held = books.rows()
    again = shop.run(offer, {'amountMinor': 1500, 'reference': 'Bank 12'})
    assert (again['owedMinor'], again['recorded']) == (2500, False), again
    assert 'other values' in said(shop.run(offer, {'amountMinor': 1400, 'reference': 'Bank 12'}, expected=409))
    assert (now := books.rows()) == held, (held, now)
    rest = books.step(order, party, 'recover')
    assert rest['fields'][0]['max'] == 2500, rest
    done = once(lambda at, expected: shop.post('/splits/recover', {**rest['arguments'], 'id': f'rest-{at}-{order}', 'amountMinor': 2500}, expected=expected),
                lambda: books.owed(order, party) == ('released', None))
    assert done['owedMinor'] == 0 and books.account(party) == (0, 4000) and books.report() == before, (books.account(party), books.report())
    share = books.share(order, party)
    assert share['actions'] == [] and share['repaidMinor'] == 4000, share
    assert [(one['amountMinor'], one.get('reference'), one['recordedByName']) for one in share['repayments']] == [(2500, None, OWNER), (1500, 'Bank 12', OWNER)], share
    assert shop.owed(order)[0]['afterPayout'][0]['repayments'] == share['repayments'], shop.owed(order)[0]
    assert order in {row['orderId'] for row in shop.records('splits', state='released', limit=100)['elements']}
    check('A part leaves the rest owed, the same request counts once, of two people at once one is refused, and nothing is owed once all of it came back')

    told = [(event['amountMinor'], event['owedMinor'], event['partyId'], 'setOffAgainst' in event) for event in books.told('payout.recovered', order)]
    assert told == [(1500, 2500, party, False), (2500, 0, party, False)], told
    activity = [one for one in shop.req(f'/api/merchant/orders/{order}', headers=shop.owner)['activity'] if one['kind'] == 'partner.paid_back']
    assert len(activity) == 2 and all(one['actorName'] == OWNER and party not in json.dumps(one) and one['data'] == {} for one in activity), activity
    facts = shop.req(f'/api/merchant/orders/{order}/projection', headers=shop.owner)['attestations']
    kept = [one['evidence'] for one in facts if one['attestationType'] == 'settlement.recovered']
    assert sorted(one['amountMinor'] for one in kept) == [1500, 2500] and all(one['recordedBy'] for one in kept) and 'Bank 12' not in json.dumps(facts), kept
    hidden = shop.req(f'/api/merchant/orders/{order}/projection', headers=clerk)['attestations']
    assert all(one['evidence'] is None for one in hidden if one['attestationType'] == 'settlement.recovered') and hidden, hidden
    check('The history names the person, the event the amount and the rest, the agreement who recorded it, and a member without the right to read payments sees no amount of a partner')

    # A later refund takes its part again. Refunded in full and paid back, nobody holds anything of it.
    books.refund(order, 5000)
    assert books.owed(order, party) == ('to_recover', 4000) and books.account(party) == (-4000, 4000)
    books.pay_back(order, party, 4000)
    assert books.owed(order, party) == ('refunded', None) and books.account(party) == (0, 0), books.split(order)
    assert books.share(order, party)['repaidMinor'] == 8000 and books.share(order, party)['actions'] == []
    check('A refund after that is owed again; a split refunded in full whose partner paid everything back is over')


def set_off(books, divide, check):
    """A payout deducts what its partner owes from other orders; the books show the whole share and the set-off."""
    shop, party = books.shop, f'mill-{uuid.uuid4().hex[:6]}'
    before = books.report()
    old, young = (books.debt(divide, party, owed) for owed in (1600, 800))
    order = shop.shared()
    divide(shop, order, [(party, 2000), ('hall', 500)], own=('hall',))
    offers = {offer['id']: offer for offer in books.share(order, party)['actions']}
    assert set(offers) == {'release', 'setOff'} and 'setOffMinor' not in offers['release']['arguments'], offers
    assert offers['setOff']['arguments']['setOffMinor'] == 2000 and offers['setOff']['fields'] == [], offers
    held = books.rows()
    plan = shop.run({**offers['setOff'], 'arguments': {**offers['setOff']['arguments'], 'preview': True}})
    assert (plan['shareMinor'], plan['setOffMinor'], plan['releasedMinor'], plan['preview']) == (2000, 2000, 0, True), plan
    assert [(one['orderId'], one['amountMinor'], one['owedMinor']) for one in plan['setOff']] == [(old, 1600, 0), (young, 400, 400)] and all(one['orderNumber'] for one in plan['setOff']), plan
    assert (now := books.rows()) == held, (held, now)
    check('Before a set-off is written the shop reads the share, what is deducted from it for which orders and what leaves the shop')

    for minor, sentence in ((2001, 'more than the payout'), (2401, 'more than the partner owes'), (-1, 'must not be negative')):
        assert sentence in said(books.release(order, party, 400 if minor < 0 else 409, setOffMinor=minor)), minor
    assert (now := books.rows()) == held, (held, now)
    done = once(lambda _, expected: shop.run(offers['setOff'], expected=expected), lambda: True)
    assert (done['releasedMinor'], done['setOffMinor'], done['shareMinor'], done['preview']) == (0, 2000, 2000, False), done
    assert books.owed(old, party) == ('released', None) and books.owed(young, party) == ('to_recover', 400) and books.split(order)['state'] == 'released'
    # Paid out were 80.00 twice; the third share only paid debts, so nothing else left the shop.
    assert books.account(party) == (-400, 16000) and books.report() == (before[0] + 1, before[1] + 400), (books.account(party), books.report())
    entries = json.loads(payout_entries(books, order, party))
    assert entries == [[2000, 0]], entries
    assert books.told('payout.released', order) == [{'orderId': order, 'partyId': party, 'releasedMinor': 0, 'setOffMinor': 2000, 'currency': 'EUR', 'last': True}]
    assert [(event['amountMinor'], event['setOffAgainst']) for event in books.told('payout.recovered', old) + books.told('payout.recovered', young)] == [(1600, order), (400, order)]
    [note] = books.share(old, party)['repayments']
    number = shop.records('splits', order=order)['orderNumbers'][order]
    assert (note['amountMinor'], note['setOffAgainst'], note['setOffNumber'], note['recordedByName']) == (1600, order, number, OWNER) and number, note
    # The payout that was less for it says so, in the list and on its order.
    assert books.share(order, party)['setOffMinor'] == shop.owed(order)[0]['afterPayout'][0]['setOffMinor'] == 2000, books.share(order, party)
    kinds = [one['kind'] for one in shop.req(f'/api/merchant/orders/{old}', headers=shop.owner)['activity']]
    assert 'partner.set_off' in kinds, kinds
    check('A set-off pays the debts of the oldest orders first and only once; the books keep the full share, the event says what the partner really gets')

    # A payout without a set-off stays what it was, and one that is larger than the debt pays the rest.
    order = shop.shared()
    divide(shop, order, [(party, 5000), ('hall', 500)], own=('hall',))
    sql, tenant = books.sql, shop.id
    sql(tenant, f"UPDATE order_settlement_splits SET currency='USD' WHERE tenant=:'shop' AND order_id='{young}';")
    assert [offer['id'] for offer in books.share(order, party)['actions']] == ['release']
    assert 'more than the partner owes' in said(books.release(order, party, 409, setOffMinor=400))
    sql(tenant, f"UPDATE order_settlement_splits SET currency='EUR' WHERE tenant=:'shop' AND order_id='{young}';")
    done = shop.run(books.step(order, party, 'setOff'))
    assert (done['shareMinor'], done['setOffMinor'], done['releasedMinor']) == (5000, 400, 4600), done
    assert books.account(party) == (0, 16000 + 4600) and books.report() == before
    owes = books.debt(divide, party, 800)
    order = shop.shared()
    divide(shop, order, [(party, 1000), ('hall', 500)], own=('hall',))
    assert books.release(order, party)['releasedMinor'] == 1000 and books.owed(owes, party) == ('to_recover', 800)
    books.pay_back(owes, party, 800)
    check('Only money of the same currency is set off; a payout without it pays the whole share and leaves the debt as it was')


def payout_entries(books, order, party):
    """Debit and credit the payouts of one order wrote into the account of a partner."""
    return books.sql(books.shop.id, f"""SELECT coalesce(jsonb_agg(jsonb_build_array(e.debit_minor, e.credit_minor)), '[]') FROM kernel_ledger_entries e
        JOIN kernel_ledger_transactions t ON t.tenant=e.tenant AND t.id=e.transaction_id
        WHERE e.tenant=:'shop' AND e.account_id='acct:party:{party}:EUR' AND t.idempotency_key LIKE 'payout:%{order}%';""")


def sandbox(books, divide, check):
    """A private sandbox records payouts nobody received, so nothing comes back to it."""
    shop = books.shop
    stage = shop.req('/api/environments', {'name': 'Payout rehearsal'}, headers=shop.owner)['id']
    party = f'mill-{uuid.uuid4().hex[:6]}'
    shares = json.dumps([{'partyId': party, 'role': 'executor', 'obligationId': 'one', 'shareMinor': 8000}])
    books.sql(stage, f"""INSERT INTO order_settlement_splits(tenant,order_id,currency,currency_scale,gross_minor,shares,released_parties,refunded_minor,owed_back)
        VALUES(:'shop','rehearsed','EUR',2,8000,'{shares}','["{party}"]',1000,'{{"{party}": 1000}}'),
              (:'shop','waiting','EUR',2,8000,'{shares}','[]',0,'{{}}');""")
    headers = {**shop.owner, 'x-tenant': stage}
    rows = {row['orderId']: row for row in shop.req(f'{COMMERCE}/records/splits?limit=10', headers=headers)['elements']}
    assert rows['rehearsed']['state'] == 'to_recover' and rows['rehearsed']['shares'][0]['actions'] == [], rows
    assert [offer['id'] for offer in rows['waiting']['shares'][0]['actions']] == ['release'], rows
    asked = {'orderId': 'rehearsed', 'partyId': party, 'revision': rows['rehearsed']['revision']}
    refused = said(shop.post('/splits/recover', {'id': 'one', 'amountMinor': 1000, **asked}, headers=headers, expected=409))
    assert refused.startswith('A private sandbox moves no money'), refused
    refused = said(shop.post('/splits/release', {**asked, 'orderId': 'waiting', 'revision': rows['waiting']['revision'], 'setOffMinor': 1000}, headers=headers, expected=409))
    assert refused.startswith('A private sandbox moves no money'), refused
    check('A private sandbox neither offers nor records that a partner paid money back')
