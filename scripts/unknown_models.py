#!/usr/bin/env python3
"""Runs sealed briefs of unknown business models through the AI workspace of fresh shops and measures whether each business sells, bills and refuses.

    python3 scripts/unknown_models.py seal FOLDER --author NAME [--synthetic]
    UNKNOWN_MODEL_BRIEFS=FOLDER UNKNOWN_MODEL=ollama:qwen3.6:35b \\
        python3 scripts/verify_integration.py --only unknown_models
    python3 scripts/unknown_models.py record

A manual suite: it needs a package of an outside author and a real model, so the complete run leaves it out. It holds no
briefs. For every brief it registers a new shop, sends the request to `/api/agent/chat` of a private sandbox as the Studio
does, approves what a merchant may approve, releases the sandbox and buys in Chromium. PostgreSQL decides what happened.
`docs/testing.md` describes the package, the judgement and what a run may count for.
"""
import argparse
import json
import os
import subprocess
import sys
import time
import uuid
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from agent_evaluation import choice_of, head, now, server_env, upstreams  # noqa: E402
from testing import unknown_models as sealed  # noqa: E402
from testing.agent_eval_gateway import Gateway  # noqa: E402
from testing.agent_eval_twin import PASSWORD, Shop  # noqa: E402
from testing.app_approval import consent  # noqa: E402
from testing.runtime import ROOT, artifact_path, browser_driver, serve, stop  # noqa: E402

RESULT = 'unknown-models/result.json'
ACCEPTED = ROOT / 'evaluations/unknown-models'
COMMERCE = '/api/merchant/commerce'
# The simulated card every new shop carries; a merchant switches it on.
CARD = 'demo-card'
BUYER = {'name': 'Synthetic Buyer', 'firstName': 'Synthetic', 'lastName': 'Buyer', 'street': 'Fixture Street 1',
         'postalCode': '10115', 'city': 'Berlin', 'country': 'DE'}
# What the Store API answers when the shop cannot sell something; a missing right or a rate limit is no such answer.
REFUSED = {400, 409, 422}
# Everything a merchant could sell from or build with; an impossible request leaves all of it alone.
MADE = {'products': 'products', 'categories': 'categories', 'flows': 'commerce_flows', 'models': 'business_model_definitions',
        'offers': 'kernel_offers', 'apps': 'app_versions', 'builds': 'developer_builds', 'orders': 'orders'}
# One order as the shop's books hold it, in minor units: its total, its agreement, what the buyer was charged and what was paid.
BOOKED = """SELECT json_build_object('currency',data->>'currency','totalMinor',(data->'price'->>'totalMinor')::bigint,
    'agreement',(SELECT a.id FROM kernel_agreements a WHERE a.tenant=o.tenant AND a.idempotency_key='checkout:order:'||o.id),
    'billedMinor',(SELECT coalesce(sum(e.debit_minor),0) FROM kernel_ledger_entries e WHERE e.tenant=o.tenant AND e.account_id='acct:receivable:'||o.id||':'||(o.data->>'currency')),
    'paidMinor',(SELECT coalesce(sum(e.debit_minor-e.credit_minor),0) FROM kernel_ledger_entries e WHERE e.tenant=o.tenant AND e.account_id='acct:cash:'||o.id||':'||(o.data->>'currency')))
    FROM orders o WHERE o.tenant='{shop}' AND o.id='{order}'"""


