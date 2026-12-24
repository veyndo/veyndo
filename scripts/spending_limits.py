#!/usr/bin/env python3
"""What somebody may still spend is counted once: the limit a customer gives a personal agent and the budget of a purchasing unit are mandates of the kernel.

Everything is bought, cancelled and refused over HTTP and MCP at an installation of its own with restricted logins and enforced scopes; synthetic data only.
"""
import calendar
import json
import os
import secrets
import uuid
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone

from testing.business_records import Shop
from testing.erasure_checks import BUSINESS_RECORDS
from testing.held_lock import Held
from testing.installation import Installation, detail, until
from testing.kernel_replay import differences, rebuild
from testing.move_provider import Provider
from testing.moving_business import METHOD, Business
from testing.runtime import ROOT
from testing.spending import ADDRESS, Desk, Refusal, Shopper

PRICE = 2500
LINK_STEP = 'components/customers/migrations/0046-agent-link-limits.sql'
UNIT_STEP = 'components/b2b/migrations/0046-unit-budgets.sql'


def passed(text):
    print('PASS', text, flush=True)


class Limits:
    """One shop whose shoppers and employees spend within limits, and what the kernel says about them."""

    def __init__(self, host, name, provider=None):
        self.host = host
        if provider:
            self.business = Business(host, provider, name)
            self.business.connect()
            self.shop = self.business.shop
        else:
            self.shop = Shop(host.call, name)
        self.desk = Desk(host.base, self.shop.owner)
        self.desk.register_agent()
        self.pencil = self.shop.product('Pencil')

    def bound(self, limit):
        """What a limit has bound, added up here from the rows of the kernel."""
        return int(self.host.sql(f"SELECT coalesce(sum(amount_minor),0) FROM kernel_mandate_spend WHERE tenant='{self.shop.id}' AND mandate_id='{limit}'"))

    def link(self, agent):
        """What the shopper reads about a link: bound, left, purchases."""
        shown = agent.shopper.links()[agent.link]
        studio = self.desk.links()[agent.link]
        assert (shown['spentMinor'], shown['leftMinor'], shown['purchases']) == (studio['spentMinor'], studio['leftMinor'], studio['purchases']), (shown, studio)
        return shown['spentMinor'], shown['leftMinor'], shown['purchases']

    def unit(self, shopper, unit):
        """What an employee reads about the budget of a unit."""
        return shopper.cart(self.pencil, unit=unit).company['spentMinor']

    def withdraw(self, shopper, order, state='completed', **more):
        """The shopper declares a withdrawal and the shop answers it."""
        buyer = shopper.cart(self.pencil).headers
        assert self.desk.call('/store-api/legal', headers=buyer)['policyVersion']
        filed = self.desk.call('/store-api/legal/requests', {'kind': 'withdrawal', 'name': 'Grace Hopper', 'email': shopper.email, 'reference': order,
                                                             'message': 'I withdraw', 'requestKey': uuid.uuid4().hex}, buyer)['id']
        self.desk.call(f'/api/merchant/legal/requests/{filed}', {'revision': 1, 'state': state, 'note': 'Checked', 'orderReference': order, **more}, method='PUT')

    def history(self, limit):
        """The events of a mandate, oldest first."""
        return json.loads(self.host.sql(f"SELECT coalesce(jsonb_agg(jsonb_build_object('type',event_type,'actor',actor,'terms',payload) ORDER BY seq),'[]') "
                                        f"FROM kernel_state_events WHERE tenant='{self.shop.id}' AND entity_kind='mandate' AND entity_id='{limit}'"))

    def rebuilds(self):
        """The history alone gives every kernel row of the shop and what each limit has bound now."""
        os.environ['TEST_DATABASE'] = self.host.database
        report = rebuild(self.shop.id)
        assert not differences(report), differences(report)
        assert self.host.call('/api/merchant/commerce/agreements/' + self.orders()[0] + '?verify=replay', headers=self.shop.owner)['replay']['matches']
        return report['limits_per_period']['rebuilt']

    def orders(self):
        return self.host.sql(f"SELECT id FROM orders WHERE tenant='{self.shop.id}' ORDER BY created_at").splitlines()


def refused(answer, *words):
    assert isinstance(answer, Refusal) and all(word in answer for word in words), (words, answer)
    return answer


def waiting(host, sessions):
    """That many requests wait for a row of the database."""
    until(f'{sessions} waiting requests', lambda: int(host.sql(
        f"SELECT count(*) FROM pg_stat_activity WHERE datname='{host.database}' AND wait_event_type='Lock'")) >= sessions, 30)


@contextmanager
def stock_of(limits, product):
    """While a reader keeps the stock of a product, a purchase counts and then waits for it: the next one meets a count that is not committed."""
    lock = Held(f"SELECT id FROM products WHERE tenant='{limits.shop.id}' AND id='{product}' FOR SHARE")
    try:
        yield lock
    finally:
        lock.release()


