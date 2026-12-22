#!/usr/bin/env python3
"""Simulated businesses: every role acts on a private sandbox with its own identity; ledger and obligations are counted again here from the recorded steps."""
import json
import os
import socket
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid
from collections import defaultdict
from hashlib import sha256
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from testing.database import psql
from testing.runtime import artifact_path, serve, stop

env = dict(os.environ)
asked = []
mode = {'answer': 'first', 'hold': None, 'when': None, 'entered': threading.Event()}
# The live shop's own search index: its worker writes down every attempt, whoever does what in the shop.
INDEX = {'embedding_jobs', 'embedding_generations', 'embedding_turns', 'knowledge_index_status'}
FOUR = {'rental': ['merchant', 'customer', 'employee', 'accounting'],
        'marketplace': ['merchant', 'customer', 'partner', 'accounting'],
        'supply': ['merchant', 'procurement', 'supplier', 'accounting']}


class Model(BaseHTTPRequestHandler):
    """A model that chooses from the options it is given, or answers something that is not one of them."""

    def log_message(self, *args):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        assert body['instructions'].startswith('[prompt:business-actor@1]'), body['instructions'][:80]
        question = json.loads(body['input'])
        asked.append(question)
        orders = [option for option in question['options'] if option['operation'] == 'order.place']
        if mode['hold'] and (orders or not mode['when']):
            mode['entered'].set()
            mode['hold'].wait(timeout=30)
        option = (orders if mode['answer'] == 'order' and orders else question['options'])[0]
        amount = option['amount'] and option['amount']['max']
        value = {'option': option['id'], 'amount': amount, 'reason': 'Synthetic decision'}
        if mode['answer'] == 'wait':
            value.update(option='wait', amount=None)
        if mode['answer'] == 'foreign':
            value.update(option='merchant.product.save', amount=None)
        answer = {'status': 'completed', 'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': json.dumps(value)}]}], 'usage': {'input_tokens': 10, 'output_tokens': 20}}
        try:
            self.send_response(200)
            self.send_header('Content-Type', 'application/json')
            self.end_headers()
            self.wfile.write(json.dumps(answer).encode())
        except ConnectionError:
            pass  # The run did not wait for this answer any longer.


provider = ThreadingHTTPServer(('127.0.0.1', 0), Model)
threading.Thread(target=provider.serve_forever, daemon=True).start()
with socket.socket() as probe:
    probe.bind(('127.0.0.1', 0))
    base = f'http://127.0.0.1:{probe.getsockname()[1]}'
env.update(DB_POOL_MAX='6', DB_POOL_MIN='0', OPENAI_API_KEY='synthetic-simulator-provider', OPENAI_BASE_URL=f'http://127.0.0.1:{provider.server_address[1]}/v1', PROCESS_ROLE='all', BIND_ADDR=base.removeprefix('http://'), BOOTSTRAP_MODE='serve')


def send(path, body=None, headers=None, method=None):
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(), headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        return error.code, json.load(error)


def call(path, body=None, headers=None, expected=200, method=None):
    status, value = send(path, body, headers, method)
    assert status == expected, (path, status, expected, value)
    return value