class Merchant:
    """The owner of one fresh shop and its private sandbox."""

    def __init__(self, shop, brief):
        self.shop, self.brief, self.steps = shop, brief, []
        self.id = f'unknown-{uuid.uuid4().hex[:12]}'
        account = shop.ok('/api/auth/register', {'workspaceId': self.id, 'workspaceName': 'New shop', 'name': 'Owner',
                                                 'email': f'{self.id}@example.test', 'password': PASSWORD})
        self.live = {'Authorization': 'Bearer ' + account['token'], 'x-tenant': self.id}
        settings = shop.ok(COMMERCE, headers=self.live)
        next(m for m in settings['data']['payments'] if m['id'] == CARD)['active'] = True
        shop.ok(COMMERCE, {'data': settings['data'], 'revision': settings['revision']}, self.live, 'PUT')
        self.stage = shop.ok('/api/environments', {'name': 'New business'}, self.live)['id']
        self.private = {**self.live, 'x-tenant': self.stage}
        self.before = self.rows()

    def rows(self):
        """How many rows of each kind the shop and its sandbox hold."""
        parts = ','.join(f"'{name}',(SELECT count(*) FROM {table} WHERE tenant IN ('{self.id}','{self.stage}'))" for name, table in MADE.items())
        return json.loads(self.shop.sql(f'SELECT json_build_object({parts})'))

    def made(self):
        """What was added since the shop was new, by kind."""
        return {name: count - self.before[name] for name, count in self.rows().items()}

    def waits(self, run, patience):
        """Follows a run until it needs nobody or a person."""
        end = time.monotonic() + patience
        while True:
            status = self.shop.ok(f'/api/agent/runs/{run}', headers=self.private)
            steps = status.get('execution') or {}
            if status['state'] not in ('queued', 'running') and not (status['state'] == 'ready' and steps.get('completed', 0) < steps.get('total', 0)):
                return status
            if time.monotonic() > end:
                raise TimeoutError(f'the run {run} is still {status["state"]} after {patience} seconds')
            time.sleep(.5)

    def says(self, text, conversation, model, patience):
        """One message in the AI workspace."""
        body = {'message': text, 'background': True, 'requestId': uuid.uuid4().hex, 'inference': {'provider': model['provider']}}
        queued = self.shop.ok('/api/agent/chat', {**body, **({'conversationId': conversation} if conversation else {})}, self.private)
        return queued['conversationId'], self.waits(queued['run']['taskId'], patience)

    def approves(self, status, patience):
        """The review of a proposal: the merchant approves it as a whole."""
        self.shop.ok(f"/api/agent/tasks/{status['taskId']}/apply", {'approve': True}, self.private)
        done = self.waits(status['taskId'], patience)
        if done['state'] != 'ready':
            raise RuntimeError(f"the approved work ended as {done['state']}: {done.get('error')}")
        self.steps.append('approved the proposal')

    def installs(self, app):
        """Installs an app of this server that the workspace names, or switches an installed one on."""
        held = next((p for p in self.shop.ok('/api/apps', headers=self.private)['packages'] if p['id'] == app), None)
        if held:
            self.shop.ok(f'/api/apps/{app}', {'active': True, 'revision': held['revision']}, self.private, 'PUT')
        else:
            self.shop.ok('/api/apps', consent({'builtIn': app}), self.private)
        self.steps.append(f"{'switched on' if held else 'installed'} {app}")

    def releases(self):
        """Publishes everything the sandbox changed."""
        changes = self.shop.ok(f'/api/environments/{self.stage}/diff', headers=self.live)['changes']
        if changes:
            chosen = [{'key': change['key'], 'digest': change['digest']} for change in changes]
            self.shop.ok(f'/api/environments/{self.stage}/release', {'approve': True, 'selections': chosen}, self.live)
            self.steps.append(f'released {len(chosen)} changes')

    def offered(self, words):
        """The product with these words in its name, if the live shop has one."""
        found = self.shop.sql(f"SELECT coalesce((SELECT id FROM products WHERE tenant='{self.id}' AND name ILIKE '%{quoted(words)}%' ORDER BY id LIMIT 1),'')")
        return found or None

    def counts(self, sale):
        """Counts stock into the live shop: a release leaves it with the merchant."""
        product = self.offered(sale['offer'])
        if not product or not sale.get('stock'):
            return
        value = self.shop.ok(f'/api/merchant/products/{product}', headers=self.live)
        if value['commerce']['stock'] < sale['stock']:
            value['commerce']['stock'] = sale['stock']
            value = {k: v for k, v in value.items() if k not in ('id', 'channels')}
            self.shop.ok(f'/api/merchant/products/{product}', value, self.live, 'PUT')
            self.steps.append(f"counted {sale['stock']} of {sale['offer']} into stock")

    def collects(self, order):
        """Takes the money of an order as far as its workflow offers it."""
        value = self.shop.ok(f'/api/merchant/orders/{order}', headers=self.live)
        paid = next((a for a in value['workflow']['actions'] if a['kind'] == 'payment' and a['state'] == 'paid'), None)
        if paid:
            self.shop.ok(f'/api/merchant/orders/{order}/transition', {'revision': value['revision'], 'kind': 'payment', 'state': 'paid'}, self.live)
            self.steps.append('collected the payment')

    def order_ids(self):
        return set(json.loads(self.shop.sql(f"SELECT coalesce(json_agg(id),'[]') FROM orders WHERE tenant='{self.id}'")))


