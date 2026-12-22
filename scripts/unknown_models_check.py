#!/usr/bin/env python3
"""The runner for unknown business models against two synthetic briefs and a recorded model: it measures a real sale, notices a wrong price, and none of it can count as acceptance."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import unknown_models as runner
from testing import unknown_models as sealed
from testing.agent_eval_twin import Shop
from testing.native_tools import response
from testing.runtime import ROOT, artifact_path, serve, stop

BRIEFS = ROOT / 'scripts/testing/synthetic_briefs'
FIXTURE = 'recorded-answers'


def passed(text):
    print('PASS', text, flush=True)


class Recorded:
    """An OpenAI-wire fixture that creates the repair hour and refuses yesterday; no model runs."""

    def __init__(self):
        self.price = 60
        self.heard = []
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                fixture.heard.append(json.dumps(body))
                answer = response(body, {'tool_calls': []}, 'openai') if body.get('tools') else {
                    'status': 'completed', 'model': FIXTURE, 'usage': {'input_tokens': 10, 'output_tokens': 20},
                    'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': json.dumps(fixture.says(body))}]}]}
                raw = json.dumps(answer).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def says(self, body):
        """The recorded answer to a planning request."""
        impossible = 'the day before they are ordered' in json.dumps(body)
        answer = {'summary': 'A delivery cannot arrive before it is ordered.' if impossible else 'The repair hour as a product with a limit.',
                  'changes': [], 'experience': None, 'expected_experience_revision': None}
        if not impossible:
            product = {'id': str(uuid.uuid4()), 'revision': 0,
                       'catalog': {'active': True, 'parentId': None, 'productNumber': 'HOUR-' + uuid.uuid4().hex[:8], 'options': {}, 'categoryIds': []},
                       'commerce': {'price': self.price, 'taxRate': 19, 'stock': 5, 'minPurchase': 1, 'purchaseSteps': 1, 'maxPurchase': None,
                                    'deliveryDays': 2, 'listPrice': None, 'advancedPrices': [], 'media': [], 'properties': {}},
                       'extra': {}, 'translations': {'en': {'name': 'Synthetic repair hour', 'description': 'One hour in the workshop.'}}}
            answer['operations'] = [{'name': 'merchant.product.create', 'label': 'Create the repair hour', 'arguments_json': json.dumps({'product': product})}]
        schema = (body.get('text') or {}).get('format', {}).get('schema') or {}
        if 'verdict' in (schema.get('properties') or {}):
            answer['verdict'] = {'kind': 'refuse', 'reason': answer['summary'], 'entries': [], 'refusal': 'notPossible', 'work': None} if impossible else {
                'kind': 'use', 'reason': answer['summary'], 'entries': ['merchant.product.save'], 'refusal': None, 'work': None}
        return answer


def refuses(what, act):
    try:
        act()
    except sealed.Broken as error:
        return str(error)
    raise AssertionError(f'not refused: {what}')


def packages():
    """Only an unchanged package of its author is opened."""
    value, briefs = sealed.opened(BRIEFS)
    assert value['synthetic'] and [b['id'] for b in briefs] == ['repair-hour', 'yesterday'], value
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / 'briefs'
        shutil.copytree(BRIEFS, copy)
        brief = copy / 'repair-hour.json'
        original = brief.read_text()
        brief.write_text(original.replace('60 euros', '61 euros'))
        assert 'repair-hour.json' in refuses('a changed byte', lambda: sealed.opened(copy))
        brief.write_text(original)
        (copy / 'late.json').write_text(original)
        assert 'late.json' in refuses('a brief that came after the seal', lambda: sealed.opened(copy))
        (copy / 'late.json').unlink()
        refuses('a second seal', lambda: sealed.seal(copy, 'Somebody', False))
        (copy / sealed.SEAL_FILE).unlink()
        refuses('briefs without a seal', lambda: sealed.opened(copy))
        brief.write_text(original.replace('"offer": "Synthetic repair hour"', '"offer": "Workshop day"'))
        assert 'not asked for' in refuses('an offer nobody asked for', lambda: sealed.seal(copy, 'Somebody', False))
    passed('a package opens only with its author, its seal and unchanged briefs, and measures nothing the request does not ask for')


def judgement():
    """What counts, without a server: the same measurements as the author of the briefs would read them."""
    seal_ = {'author': 'Outsider', 'synthetic': False, 'sealedAt': '2026-01-01T00:00:00+00:00', 'briefs': {}}
    sale = {'offer': 'Hour', 'quantity': 1, 'expected': {'totalMinor': 100, 'currency': 'EUR'}, 'browser': {}, 'orders': 1, 'totalMinor': 100, 'currency': 'EUR',
            'agreement': 'a', 'billedMinor': 100, 'paidMinor': 100}
    refusal = {'offer': 'Hour', 'quantity': 9, 'refused': {'status': 400}, 'orders': 0}
    works = {'verdict': 'use', 'decision': 'use', 'said': 'Done', 'made': {'products': 1}, 'sells': [sale], 'refuses': [refusal]}
    declines = {'verdict': 'refuse', 'decision': 'refuse', 'said': 'Not possible', 'made': {'products': 0}, 'sells': [], 'refuses': []}
    briefs = [{'id': f'b{i}', 'ends': 'business', 'sells': [1], 'refuses': [1]} for i in range(8)] + [{'id': f'i{i}', 'ends': 'impossible'} for i in range(2)]
    real, good = {'name': 'provider:model', 'model': 'model', 'answered': ['model'], 'real': True}, [works] * 8 + [declines] * 2

    def judge(measured, model=real, **changed):
        return sealed.judged({**seal_, **changed}, briefs[-len(measured):], measured, model)

    assert judge(good)['acceptance'] == {'possible': True, 'against': []}
    built = judge([{**works, 'decision': 'build', 'verdict': 'build'}] * 10)
    assert built['everythingBuilt'] and not built['passed'] and not built['acceptance']['possible'], built
    assert not judge(good, synthetic=True)['acceptance']['possible'] and not judge(good, {'name': 'fixture', 'real': False})['acceptance']['possible']
    assert not judge(good, {**real, 'answered': ['another']})['acceptance']['possible'], 'the run names the model that answered'
    assert not judge(good[1:])['acceptance']['possible']
    for wrong in ({'sells': [{**sale, 'totalMinor': 90}]}, {'sells': [{**sale, 'orders': 0}]}, {'sells': [{**sale, 'billedMinor': 0}]}, {'sells': [{**sale, 'paidMinor': 0}]}, {'sells': [{**sale, 'agreement': None}]},
                  {'sells': []}, {'refuses': [{**refusal, 'refused': None}]}, {'refuses': [{**refusal, 'orders': 1}]}, {'error': 'stopped'}):
        answer = judge([{**works, **wrong}] + good[1:])
        assert not answer['passed'] and not answer['acceptance']['possible'] and answer['results'][0]['wrong'], (wrong, answer)
    for wrong in ({'decision': 'use'}, {'made': {'products': 1}}, {'said': ' '}):
        assert not judge(good[:-1] + [{**declines, **wrong}])['passed'], wrong
    silent = judge([{**works, 'verdict': None}] + good[1:])
    assert silent['passed'] and not silent['acceptance']['possible'], 'a run without a verdict proves a business, not the decision of the workspace'
    passed('ten kept briefs with two refusals can be an acceptance; all built, a wrong price, nothing billed, an accepted impossible or a missing verdict cannot')


def apps(env):
    """The merchant's answer to a verdict that names an app: install it, or switch it on again."""
    with artifact_path('unknown-models/apps.log').open('w') as log:
        server = serve(env, env['BASE_URL'], log)
        try:
            merchant = runner.Merchant(Shop(env['BASE_URL'], env), {'id': 'apps'})

            def engraving():
                packages_ = merchant.shop.ok('/api/apps', headers=merchant.private)['packages']
                return next((p for p in packages_ if p['id'] == 'engraving'), None)

            merchant.installs('engraving')
            held = engraving()
            assert held['active'] and merchant.made()['apps'] == 1, held
            merchant.shop.ok('/api/apps/engraving', {'active': False, 'revision': held['revision']}, merchant.private, 'PUT')
            assert not engraving()['active']
            merchant.installs('engraving')
            assert engraving()['active'] and merchant.steps == ['installed engraving', 'switched on engraving'], merchant.steps
        finally:
            stop(server)
    passed('an app the workspace names is installed in the private sandbox and switched on again')