def at_once(limits, first, second):
    """Two purchases of which the second begins while the first has counted and not ended yet."""
    with ThreadPoolExecutor(2) as pool:
        with stock_of(limits, limits.pencil):
            one = pool.submit(first)
            waiting(limits.host, 1)
            other = pool.submit(second)
            waiting(limits.host, 2)
        return one.result(60), other.result(60)


def one_limit(limits):
    """The controls of a link are the terms of a mandate, and every screen reads what that mandate has bound."""
    ada = Shopper(limits.desk, 'ada')
    agent = ada.link(approvalMode='never', orderLimitMinor=2 * PRICE, periodLimitMinor=3 * PRICE)
    limit = 'agent-link:' + agent.link
    [given] = limits.history(limit)
    assert given['type'] == 'mandate.saved' and given['actor'] == 'principal:' + ada.id, given
    terms = given['terms']
    assert (terms['action_ceiling_minor'], terms['budget_ceiling_minor'], terms['budget_period'], terms['budget_unit'], terms['scope']) == (
        2 * PRICE, 3 * PRICE, 'month', 'EUR', {'allowedActions': ['place_order']}), terms
    order = agent.buy(agent.cart(limits.pencil))
    assert limits.link(agent) == (PRICE, 2 * PRICE, 1) and limits.bound(limit) == PRICE
    refused(agent.buy(agent.cart(limits.pencil, 3)), 'link_order_limit_exceeded')
    agent.buy(agent.cart(limits.pencil, 2))
    assert limits.link(agent) == (3 * PRICE, 0, 2)
    refused(agent.buy(agent.cart(limits.pencil)), 'link_period_limit_exceeded')
    ada.control(agent, periodLimitMinor=4 * PRICE)
    changed = limits.history(limit)
    assert [one['type'] for one in changed] == ['mandate.saved'] * 2 and changed[1]['terms']['budget_ceiling_minor'] == 4 * PRICE, changed
    assert limits.link(agent) == (3 * PRICE, PRICE, 2)
    cart = agent.cart(limits.pencil)
    placed = agent.buy(cart)
    again = agent.buy(cart)
    assert again == placed and limits.link(agent) == (4 * PRICE, 0, 3), ('the same purchase counts once', again)
    free = ada.link(orderLimitMinor=PRICE)
    assert not isinstance(free.buy(free.cart(limits.pencil)), Refusal)
    assert limits.link(free) == (PRICE, None, 1), ('a link without a limit per period names nothing that is left', limits.link(free))
    open_ended = ada.link(currency=None)
    assert not isinstance(open_ended.buy(open_ended.cart(limits.pencil)), Refusal)
    assert limits.link(open_ended) == (None, None, 1), ('a link without a currency names no sum', limits.link(open_ended))
    rows = limits.host.sql(f"SELECT spent_minor FROM kernel_mandates WHERE tenant='{limits.shop.id}' AND id='{limit}'")
    assert rows == '0', 'there is no second sum beside the purchases'
    passed('Linking an agent gives a mandate with the limits of the customer, a change is in its history, and the account, Studio and the purchase itself read one count')
    return ada, agent, order


def both_limits(limits, ada):
    """An employee whose agent buys for the unit spends the budget of the unit and the limit of the link."""
    desk = limits.desk
    bob = Shopper(desk, 'bob')
    desk.unit('north', budgetMinor=4 * PRICE)
    desk.employ('north', ada, bob)
    agent = ada.link(approvalMode='never', periodLimitMinor=2 * PRICE)
    order = agent.buy(agent.cart(limits.pencil, unit='north'))
    assert desk.order(order)['b2b']['unitId'] == 'north'
    assert limits.link(agent)[0] == PRICE and limits.unit(bob, 'north') == PRICE
    # The limit of the link is the lower one.
    refused(agent.buy(agent.cart(limits.pencil, 2, 'north')), 'link_period_limit_exceeded', "shopper's limits")
    assert limits.link(agent)[0] == PRICE and limits.unit(bob, 'north') == PRICE, 'a refused purchase counts nowhere'
    status, answer = bob.order(bob.cart(limits.pencil, 2, 'north'))
    assert status == 200, answer
    # Now the budget of the unit is.
    ada.control(agent, periodLimitMinor=10 * PRICE)
    refused(agent.buy(agent.cart(limits.pencil, 2, 'north')), 'Company unit budget exceeded', 'purchasing administrator')
    assert limits.link(agent)[0] == PRICE and limits.unit(bob, 'north') == 3 * PRICE, 'a refused purchase counts nowhere'
    passed('An agent of an employee is held by both limits: the lower one refuses and names itself, and the other one counts nothing')

    # The last piece of the budget: the agent and a colleague at once.
    pieces = agent.cart(limits.pencil, unit='north'), bob.cart(limits.pencil, unit='north')
    mine, (status, answer) = at_once(limits, lambda: agent.buy(pieces[0]), lambda: bob.order(pieces[1]))
    assert not isinstance(mine, Refusal) and status == 409 and 'budget exceeded' in detail(answer), (mine, status, answer)
    assert limits.unit(bob, 'north') == 4 * PRICE and limits.bound('company-unit:north') == 4 * PRICE
    passed('An agent and a colleague who buy at once for the last piece of a budget: one order, and the budget is not exceeded')
    return bob, agent, mine