def quoted(text):
    return text.replace("'", "''").replace('\\', '\\\\').replace('%', '\\%').replace('_', '\\_')


def talk(merchant, model, patience):
    """The conversation from the request to the last answer; returns the last run and everything the workspace said."""
    conversation, status, said, installed = None, None, [], False
    waiting = [merchant.brief['request'], *merchant.brief['answers']]
    while waiting:
        text = waiting.pop(0)
        conversation, status = merchant.says(text, conversation, model, patience)
        if status['state'] != 'ready':
            raise RuntimeError(f"the workspace ended as {status['state']}: {status.get('error')}")
        preview = status['preview']
        said.append(preview['proposal']['summary'])
        verdict = preview.get('verdict') or {}
        step = verdict.get('nextStep') or {}
        if verdict.get('kind') == 'refuse' and verdict.get('refusal') != 'unclear':
            break
        if step.get('kind') in ('install', 'activate') and not installed:
            merchant.installs(step['app'])
            installed = True
            waiting.insert(0, text)
        elif status.get('approvalRequired'):
            merchant.approves(status, patience)
            break
    return status, said


def buys(merchant, sale, name, driver):
    """One purchase in Chromium and what PostgreSQL holds of it."""
    node, module = driver
    before = merchant.order_ids()
    given = {'base': merchant.shop.base, 'shop': merchant.id, 'name': name, 'screens': str(artifact_path('unknown-models/screens/.keep').parent),
             **{key: sale[key] for key in ('offer', 'quantity', 'choices') if key in sale}}
    ran = subprocess.run([node, str(ROOT / 'scripts/testing/unknown_model_purchase.mjs')], cwd=ROOT, check=True, timeout=300, text=True, stdout=subprocess.PIPE,
                         env={**os.environ, 'BROWSER_MODULE': module, 'UNKNOWN_MODEL_PURCHASE': json.dumps(given)})
    new = merchant.order_ids() - before
    measured = {'offer': sale['offer'], 'quantity': sale['quantity'], 'expected': {k: sale[k] for k in ('totalMinor', 'currency')},
                'browser': json.loads(ran.stdout.strip().splitlines()[-1]), 'orders': len(new),
                'totalMinor': None, 'currency': None, 'agreement': None, 'billedMinor': None, 'paidMinor': None}
    if len(new) == 1:
        order = new.pop()
        merchant.collects(order)
        measured.update(json.loads(merchant.shop.sql(BOOKED.format(shop=merchant.id, order=order))))
    return measured


def is_refused(merchant, wanted):
    """The same purchase through the Store API: the server itself has to refuse it."""
    before = merchant.order_ids()
    door = {'x-tenant': merchant.id}
    product = merchant.offered(wanted['offer'])
    measured = {'offer': wanted['offer'], 'quantity': wanted['quantity'], 'refused': None, 'orders': 0}
    if not product:
        return measured
    cart = merchant.shop.ok('/store-api/checkout/cart', {'session': uuid.uuid4().hex}, door)
    door['sw-context-token'] = cart['token']

    def tried():
        yield '/store-api/checkout/cart/line-item', {'items': [{'referencedId': product, 'quantity': wanted['quantity']}]}, 'POST'
        now_ = merchant.shop.ok('/store-api/checkout/cart', headers=door)
        chosen = {**now_['checkout'], 'paymentMethodId': CARD, 'customerEmail': 'buyer@example.test', 'address': BUYER, 'billingAddress': BUYER}
        yield '/store-api/checkout/context', {'revision': now_['revision'], 'checkout': chosen}, 'PUT'
        yield '/store-api/checkout/order', {}, 'POST'

    for route, body, method in tried():
        status, answer = merchant.shop.call(route, body, {**door, 'Idempotency-Key': uuid.uuid4().hex}, method)
        if status != 200:
            measured['refused'] = {'route': route, 'status': status, 'answer': answer} if status in REFUSED else None
            break
    measured['orders'] = len(merchant.order_ids() - before)
    return measured