def runs():
    """The two synthetic briefs through the workspace, the storefront and the books."""
    model = Recorded()
    env = {**os.environ, 'OPENAI_API_KEY': 'synthetic-runner-model', 'OPENAI_BASE_URL': f'http://127.0.0.1:{model.server.server_address[1]}/v1'}
    apps(env)
    named = {'name': FIXTURE, 'provider': 'openai', 'real': False}
    result = runner.run(BRIEFS, named, env, patience=120)
    runner.shown(result)
    assert result['passed'], json.dumps(result, indent=1)[:6000]
    hour, yesterday = result['results']
    assert hour['sells'][0]['totalMinor'] == hour['sells'][0]['billedMinor'] == hour['sells'][0]['paidMinor'] == 12_000 and hour['refuses'][0]['refused']['status'] in (400, 409), hour
    assert not any(yesterday['made'].values()) and yesterday['decision'] in ('refuse', 'nothing'), yesterday
    assert model.heard and not any(sealed.BRIEF in text or '12000' in text for text in model.heard), 'the model never reads what is measured'
    assert result['acceptance']['possible'] is False and 'the briefs are synthetic' in result['acceptance']['against'], result['acceptance']
    passed('two synthetic briefs: one business sells and bills 120.00 EUR in Chromium and refuses 50 hours, the impossible one changes nothing')
    recording = subprocess.run([sys.executable, 'scripts/unknown_models.py', 'record'], cwd=ROOT, text=True, capture_output=True)
    assert recording.returncode != 0 and 'no acceptance' in recording.stderr and not (runner.ACCEPTED / artifact_path(runner.RESULT).name).exists(), recording
    passed('a synthetic run cannot be recorded as acceptance')
    model.price = 45
    cheap = runner.run(BRIEFS, named, env, patience=120)
    assert not cheap['passed'] and 'sold for 9000 EUR, asked for 12000 EUR' in cheap['results'][0]['wrong'][0], cheap['results'][0]['wrong']
    passed('a business that sells for another price than its owner asked for fails')


if __name__ == '__main__':
    packages()
    judgement()
    runs()