def parallel_links(limits, ada):
    """Two purchases of one link at once, for each way the customer wants to be asked."""
    for mode, reason in (('never', 'link_period_limit_exceeded'), ('over_limit', 'link_approval_required')):
        agent = ada.link(approvalMode=mode, periodLimitMinor=PRICE)
        carts = [agent.cart(limits.pencil) for _ in range(2)]
        first, second = at_once(limits, lambda: agent.buy(carts[0]), lambda: agent.buy(carts[1]))
        assert not isinstance(first, Refusal), first
        refused(second, reason)
        assert limits.link(agent) == (PRICE, 0, 1), (mode, limits.link(agent))
    [asked] = [one for one in ada.purchases() if one['status'] == 'awaiting_approval']
    ada.decide(asked, True)
    assert not isinstance(agent.buy(carts[1]), Refusal)
    assert limits.link(agent) == (2 * PRICE, 0, 2), 'what the customer approved counts above the limit'
    refused(agent.buy(agent.cart(limits.pencil)), 'link_approval_required')
    passed('Two purchases of a link at once do not pass its limit: the second is refused, or waits for the customer, whose approval lets exactly that one pass')


def given_back(limits, ada, bob, agent, order):
    """A cancelled order gives back what it counted under both limits, once."""
    before = limits.link(agent)[0], limits.unit(bob, 'north')
    found = limits.desk.order(order)
    path, body = f'/api/merchant/orders/{order}/transition', {'revision': found['revision'], 'kind': 'order', 'state': 'cancelled', 'requestKey': 'end-' + order}
    with ThreadPoolExecutor(3) as pool:
        answers = list(pool.map(lambda _: limits.desk.send(path, body, limits.desk.owner)[0], range(3)))
    assert 200 in answers and set(answers) <= {200, 409}, answers
    limits.desk.cancel(order, expected=409)
    assert (limits.link(agent)[0], limits.unit(bob, 'north')) == (before[0] - PRICE, before[1] - PRICE)
    returned = limits.host.sql(f"SELECT count(*) FROM kernel_mandate_spend WHERE tenant='{limits.shop.id}' AND subject='order:{order}' AND returns_id IS NOT NULL")
    assert returned == '2', returned
    assert [one['status'] for one in ada.purchases() if one['orderId'] == order] == ['released']
    assert not isinstance(agent.buy(agent.cart(limits.pencil, unit='north')), Refusal)
    assert limits.unit(bob, 'north') == before[1]
    passed('A cancelled order gives back once to the link and to the unit, however often the end is asked for, and the amount can be spent again')


def withdrawn(limits, ada, bob):
    """Goods that go back and money that is returned are not spent again; a purchase withdrawn as a whole is no purchase."""
    agent = ada.link(periodLimitMinor=10 * PRICE)
    before = limits.unit(bob, 'south')

    cart = agent.cart(limits.pencil, 3, 'south')
    order = agent.buy(cart)
    limits.withdraw(ada, order, positions=[{'id': limits.pencil, 'quantity': 1}])
    found = limits.desk.order(order)
    paid = {'revision': found['revision'], 'kind': 'payment', 'state': 'paid', 'requestKey': 'paid-' + order}
    limits.desk.call(f'/api/merchant/orders/{order}/transition', paid)
    kept = limits.link(agent)[0], limits.unit(bob, 'south') - before
    assert kept == (cart.total, cart.total), ('a part that goes back stays spent', kept)
    whole = agent.buy(agent.cart(limits.pencil, unit='south'))
    assert limits.link(agent)[0] == cart.total + PRICE
    limits.withdraw(ada, whole)
    assert limits.desk.order(whole)['state'] == 'cancelled'
    assert (limits.link(agent)[0], limits.unit(bob, 'south') - before) == kept
    passed('A purchase the customer withdraws as a whole gives back to both limits; a part of it that goes back stays spent')