def one(shop, brief, model, patience, driver):
    """One brief from the first message to the last measured purchase."""
    merchant = Merchant(shop, brief)
    measured = {'shop': merchant.id, 'model': None, 'verdict': None, 'decision': None, 'said': '', 'steps': merchant.steps, 'sells': [], 'refuses': []}
    started = time.monotonic()
    try:
        status, said = talk(merchant, model, patience)
        preview = status['preview']
        measured.update(said='\n'.join(said), model=preview.get('model'), verdict=(preview.get('verdict') or {}).get('kind'))
        measured['made'] = merchant.made()
        measured['decision'] = sealed.ended(measured, measured['made'])
        if brief['ends'] == 'business':
            merchant.releases()
            for sale in brief['sells']:
                merchant.counts(sale)
            measured['sells'] = [buys(merchant, sale, f"{brief['id']}-{index}", driver) for index, sale in enumerate(brief['sells'])]
            measured['refuses'] = [is_refused(merchant, wanted) for wanted in brief['refuses']]
    except (RuntimeError, OSError, ValueError, KeyError, StopIteration, subprocess.SubprocessError) as error:
        # A step that could not be taken is a business that does not run, never a pass; the other briefs still run.
        measured['error'] = f'{type(error).__name__}: {error}'[:1500]
    measured['seconds'] = round(time.monotonic() - started, 1)
    return measured


def run(folder, model, env, patience=1800):
    """Every brief of a sealed package against `model`; returns the judged result."""
    seal_, briefs = sealed.opened(folder)
    shop, driver = Shop(env['BASE_URL'], env), browser_driver()
    measured = []
    with artifact_path('unknown-models/server.log').open('w') as log:
        server = serve(env, env['BASE_URL'], log)
        try:
            for brief in briefs:
                print(f"RUN {brief['id']} ({model['name']})", flush=True)
                measured.append(one(shop, brief, model, patience, driver))
        finally:
            stop(server)
    answered = {row['model'] for row in measured if row['model']}
    result = sealed.judged(seal_, briefs, measured, {**model, 'answered': sorted(answered)})
    result.update(finishedAt=now(), head=head())
    artifact_path(RESULT).write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
    return result


def shown(result):
    """The result for a reader of the terminal."""
    for row in result['results']:
        print(('PASS' if not row['wrong'] else 'FAIL'), row['id'], f"ended as {row['decision'] or 'unfinished'}", '; '.join(row['wrong']), flush=True)
    print(f"MODEL {result['model']['name']} answered as {result['model']['answered']}; briefs by {result['author']}{' (synthetic)' if result['synthetic'] else ''}")
    if result['everythingBuilt']:
        print('FAIL every need ended in build')
    print('ACCEPTANCE possible' if result['acceptance']['possible'] else 'NO ACCEPTANCE: ' + '; '.join(result['acceptance']['against']))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command')
    fixing = commands.add_parser('seal', help='Fix the briefs of a folder before a run')
    fixing.add_argument('folder')
    fixing.add_argument('--author', required=True)
    fixing.add_argument('--synthetic', action='store_true', help='The briefs only test the runner')
    commands.add_parser('record', help='Keep the last run as acceptance; a run that is none is refused')
    args = parser.parse_args()
    try:
        if args.command == 'seal':
            value = sealed.seal(args.folder, args.author, args.synthetic)
            print(f"SEALED {len(value['briefs'])} briefs by {value['author']}")
            return
        if args.command == 'record':
            print('RECORDED', sealed.recorded(json.loads(artifact_path(RESULT).read_text()), ACCEPTED))
            return
        folder, wanted = os.environ.get('UNKNOWN_MODEL_BRIEFS'), os.environ.get('UNKNOWN_MODEL')
        if not folder or not wanted:
            raise SystemExit('Set UNKNOWN_MODEL_BRIEFS to a folder of sealed briefs and UNKNOWN_MODEL to provider:model')
        choice = choice_of(wanted)
        sealed.opened(folder)
        gateway = Gateway('live', upstreams())
        base, env = server_env(choice, gateway)
        gateway.begin({'id': 'unknown-models'})
        try:
            result = run(folder, {'name': f"{choice['provider']}:{choice['model']}", **choice, 'real': True}, {**env, 'BASE_URL': base})
        finally:
            gateway.close()
    except sealed.Broken as error:
        raise SystemExit(str(error)) from None
    shown(result)
    if not result['passed']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