def tool(name, arguments, headers):
    return call('/mcp', {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/call', 'params': {'name': name, 'arguments': arguments}}, headers)['result']


def sql(statement):
    return subprocess.check_output(psql(env['DB_CONTAINER'], 'commerce', env['TEST_DATABASE'], '-XqAt', '-v', 'ON_ERROR_STOP=1'), input="BEGIN; SELECT set_config('rac.system','on',true); " + statement + '; COMMIT;', text=True).strip().splitlines()[-1]


def rows(tenant):
    """The number and digest of a shop's rows in every table that belongs to shops."""
    tables = json.loads(sql("SELECT json_agg(c.table_name ORDER BY c.table_name) FROM information_schema.columns c JOIN information_schema.tables t USING(table_schema,table_name) WHERE c.table_schema='public' AND c.column_name='tenant' AND t.table_type='BASE TABLE'"))
    parts = [f"SELECT '{name}' AS name,count(*)::text||' '||md5(coalesce(string_agg(r::text,chr(10) ORDER BY r::text),'')) AS state FROM \"{name}\" r WHERE tenant='{tenant}'" for name in tables]
    return json.loads(sql('SELECT json_object_agg(name,state) FROM (' + ' UNION ALL '.join(parts) + ') s'))


def changed(before, after):
    return {name: (before.get(name), state) for name, state in after.items() if before.get(name) != state}


def wish(business, seed, **more):
    return {'requestId': uuid.uuid4().hex, 'title': f'{business} {seed}', 'business': business, 'roles': FOUR[business], 'decision': 'rules', 'seed': seed, 'stepLimit': 120, 'seconds': 300, **more}


def finished(group, headers, patience=300):
    until = time.monotonic() + patience
    while time.monotonic() < until:
        report = call('/api/agent/scenarios/' + group, headers=headers)
        if all(run['state'] not in ('queued', 'running') for run in report['runs']):
            return report
        time.sleep(.2)
    raise AssertionError(report)


def ended(report):
    """The result of a run that came to its end."""
    run = report['runs'][0]
    assert run['state'] == 'ready', report
    return run['preview']['scenario']


def play(headers, request):
    call('/api/agent/scenario-businesses', request, headers)
    return ended(finished(request['requestId'], headers))


def sequence(result):
    """Who did what to what, without IDs, times or results."""
    return [(step['role'], step['check'], step['operation'], json.dumps(step['input'], sort_keys=True)) for step in result['steps']]


def cents(net_minor, quantity):
    """What a company owes for a line: the net price of one piece in whole cents, times the pieces, plus 19 percent."""
    unit = (net_minor * 200 + 119) // 238
    net = unit * quantity
    return net + (net * 38 + 100) // 200


def count(result):
    """Obligations and ledger balances the recorded steps have to lead to. Reads operations and inputs, never a recorded change."""
    prices, quotes, orders = {}, {}, {}
    ledger = defaultdict(int)
    calendars = set()

    def post(debit, credit, minor):
        ledger[debit] += minor
        ledger[credit] -= minor

    for step in result['steps']:
        if step['result'] != 'done':
            continue
        operation, given = step['operation'], step['input']
        target, minor, quantity = given['target'], given.get('amountMinor'), given.get('quantity')
        order = orders.get(target.split('/')[0])
        if operation in ('offer.create', 'offer.submit'):
            prices[target] = minor
        elif operation == 'capacity.open':
            calendars.add(target)
        elif operation == 'quote.request':
            quotes[f'quote-{len(quotes) + 1}'] = {'quantity': quantity}
        elif operation == 'quote.offer':
            quotes[target]['unit'] = minor
        elif operation == 'order.place':
            name = f'order-{len(orders) + 1}'
            if target in quotes:
                total = cents(quotes[target]['unit'], quotes[target]['quantity'])
            elif result['business'] == 'supply':
                total = cents(prices[target], quantity)
            else:
                total = prices[target] * (quantity or 1)
            duties = {'book_receivable': 'satisfied', 'capture_payment': 'ready'}
            if target in calendars:
                duties.update(capacity_1_reserve='satisfied', capacity_1_provide='ready')
            else:
                duties.update(allocate_stock='satisfied', ship_parcel='pending', attest_delivery='pending')
            orders[name] = {'total': total, 'duties': duties}
            post(f'receivable:{name}', f'revenue:{name}', total)
        elif operation == 'payment.settle':
            order['duties']['capture_payment'] = 'satisfied'
            if 'ship_parcel' in order['duties']:
                order['duties']['ship_parcel'] = 'ready'
        elif operation == 'order.ship':
            order['duties'].update(ship_parcel='satisfied', attest_delivery='ready')
        elif operation == 'delivery.confirm':
            order['duties']['attest_delivery'] = 'satisfied'
        elif operation == 'window.provide':
            order['duties']['capacity_1_provide'] = 'satisfied'
        elif operation == 'rental.open':
            order.update(deposit=minor, damage=0)
            order['duties'].update(rental_1_reserve='satisfied', rental_1_hold_deposit='satisfied', rental_1_hand_over='ready', rental_1_return='pending', rental_1_settle_deposit='pending')
            post(f'deposit_held:{target}', f'deposit_owed:{target}', minor)
        elif operation == 'rental.hand_over':
            order['duties'].update(rental_1_hand_over='satisfied', rental_1_return='ready')
        elif operation == 'rental.take_back':
            order['duties'].update(rental_1_return='satisfied', rental_1_settle_deposit='ready')
        elif operation == 'rental.claim_damage':
            order['damage'] = minor
            post(f'deposit_owed:{target}', f'deposit_claimed:{target}', minor)
        elif operation == 'rental.close':
            order['duties']['rental_1_settle_deposit'] = 'satisfied'
            post(f'deposit_owed:{target}', f'deposit_held:{target}', order['deposit'] - order['damage'])
        elif operation == 'split.record':
            order['shares'] = {'partner': order['total'] - minor, 'marketplace': minor}
            for party, share in order['shares'].items():
                post(f'escrow:{target}', f'party:{party}', share)
        elif operation == 'payout.release':
            party = target.split('/')[1]
            post(f'party:{party}', f'settled:{party}', order['shares'][party])
        elif operation == 'split.refund':
            partner = minor * order['shares']['partner'] // order['total']
            for party, part in (('partner', partner), ('marketplace', minor - partner)):
                post(f'party:{party}', f'escrow:{target}', part)
    return {name: order['total'] for name, order in orders.items()}, {name: order['duties'] for name, order in orders.items()}, {name: balance for name, balance in ledger.items() if balance}


def stored(tenant, result):
    """Totals, obligations and balances of the run's orders as the database holds them, under the names of the run."""
    totals, duties, ledger = {}, {}, {}
    for order in result['orders']:
        name, key = order['name'], order['id']
        agreement = sql(f"SELECT DISTINCT agreement_id FROM kernel_ledger_transactions WHERE tenant='{tenant}' AND id IN (SELECT transaction_id FROM kernel_ledger_entries WHERE tenant='{tenant}' AND account_id LIKE 'acct:receivable:{key}:%')")
        duties[name] = json.loads(sql(f"SELECT json_object_agg(node_key,state) FROM kernel_obligations WHERE tenant='{tenant}' AND agreement_id='{agreement}'"))
        entries = json.loads(sql(f"SELECT coalesce(json_object_agg(account_id,balance),'{{}}') FROM (SELECT account_id,sum(debit_minor-credit_minor) balance FROM kernel_ledger_entries WHERE tenant='{tenant}' AND transaction_id IN (SELECT id FROM kernel_ledger_transactions WHERE tenant='{tenant}' AND agreement_id='{agreement}') GROUP BY account_id) s"))
        for account, balance in entries.items():
            kind, holder = account.removeprefix('acct:').split(':')[:2]
            holder = name if kind not in ('party', 'settled') else holder.rsplit('_', 1)[1]
            ledger[f'{kind}:{holder}'] = ledger.get(f'{kind}:{holder}', 0) + balance
        totals[name] = ledger[f'receivable:{name}']
    return totals, duties, {name: balance for name, balance in ledger.items() if balance}


def differences(result, tenant):
    """Where the shop's books differ from the count of the recorded steps."""
    counted, held = count(result), stored(tenant, result)
    return [(kind, left, right) for kind, left, right in zip(('totals', 'obligations', 'ledger'), counted, held) if left != right]

with artifact_path('business-simulator.log').open('w') as log:
    server = serve(env, base, log)
    try:
        suffix = uuid.uuid4().hex[:12]

        def person(name, role, permissions='null'):
            account = call('/api/auth/register', {'name': name, 'email': f'{name}-{suffix}@example.test', 'password': 'Synthetic-Simulator-2026!', 'workspaceId': f'{name}-{suffix}'})
            sql(f"INSERT INTO memberships(tenant,user_id,role,permissions) VALUES('workshop','{account['user']['id']}','{role}','{permissions}')")
            return {'Authorization': 'Bearer ' + account['token'], 'x-tenant': 'workshop'}

        live = person('owner', 'owner')
        sql("INSERT INTO tenant_resource_limits(tenant,daily_ai) VALUES('workshop',1000) ON CONFLICT(tenant) DO UPDATE SET daily_ai=1000")
        first, second = ({**live, 'x-tenant': call('/api/environments', {'name': name}, live)['id']} for name in ('Simulated business', 'Simulated business again'))
        stage = first['x-tenant']

        # Who may start what, and where.
        start = '/api/agent/scenario-businesses'
        call(start, wish('rental', 1), live, 409)
        call(start, wish('rental', 1), {'x-tenant': stage}, 401)
        for refused in ({'roles': ['customer', 'employee']}, {'roles': ['merchant', 'customer', 'partner']}, {'roles': ['merchant', 'customer', 'qa_agent']}, {'stepLimit': 0}, {'stepLimit': 121}, {'seconds': 1801}, {'aiCallLimit': 3}, {'inference': {'provider': 'openai'}}, {'decision': 'model'}, {'seed': -1}):
            call(start, {**wish('rental', 1), **refused}, first, 400)
        clerk = {**person('clerk', 'viewer', json.dumps(['assistant.use', 'channels.read', 'environments.manage', 'catalog.read', 'orders.read', 'orders.write', 'knowledge.read'])), 'x-tenant': stage}
        denied = call(start, wish('marketplace', 1), clerk, 403)
        assert 'catalog.write' in json.dumps(denied), denied
        allowed = lambda person: {offer['name']: [role['name'] for role in offer['roles'] if role['allowed']] for offer in call('/api/agent/scenarios', headers=person)['businesses']}
        assert allowed(first) == FOUR, allowed(first)
        assert allowed(clerk) == {'rental': ['customer', 'employee'], 'marketplace': ['customer'], 'supply': ['procurement']}, allowed(clerk)
        assert sql(f"SELECT count(*) FROM tasks WHERE tenant='{stage}'") == '0'
        print('PASS a simulation starts only in a private sandbox, only signed in, and hands on only rights its starter holds', flush=True)

        time.sleep(4)
        before = rows('workshop')

        results = {}
        for business in FOUR:
            request = wish(business, 7)
            if business == 'supply':
                begun = tool('merchant.scenario.business', request, first)
                assert not begun.get('isError'), begun
                result = ended(finished(request['requestId'], first))
            else:
                result = play(first, request)
            results[business] = result
            artifact_path(f'business-{business}.json').write_text(json.dumps(result, indent=1))
            assert result['outcome'] == 'completed' and result['decision'] == 'rules' and result['aiCalls'] == 0, result['outcome']
            assert [step['index'] for step in result['steps']] == list(range(len(result['steps'])))
            for role in FOUR[business]:
                own = [step for step in result['steps'] if step['role'] == role]
                assert any(step['result'] == 'done' and not step['check'] for step in own), (business, role, 'did nothing')
                checks = [step for step in own if step['check']]
                assert len(checks) == 1 and checks[0]['result'] == 'refused' and checks[0]['problem']['status'] in (401, 403) and not checks[0]['changes'], checks
            assert {step['result'] for step in result['steps']} == {'done', 'refused'}, result['summary']
            assert all(step['calls'] and step['decision'] == {'by': 'check' if step['check'] else 'rules'} for step in result['steps'])
            assert len(result['orders']) >= 2 and result['ledgerBalanced'] is True
            assert not differences(result, stage), differences(result, stage)
            totals, duties, ledger = count(result)
            assert {order['name']: order['totalMinor'] for order in result['orders']} == totals
            assert {order['name']: order['obligations'] for order in result['orders']} == duties
            assert set(sum((list(states.values()) for states in duties.values()), [])) == {'satisfied'}, duties
            print(f"PASS {business}: {len(result['steps'])} steps of four roles, {len(totals)} orders; obligations and {len(ledger)} balances equal the count of the recorded steps", flush=True)

        # Whatever the start value draws, the shop accepts every step of the rules and its books equal the count.
        for business in FOUR:
            for seed in range(20, 24):
                drawn = play(second, wish(business, seed))
                assert drawn['outcome'] == 'completed' and {step['result'] for step in drawn['steps']} == {'done', 'refused'}, (business, seed, [step for step in drawn['steps'] if step['result'] not in ('done', 'refused')])
                assert not differences(drawn, second['x-tenant']), (business, seed, differences(drawn, second['x-tenant']))
        print('PASS four more start values of each business: no step fails and the books equal the count', flush=True)
        for business, roles in (('rental', ['merchant', 'customer']), ('marketplace', ['merchant', 'customer', 'accounting']), ('supply', ['merchant', 'procurement'])):
            fewer = play(second, {**wish(business, 31), 'roles': roles})
            assert fewer['outcome'] == 'completed' and fewer['roles'] == roles == [person['role'] for person in fewer['summary']], fewer
            assert fewer['orders'] and all(order['openObligations'] for order in fewer['orders']) and not differences(fewer, second['x-tenant']), (business, differences(fewer, second['x-tenant']))
        print('PASS with fewer roles the work of the missing ones stays open and the books still equal the count', flush=True)

        # The count notices a step that is missing or has another amount.
        for business, operation in (('rental', 'rental.close'), ('marketplace', 'payout.release'), ('supply', 'delivery.confirm')):
            steps = results[business]['steps']
            position = next(i for i, step in enumerate(steps) if step['operation'] == operation and step['result'] == 'done')
            assert differences({**results[business], 'steps': steps[:position] + steps[position + 1:]}, stage), operation
        refund = next(step for step in results['marketplace']['steps'] if step['operation'] == 'split.refund')
        refund['input']['amountMinor'] += 1
        assert differences(results['marketplace'], stage)
        refund['input']['amountMinor'] -= 1
        assert not differences(results['marketplace'], stage)
        print('PASS a missing step or one more cent makes the count differ from the books', flush=True)

        # Every role comes through its own door, and the customer got nowhere with a merchant's work.
        ways = {(step['role'], call_['via']) for result in results.values() for step in result['steps'] if step['result'] == 'done' for call_ in step['calls']}
        assert {('employee', 'mcp'), ('accounting', 'eis'), ('accounting', 'http'), ('partner', 'http'), ('partner', 'mcp'), ('supplier', 'mcp'), ('procurement', 'http')} <= ways, ways
        attempt = next(step for step in results['rental']['steps'] if step['role'] == 'customer' and step['check'])
        assert attempt['operation'] == 'offer.create' and attempt['calls'] == [{'via': 'http', 'name': 'POST /api/merchant/products', 'status': 401}], attempt
        assert sql(f"SELECT count(*) FROM products WHERE tenant='{stage}' AND id LIKE 'sim\\_%\\_no\\_%'") == '0'
        assert int(sql(f"SELECT count(*) FROM products WHERE tenant='{stage}' AND id LIKE 'sim\\_%'")) == 6
        print('PASS a merchant action tried by the simulated customer is refused and leaves no product', flush=True)

        # The same start value in another sandbox, and another one in the same.
        for business in ('rental', 'marketplace'):
            again = play(second, wish(business, 7))
            assert sequence(again) == sequence(results[business]) and again['sequenceDigest'] == results[business]['sequenceDigest']
            assert not differences(again, second['x-tenant'])
            assert {order['id'] for order in again['orders']}.isdisjoint(order['id'] for order in results[business]['orders'])
        other = play(first, wish('rental', 8))
        assert sequence(other) != sequence(results['rental']) and other['sequenceDigest'] != results['rental']['sequenceDigest']
        assert not differences(other, stage), differences(other, stage)
        assert not asked, 'Fixed rules must not ask a model'
        assert sql("SELECT count(*) FROM tenant_ai_usage WHERE tenant='workshop'") == '0'
        print('PASS equal start values give the same sequence in two sandboxes, another one a different sequence, without a model call', flush=True)

        assert sql('SELECT count(*) FROM simulated_members') == '0', 'Identities end with their run'
        after = changed(before, rows('workshop'))
        assert set(after) <= INDEX, after
        print(f'PASS every run by fixed rules left every row of the live shop as it was ({len(before)} tables compared)', flush=True)
        report = call('/api/agent/scenarios', headers=first)
        assert {item['kind'] for item in report['scenarios']} == {'business'}, report['scenarios']
        assert 'token' not in json.dumps(results).lower() and 'Bearer' not in json.dumps(results)

        # The identity of a role is worth something only in its own sandbox, for its own rights and until it ends.
        def identity(tenant, rights, minutes=10):
            token = uuid.uuid4().hex + uuid.uuid4().hex
            name = uuid.uuid4().hex
            sql(f"INSERT INTO simulated_members(tenant,id,run_id,role,digest,permissions,expires_at) VALUES('{tenant}','simulated-{name}-merchant','{name}','merchant','{sha256(token.encode()).hexdigest()}','{json.dumps(rights)}',now()+interval '{minutes} minutes')")
            return {'Authorization': 'Bearer ' + token, 'x-tenant': tenant}

        role = identity(stage, ['orders.read'])
        own = '/api/merchant/commerce/capacity/anything'
        call(own, headers=role)
        product = {'id': 'sim_foreign', 'revision': 0}
        for path, body, headers, expected in (
                ('/api/merchant/products', product, role, 403),
                (own, None, {**role, 'x-tenant': 'workshop'}, 403),
                (own, None, {**role, 'x-tenant': second['x-tenant']}, 403),
                ('/api/auth/session', None, role, 403),
                ('/api/environments', {'name': 'Another sandbox'}, role, 403),
                (start, wish('rental', 1), role, 403),
                (own, None, identity('workshop', ['orders.read']), 403),
                (own, None, identity(stage, ['orders.read'], -1), 401)):
            status, value = send(path, body, headers)
            assert status == expected, (path, headers['x-tenant'], status, expected, value)
        sql('DELETE FROM simulated_members')
        print('PASS the identity of a role is refused in the live shop, in another sandbox, for account pages, for rights it lacks and after its end', flush=True)

        # A model decides, within what the role can do and within its number of calls.
        thinking = {'decision': 'model', 'inference': {'provider': 'openai'}, 'instruction': 'Sell a lot', 'aiCallLimit': 120}
        used = lambda: int(sql("SELECT coalesce(sum(attempts),0) FROM tenant_ai_usage WHERE tenant='workshop'"))
        smart = play(first, wish('marketplace', 3, **thinking))
        assert smart['outcome'] == 'completed' and not differences(smart, stage), smart['outcome']
        decided = [step for step in smart['steps'] if not step['check']]
        assert len(asked) == len(decided) == smart['aiCalls'] == used(), (len(asked), len(decided), smart['aiCalls'], used())
        for step, question in zip(decided, asked):
            offered = next(option for option in question['options'] if (option['operation'], option['target']) == (step['operation'], step['input']['target']))
            assert question['role'] == step['role'] and question['goal'] == 'Sell a lot', question
            assert (step['input'].get('amountMinor') or step['input'].get('quantity')) == (offered['amount'] and offered['amount']['max']), step
            assert step['decision']['by'] == 'model' and step['decision']['provider'] == 'openai' and step['decision']['reason'] == 'Synthetic decision', step
        assert smart['prompt']['registered'] and smart['prompt']['templates'][0]['id'] == 'business-actor@1'
        told = json.dumps(asked)
        assert not any(order['id'] in told for order in smart['orders']) and 'sim_' not in told and 'token' not in told.lower()
        calls = used()
        few = play(first, wish('rental', 3, **{**thinking, 'aiCallLimit': 4}))
        assert few['outcome'] == 'ai_budget' and few['aiCalls'] == 4 and used() == calls + 4, few
        sql(f"UPDATE tenant_resource_limits SET daily_ai={calls + 4} WHERE tenant='workshop'")
        none = play(first, wish('rental', 3, **thinking))
        assert none['outcome'] == 'ai_budget' and none['aiCalls'] == 0 and used() == calls + 4, none
        sql("UPDATE tenant_resource_limits SET daily_ai=1000 WHERE tenant='workshop'")
        print(f"PASS a model decided {len(decided)} steps among the options of each role; the run's calls and the shop's daily AI budget both end a run", flush=True)
        mode['answer'] = 'foreign'
        stubborn = play(first, {**wish('rental', 3, **thinking), 'stepLimit': 5})
        assert stubborn['outcome'] == 'step_limit' and [(step['result'], step['calls']) for step in stubborn['steps']] == [('invalid', [])] * 5, stubborn
        mode['answer'] = 'wait'
        lazy = play(first, wish('rental', 3, **thinking))
        assert lazy['outcome'] == 'idle' and {step['result'] for step in lazy['steps']} == {'waited', 'refused'} and not lazy['orders'], lazy
        mode['answer'] = 'first'
        print('PASS an answer that is no option of the role is recorded and never sent; a business in which everybody waits ends', flush=True)

        # Limits and stopping.
        short = play(first, {**wish('marketplace', 7), 'stepLimit': 9})
        assert short['outcome'] == 'step_limit' and sequence(short) == sequence(results['marketplace'])[:9], short['outcome']
        assert not differences(short, stage), differences(short, stage)
        mode['hold'] = threading.Event()
        began = time.monotonic()
        slow = play(first, {**wish('rental', 3, **thinking), 'seconds': 5})
        assert slow['outcome'] == 'time_limit' and time.monotonic() - began < 25, (slow['outcome'], time.monotonic() - began)
        mode['hold'].set()
        mode.update(hold=threading.Event(), entered=threading.Event())
        request = wish('rental', 3, **thinking)
        run = call(start, request, first)['runs'][0]['taskId']
        assert mode['entered'].wait(timeout=20)
        alive = sql(f"SELECT string_agg(role,',' ORDER BY role) FROM simulated_members WHERE run_id='{run}'")
        assert alive == 'accounting,customer,employee,merchant,reader', alive
        other_owner = {**person('neighbour', 'owner'), 'x-tenant': stage}
        call(f"/api/agent/scenarios/{request['requestId']}/stop", {}, other_owner, 404)
        halted = call(f"/api/agent/scenarios/{request['requestId']}/stop", {}, first)
        assert halted['runs'] == [{'taskId': run, 'state': 'cancelled'}], halted
        assert sql(f"SELECT count(*) FROM simulated_members WHERE run_id='{run}'") == '0'
        mode['hold'].set()
        mode['hold'] = None
        time.sleep(1)
        assert call(f"/api/agent/scenarios/{request['requestId']}/stop", {}, first) == halted
        assert finished(request['requestId'], first)['runs'][0]['state'] == 'cancelled'
        assert sql(f"SELECT count(*) FROM products WHERE tenant='{stage}' AND id LIKE 'sim\\_{sha256(run.encode()).hexdigest()[:12]}%'") == '0'
        print('PASS steps, time and a stop by its owner end a run; a stopped run has no identities left and does nothing with a late answer', flush=True)

        # The server dies while an order waits for a locked product.
        mode.update(answer='order', when='order.place', hold=threading.Event(), entered=threading.Event())
        request = wish('marketplace', 5, **thinking)
        run = call(start, request, first)['runs'][0]['taskId']
        assert mode['entered'].wait(timeout=60)
        blocker = subprocess.Popen(psql(env['DB_CONTAINER'], 'commerce', env['TEST_DATABASE'], '-XqAt', '-v', 'ON_ERROR_STOP=1'), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        blocker.stdin.write(f"BEGIN; SELECT set_config('rac.system','on',true); SELECT id FROM products WHERE tenant='{stage}' AND id LIKE 'sim%' FOR UPDATE; SELECT 'locked';\n")
        blocker.stdin.flush()
        while blocker.stdout.readline().strip() != 'locked':
            assert blocker.poll() is None
        mode['hold'].set()
        mode['hold'] = None
        waiting = "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%FOR UPDATE OF p%'"
        for _ in range(200):
            if sql(waiting) != '0':
                break
            time.sleep(.05)
        assert sql(waiting) != '0', 'The order did not reach the locked product'
        server.kill()
        server.wait()
        blocker.stdin.write('ROLLBACK;\n\\q\n')
        blocker.stdin.flush()
        blocker.communicate(timeout=10)
        sql(f"UPDATE tasks SET run_until=now()-interval '1 second' WHERE tenant='{stage}' AND id='{run}'")
        server = serve(env, base, log)
        broken = finished(request['requestId'], first)['runs'][0]
        assert broken['state'] == 'uncertain', broken
        call(f'/api/agent/runs/{run}/resume', {'revision': broken['revision'], 'approve': True}, first)
        resumed = ended(finished(request['requestId'], first))
        lost = [step for step in resumed['steps'] if step['result'] == 'unknown']
        assert [(step['operation'], step['role']) for step in lost] == [('order.place', 'customer')], lost
        assert resumed['outcome'] == 'completed' and len(resumed['orders']) == 3 and not differences(resumed, stage), resumed['outcome']
        assert sql('SELECT count(*) FROM simulated_members') == '0'
        print('PASS a run whose server died in the middle of an order names that step and goes on after a person resumed it', flush=True)
        after = changed(before, rows('workshop'))
        assert set(after) <= INDEX | {'tenant_ai_usage', 'tenant_resource_limits', 'memberships'}, after
    finally:
        stop(server)
        provider.shutdown()