def ended_payment(limits, ada, bob):
    """An order whose payment time runs out ends by itself; both limits have what it counted back."""
    agent = ada.link(periodLimitMinor=10 * PRICE)
    before = limits.unit(bob, 'south')
    cart = agent.cart(limits.pencil, unit='south')
    quoted = agent.tool('cart.quote', {}, cart.token)
    chosen = agent.tool('checkout.select', {'revision': quoted['revision'], 'checkout': {
        **quoted['checkout'], 'paymentMethodId': METHOD, 'customerEmail': ada.email, 'address': ADDRESS, 'billingAddress': ADDRESS}}, cart.token)
    assert isinstance(chosen, dict), chosen
    order = agent.buy(cart)
    assert not isinstance(order, Refusal), order
    attempt = limits.desk.order(order)['payment']['attemptId']
    assert limits.link(agent)[0] == PRICE and limits.unit(bob, 'south') == before + PRICE
    where = f"payment_attempts WHERE tenant='{limits.shop.id}' AND id='{attempt}'"
    until('the payment is prepared', lambda: limits.host.sql(f'SELECT state FROM {where}') == 'ready')
    limits.host.sql(f"UPDATE payment_attempts SET expires_at=now()-interval '1 second' WHERE tenant='{limits.shop.id}' AND id='{attempt}'")
    until('the order ends', lambda: limits.desk.order(order)['state'] == 'expired', 60)
    assert limits.link(agent)[0] == 0 and limits.unit(bob, 'south') == before
    passed('An order whose time to pay runs out gives back to both limits without anybody asking')


def approvals(limits, ada):
    """What a customer approves passes the limits they set, and never the budget of the unit."""
    agent = ada.link(approvalMode='always', orderLimitMinor=PRICE, periodLimitMinor=PRICE)
    limits.desk.unit('west', budgetMinor=PRICE)
    limits.desk.employ('west', ada)

    def ask(cart, approve=True):
        refused(agent.buy(cart), 'link_approval_required')
        [asked] = [one for one in ada.purchases() if one['status'] == 'awaiting_approval' and one['linkId'] == agent.link]
        ada.decide(asked, approve)
    cart = agent.cart(limits.pencil, 2)
    ask(cart)
    assert limits.link(agent) == (0, PRICE, 0), 'an approval alone counts nothing'
    assert not isinstance(agent.buy(cart), Refusal)
    assert limits.link(agent) == (2 * PRICE, 0, 1)
    declined = agent.cart(limits.pencil)
    ask(declined, approve=False)
    refused(agent.buy(declined), 'link_purchase_declined')
    large = agent.cart(limits.pencil, 2, 'west')
    ask(large)
    refused(agent.buy(large), 'Company unit budget exceeded')
    assert limits.link(agent)[0] == 2 * PRICE and limits.bound('company-unit:west') == 0
    changed = agent.cart(limits.pencil)
    ask(changed)
    ada.control(agent, approvalMode='never', periodLimitMinor=2 * PRICE)
    refused(agent.buy(changed), 'link_period_limit_exceeded')
    passed('An approval is for one cart at one amount: it passes the limits of its link and not the budget of the unit, and ends when the customer no longer wants to be asked')


def colleague_approves(limits, ada, bob):
    """Above the threshold of a unit another person decides, not an assistant of that person."""
    desk = limits.desk
    desk.unit('gate', budgetMinor=10 * PRICE, approvalAboveMinor=PRICE)
    desk.employ('gate', ada, bob)
    buyer, helper = ada.link(periodLimitMinor=10 * PRICE), bob.link(periodLimitMinor=10 * PRICE)
    cart = buyer.cart(limits.pencil, 2, 'gate')
    refused(buyer.buy(cart), 'requires approval')
    asked = buyer.tool('b2b.approval.request', {'revision': cart.revision}, cart.token)
    assert isinstance(asked, dict) and asked['state'] == 'pending', asked
    for agent in (helper, buyer):
        answer = agent.tool('b2b.approval.decide', {'id': asked['id'], 'state': 'approved', 'revision': asked['revision']})
        assert not isinstance(answer, dict), answer
        offered = {tool['name'] for tool in agent.rpc('tools/list')[2]['result']['tools']}
        assert 'b2b.approval.request' in offered and 'b2b.approval.decide' not in offered
    refused(buyer.buy(cart), 'requires approval')
    assert limits.bound('company-unit:gate') == 0 and limits.link(buyer)[0] == 0
    desk.call('/store-api/b2b/approval.decide', {'id': asked['id'], 'state': 'approved', 'revision': asked['revision']}, bob.session)
    assert not isinstance(buyer.buy(cart), Refusal)
    assert limits.bound('company-unit:gate') == limits.link(buyer)[0] == 2 * PRICE
    passed('A purchase above the threshold of its unit waits for a colleague; an agent asks for the approval and never gives one')


def revoked(limits, ada):
    """A link that ended buys nothing more, not even with the purchase that is under way."""
    limit = lambda agent: 'agent-link:' + agent.link
    agent = ada.link(periodLimitMinor=10 * PRICE)
    cart = agent.cart(limits.pencil)
    lock = Held(f"SELECT id FROM carts WHERE tenant='{limits.shop.id}' AND token='{cart.token}' FOR UPDATE")
    with ThreadPoolExecutor(1) as pool:
        try:
            late = pool.submit(agent.buy, cart)
            waiting(limits.host, 1)
            ada.revoke(agent)
        finally:
            lock.release()
        refused(late.result(60), 'agent_link_revoked')
    refused(agent.buy(cart), 'agent_link_invalid')
    ended = limits.history(limit(agent))[-1]
    assert ended['type'] == 'mandate.revoked' and ended['terms']['active'] is False and ended['actor'] == 'principal:' + ada.id, ended
    assert limits.bound(limit(agent)) == 0

    stopped = ada.link(periodLimitMinor=10 * PRICE)
    cart = stopped.cart(limits.pencil)
    limits.desk.call(f'/api/personal-agents/links/{stopped.link}/revoke', {})
    refused(stopped.buy(cart), 'agent_link_invalid')
    staff = limits.history(limit(stopped))[-1]
    assert staff['type'] == 'mandate.revoked' and staff['actor'].startswith('principal:') and staff['actor'] != 'principal:' + ada.id, staff

    handed_in = ada.link(periodLimitMinor=10 * PRICE)
    limits.desk.call('/oauth/agent/revoke', {'token': handed_in.refresh}, limits.desk.public, form=True)
    refused(Refusal(handed_in.tool('cart.create')), 'agent_link_invalid')
    ended = limits.history(limit(handed_in))[-1]
    assert (ended['type'], ended['actor']) == ('mandate.revoked', limit(handed_in)), ('the agent gave it back, not the customer', ended)

    gone = ada.link(periodLimitMinor=10 * PRICE)
    order = gone.buy(gone.cart(limits.pencil))
    ada.forget(gone)
    assert limits.history(limit(gone))[-1]['type'] == 'mandate.revoked' and gone.link not in ada.links()
    limits.desk.cancel(order)
    assert limits.bound(limit(gone)) == 0, 'an order gives back although its link was deleted'
    passed('Revoked by the customer, by the shop, by its agent or with its profile, a link buys nothing from that moment, also when a purchase was under way; the history names who ended it by reference')


def lowered(limits, ada):
    """The limits that hold are the ones at the moment the order is placed."""
    agent = ada.link(approvalMode='never', periodLimitMinor=10 * PRICE)
    cart = agent.cart(limits.pencil, 2)
    lock = Held(f"SELECT id FROM carts WHERE tenant='{limits.shop.id}' AND token='{cart.token}' FOR UPDATE")
    with ThreadPoolExecutor(1) as pool:
        try:
            late = pool.submit(agent.buy, cart)
            waiting(limits.host, 1)
            ada.control(agent, periodLimitMinor=PRICE)
        finally:
            lock.release()
        refused(late.result(60), 'link_period_limit_exceeded')
    assert limits.link(agent) == (0, PRICE, 0)
    passed('A limit that is lowered while a purchase is under way holds for that purchase')


def strangers(limits, other, ada, agent):
    """Another customer and another shop see nothing of a limit, and nobody changes it past its owner."""
    eve = Shopper(limits.desk, 'eve')
    assert eve.account() == {'links': [], 'purchases': []}
    for path, body, method in ((f'/{agent.link}', {'revision': 1, 'controls': {'approvalMode': 'never', 'period': 'day'}}, 'PUT'),
                               (f'/{agent.link}/revoke', {}, 'POST'), (f'/{agent.link}', None, 'DELETE')):
        limits.desk.send('/store-api/account/agent-links' + path, body, eve.session, method)
    assert ada.links()[agent.link]['status'] == 'active' and ada.links()[agent.link]['approvalMode'] == 'never'
    cart = eve.cart(limits.pencil)
    status, _, answer = limits.desk.send('/store-api/b2b/select', {'unitId': 'north', 'revision': cart.revision}, cart.headers)
    assert status == 403, (status, answer)
    assert other.desk.links() == {} and other.desk.b2b('companies', {})['companies'] == []
    assert agent.desk.send('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'ping'}, {**agent.headers, 'x-tenant': other.shop.id})[0] == 401
    limit = 'agent-link:' + agent.link
    eis = '/api/merchant/commerce/eis/setup'
    for shop in (limits, other):
        wide = {'mandates': [{'id': limit, 'principalId': '@self', 'role': 'merchant', 'allowedActions': ['*'], 'active': True}]}
        assert 'change it there' in detail(shop.desk.call(eis, wide, expected=409))
        assert 'change it there' in detail(shop.desk.call(eis, {'revokeMandates': ['company-unit:north']}, expected=409))
        for party in (limit, 'company-unit:later'):
            person = {'id': 'principal:somebody', 'partyRef': party, 'displayKind': 'person', 'active': True}
            assert 'change it there' in detail(shop.desk.call(eis, {'principals': [person]}, expected=409))
        listed = shop.desk.call('/api/merchant/commerce/mandates')
        assert limit not in json.dumps(listed) and 'company-unit:' not in json.dumps(listed), listed
    passed('Another customer and another shop read and change nothing; the setup and the list of mandates leave the limits of agents and units to their owners')


def periods(limits, ada):
    """A period starts at its UTC boundary: a purchase one moment before it counts no longer, one at it does."""
    now = datetime.now(timezone.utc)
    day = now.replace(hour=0, minute=0, second=0, microsecond=0)
    starts = {'day': day, 'week': day - timedelta(days=day.weekday()), 'month': day.replace(day=1)}
    agent = ada.link(approvalMode='never', period='day', periodLimitMinor=PRICE)
    agent.buy(agent.cart(limits.pencil))
    rows = f"kernel_mandate_spend SET recorded_at={{}} WHERE tenant='{limits.shop.id}' AND mandate_id='agent-link:{agent.link}'"
    kept = limits.host.sql(f"SELECT recorded_at FROM kernel_mandate_spend WHERE tenant='{limits.shop.id}' AND mandate_id='agent-link:{agent.link}'")

    def dated(moment):
        limits.host.sql('SET session_replication_role=replica; UPDATE ' + rows.format(f"'{moment}'"))
    for period, start in starts.items():
        ada.control(agent, period=period)
        dated(start.isoformat())
        assert limits.link(agent)[:2] == (PRICE, 0), (period, limits.link(agent))
        refused(agent.buy(agent.cart(limits.pencil)), 'link_period_limit_exceeded')
        dated((start - timedelta(microseconds=1)).isoformat())
        assert limits.link(agent)[:2] == (0, PRICE), (period, limits.link(agent))
    dated(kept)
    passed('The limit of a link starts afresh at 00:00 UTC of the day, of Monday and of the first of the month')


def sandbox_month(host, limits):
    """The budget of a unit on the clock of a private sandbox, which the shop can set."""
    made = host.call('/api/environments', {'name': 'Budget of next month'}, limits.shop.owner)['id']
    stage = Desk(host.base, {**limits.shop.owner, 'x-tenant': made}, private=True)
    copied = {unit['id'] for unit in stage.b2b('company', {'id': 'works'})['units']}
    assert 'north' in copied
    ada = Shopper(stage, 'sandbox')
    stage.unit('trial', budgetMinor=2 * PRICE)
    stage.employ('trial', ada)
    status, answer = ada.order(ada.cart(limits.pencil, 2, 'trial'))
    assert status == 200, answer
    now = datetime.now(timezone.utc)
    last = calendar.monthrange(now.year, now.month)[1]
    boundary = int(datetime(now.year, now.month, last, tzinfo=timezone.utc).timestamp()) + 86400

    def tried():
        return ada.order(ada.cart(limits.pencil, unit='trial'))
    host.call('/api/agent/scenario-clock', {'at': boundary - 60}, stage.owner)
    status, answer = tried()
    assert status == 409 and 'budget exceeded' in detail(answer), answer
    host.call('/api/agent/scenario-clock', {'at': boundary}, stage.owner)
    assert tried()[0] == 200
    assert ada.cart(limits.pencil, unit='trial').company['spentMinor'] == PRICE
    # What the order of last month gives back is free in last month and not in this one.
    [first, _] = host.sql(f"SELECT id FROM orders WHERE tenant='{made}' ORDER BY created_at").splitlines()
    stage.cancel(first)
    assert ada.cart(limits.pencil, unit='trial').company['spentMinor'] == PRICE
    assert limits.bound('company-unit:trial') == 0, 'the live shop knows nothing of it'
    passed('A unit has its budget again at the first moment of the month on the clock of the shop, and a cancelled order of last month adds nothing to this one')


OWNED = "(id LIKE 'agent-link:%' OR id LIKE 'company-unit:%')"
KERNEL = f"""SELECT jsonb_build_object(
  'mandates', (SELECT jsonb_agg(to_jsonb(m) ORDER BY tenant,id) FROM kernel_mandates m WHERE {OWNED}),
  'counted', (SELECT jsonb_agg(to_jsonb(s) ORDER BY tenant,id) FROM kernel_mandate_spend s),
  'events', (SELECT count(*) FROM kernel_state_events))"""


def take_over(host):
    """The last step of both migrations, which takes over what stands, as the migration runs it."""
    for step in (LINK_STEP, UNIT_STEP):
        host.sql((ROOT / step).read_text().split('-- veyndo:step\n')[-1])


def previous_release(host):
    """Leaves of the limits only what the previous release wrote: its own tables."""
    host.sql(f"""SET session_replication_role=replica;
      DELETE FROM kernel_state_events e USING kernel_mandate_spend s WHERE s.tenant=e.tenant AND e.entity_kind='mandate_spend' AND e.entity_id=s.id
        AND (s.mandate_id LIKE 'agent-link:%' OR s.mandate_id LIKE 'company-unit:%');
      DELETE FROM kernel_mandate_spend WHERE mandate_id LIKE 'agent-link:%' OR mandate_id LIKE 'company-unit:%';
      DELETE FROM kernel_state_events WHERE entity_kind IN ('mandate','principal') AND {OWNED.replace('id ', 'entity_id ')};
      DELETE FROM kernel_mandates WHERE {OWNED}; DELETE FROM kernel_principals WHERE {OWNED};""")


def old_data(host, limits, other):
    """Links, units and orders of the previous release keep their limits and what they used, and what it still writes counts."""
    ada, bob = Shopper(limits.desk, 'ada'), Shopper(limits.desk, 'bob')
    limits.desk.unit('east', budgetMinor=10 * PRICE, approvalAboveMinor=8 * PRICE)
    limits.desk.employ('east', ada, bob)
    agent, idle, ended = ada.link(approvalMode='never', periodLimitMinor=5 * PRICE), bob.link(), bob.link(periodLimitMinor=PRICE)
    orders = [agent.buy(agent.cart(limits.pencil, unit='east')) for _ in range(3)]
    limits.desk.cancel(orders[0])
    bob.revoke(ended)
    foreign = Shopper(other.desk, 'carol')
    elsewhere = foreign.link(periodLimitMinor=2 * PRICE)
    elsewhere.buy(elsewhere.cart(other.pencil))
    before = limits.link(agent), limits.unit(bob, 'east'), other.link(elsewhere)
    assert before[:2] == ((2 * PRICE, 3 * PRICE, 2), 2 * PRICE), before
    row = f"agent_link_purchases(tenant,id,link_id,cart_id,cart_revision,amount_minor,currency,status) VALUES('{limits.shop.id}','{{}}','{agent.link}','{{}}',1,{PRICE},'EUR','reserved')"
    host.sql('SET session_replication_role=replica; INSERT INTO ' + row.format('standing', 'cart-standing'))

    previous_release(host)
    assert host.sql(f'SELECT count(*) FROM kernel_mandates WHERE {OWNED}') == '0'
    take_over(host)
    assert limits.link(agent)[0] == before[0][0] + PRICE, 'a purchase the previous release has reserved counts'
    assert limits.unit(bob, 'east') == before[1] and other.link(elsewhere) == before[2]
    assert limits.link(idle)[0] == 0 and limits.history('agent-link:' + ended.link)[-1]['terms']['active'] is False
    once = host.sql(KERNEL)
    take_over(host)
    assert host.sql(KERNEL) == once
    passed('Links, units and orders of the previous release keep their limits and what they used in this period; taking over again changes nothing')

    # It still serves during a rollout. These are the statements it sends for a purchase, its order and its end.
    at = f"WHERE tenant='{limits.shop.id}' AND id='{{}}'"
    host.sql(f"UPDATE agent_link_purchases SET status='placed',order_id='{orders[0]}' {at.format('standing')}")
    host.sql('INSERT INTO ' + row.format('rollout', 'cart-rollout'))
    assert limits.link(agent)[:2] == (4 * PRICE, PRICE)
    refused(agent.buy(agent.cart(limits.pencil, 2)), 'link_period_limit_exceeded')
    for _ in range(2):
        host.sql(f"UPDATE agent_link_purchases SET status='released' {at.format('rollout')}")
        assert limits.link(agent)[0] == 3 * PRICE
    allocation = f"'{limits.shop.id}','{orders[0]}','east',date_trunc('month',now() AT TIME ZONE 'UTC')::date,'EUR',{PRICE}"
    host.sql(f"DELETE FROM b2b_budget_allocations WHERE tenant='{limits.shop.id}' AND order_id='{orders[0]}'")
    spent = limits.unit(bob, 'east')
    fresh = limits.shop.order([{'referencedId': limits.pencil, 'quantity': 1}], 'of-the-previous-release')
    host.sql(f"INSERT INTO b2b_budget_allocations(tenant,order_id,unit_id,period_start,currency,amount_minor) VALUES({allocation.replace(orders[0], fresh)})")
    assert limits.unit(bob, 'east') == spent + PRICE
    for _ in range(2):
        host.sql(f"UPDATE b2b_budget_allocations SET released=true WHERE tenant='{limits.shop.id}' AND order_id='{fresh}'")
        assert limits.unit(bob, 'east') == spent
    passed('What the previous release reserves, places and releases while it still serves counts in the same limits, once')

    # A shop that moved while the limits were taken over gets them with its first purchase.
    previous_release(host)
    assert limits.link(agent)[:2] == (None, None), 'nobody reads a sum that is not counted yet'
    assert not isinstance(agent.buy(agent.cart(limits.pencil, unit='east')), Refusal)
    assert limits.link(agent)[0] == 4 * PRICE and limits.unit(bob, 'east') == spent + PRICE
    take_over(host)
    assert other.link(elsewhere) == before[2]
    passed('A link or unit without its mandate gets it with what it used by its first purchase')


def ended_before(limits):
    """An order that ended before its agreement knew gives back when the agreement learns it."""
    ada = Shopper(limits.desk, 'ada')
    limits.desk.unit('late', budgetMinor=10 * PRICE)
    limits.desk.employ('late', ada)
    agent = ada.link(periodLimitMinor=10 * PRICE)
    order = agent.buy(agent.cart(limits.pencil, unit='late'))
    limits.host.sql(f"""SET session_replication_role=replica;
      UPDATE orders SET data=jsonb_set(data,'{{state}}','"cancelled"') WHERE tenant='{limits.shop.id}' AND id='{order}'""")
    assert limits.link(agent)[0] == limits.unit(ada, 'late') == PRICE
    for _ in range(2):
        limits.withdraw(ada, order, 'declined')
        assert limits.link(agent)[:2] == (0, 10 * PRICE) and limits.unit(ada, 'late') == 0, (limits.link(agent), limits.unit(ada, 'late'))
    returned = limits.host.sql(f"SELECT count(*) FROM kernel_mandate_spend WHERE tenant='{limits.shop.id}' AND subject='order:{order}' AND returns_id IS NOT NULL")
    assert returned == '2', returned
    passed('An order that ended before its agreement knew gives back to both limits once, when the agreement learns it')


def erased(limits):
    """Erasing a customer ends what their agents may spend and leaves nothing that names them."""
    zoe = Shopper(limits.desk, 'zoe')
    limits.desk.unit('exit', budgetMinor=10 * PRICE)
    limits.desk.employ('exit', zoe)
    agent = zoe.link(periodLimitMinor=5 * PRICE)
    order = agent.buy(agent.cart(limits.pencil, unit='exit'))
    path = f'/api/merchant/customers/{zoe.email}'
    limits.desk.call(path, {'revision': limits.desk.call(path)['revision']}, method='DELETE')
    refused(Refusal(agent.tool('cart.create')), 'agent_link_invalid')
    tables = limits.host.sql("""SELECT table_name FROM information_schema.columns JOIN information_schema.tables USING(table_schema,table_name)
      WHERE table_schema='public' AND column_name='tenant' AND table_type='BASE TABLE'""").splitlines()
    assert {'agent_links', 'agent_link_purchases', 'kernel_mandates', 'kernel_mandate_spend', 'kernel_state_events', 'b2b_budget_allocations', *BUSINESS_RECORDS} <= set(tables), tables
    named = ' UNION '.join(f"SELECT '{name}' FROM {name} t WHERE tenant='{limits.shop.id}' AND to_jsonb(t)::text ILIKE '%{zoe.email}%'" for name in tables)
    until('nothing but the order itself names the person', lambda: set(limits.host.sql(named).splitlines()) <= BUSINESS_RECORDS)
    left = limits.host.sql(f"SELECT (SELECT count(*) FROM agent_links WHERE customer_id='{zoe.id}'),(SELECT count(*) FROM agent_link_purchases WHERE order_id='{order}')")
    assert left == '0|0', left
    assert limits.history('agent-link:' + agent.link)[-1]['type'] == 'mandate.revoked'
    assert limits.bound('company-unit:exit') == PRICE, 'what the company spent stays its own'
    limits.desk.cancel(order)
    assert limits.bound('company-unit:exit') == limits.bound('agent-link:' + agent.link) == 0
    passed('Erasing a customer deletes the links and their purchases and ends the mandates; no row but those of the order names the person, and the order still gives back')


def scenario(host, provider):
    limits, other = Limits(host, 'limits-shop', provider), Limits(host, 'limits-other')
    os.environ['TEST_DATABASE'] = host.database
    ada, first, _ = one_limit(limits)
    parallel_links(limits, ada)
    bob, agent, last = both_limits(limits, ada)
    given_back(limits, ada, bob, agent, last)
    limits.desk.unit('south', budgetMinor=10 * PRICE)
    limits.desk.employ('south', ada, bob)
    withdrawn(limits, ada, bob)
    ended_payment(limits, ada, bob)
    approvals(limits, ada)
    colleague_approves(limits, ada, bob)
    revoked(limits, ada)
    lowered(limits, ada)
    strangers(limits, other, ada, first)
    periods(limits, ada)
    erased(limits)
    counted = limits.rebuilds()
    passed(f'The history alone rebuilds the mandates, the purchases, what was given back and what each of {counted} limits has bound in its period')
    sandbox_month(host, limits)

    old, neighbour = Limits(host, 'limits-old'), Limits(host, 'limits-neighbour')
    old_data(host, old, neighbour)
    ended_before(old)


def main():
    provider = Provider()
    host = Installation('limits', secrets.token_hex(32), **provider.settings('limits'))
    try:
        host.install()
        scenario(host, provider)
        print('PASS one count for what somebody may still spend')
    finally:
        host.remove()
        provider.close()


if __name__ == '__main__':
    main()
