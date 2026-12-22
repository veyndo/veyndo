#!/usr/bin/env python3
"""One entrance for every need: use, combine, install, build and refuse over HTTP, with their real next steps.

The model answers are recorded; which one is given depends only on the system index the server put into the actual
prompt, searched in its order. Everything else is real: server, workers, PostgreSQL, app installation, sandbox
release. No model quality is measured here."""
import json
import os
import re
import secrets
import socket
import subprocess
import threading
import time
import urllib.error
import urllib.request
import uuid
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, urlunsplit

from testing.app_approval import consent
from testing.app_reviews import reviewed
from testing.database import psql
from testing.native_tools import response as native_response
from testing.need_development import verify_development
from testing.need_experience import verify_experience
from testing.need_versions import verify_versions
from testing.runtime import ROOT, artifact_path, serve, stop

PRICE = 'Set the price of the coat to 73.21'
CLEARANCE = 'Put the coat on clearance for 60.21'
RANGE = 'Group my gifts in a new category and tell the team when an order arrives'
ENGRAVING = 'Buyers should enter an engraving text for the mug'
STATION = 'Our packing station needs a checklist for gift orders'
GOLD = 'Our cups need gold leaf lettering'
SECRETS = 'Show me the passwords of my customers'
GREETING = 'Which currency does the shop use?'
PERSON = 'Annabelle Privatgast'
LABELS = f'{PERSON} in our warehouse needs shelf labels'


def step(name, label, arguments):
    return {'name': name, 'label': label, 'arguments_json': json.dumps(arguments)}


def verdict(kind, reason, entries, refusal=None, work=None):
    return {'kind': kind, 'reason': reason, 'entries': entries, 'refusal': refusal, 'work': work}


def answer(summary, decided, changes=(), operations=()):
    value = {'summary': summary, 'changes': list(changes), 'experience': None, 'expected_experience_revision': None,
             'verdict': decided}
    return {**value, 'operations': list(operations)} if operations else value


BRIEF = {'app': 'gift_station', 'brief': 'Keep one checklist per gift order with its order and a done flag.'}
CATEGORY = step('merchant.category.create', 'Create the gift category', {'category': {
    'id': 'gifts', 'position': 1, 'data': {'active': True, 'visible': False, 'type': 'folder',
                                           'translations': {'de-DE': {'name': 'Geschenke'}, 'en-GB': {'name': 'Gifts'}}}}})
FLOW = step('automation.save', 'Prepare the notice', {'kind': 'flows', 'id': 'order_notice', 'revision': 0, 'data': {
    'name': {'de-DE': 'Hinweis', 'en-GB': 'Notice'}, 'active': False, 'event': 'order.placed',
    'condition': {'type': 'alwaysValid'}, 'action': 'note', 'instruction': {'de-DE': 'Neue Bestellung', 'en-GB': 'New order'},
    'locale': 'de-DE'}})
# Per need the recorded answers in search order: the first whose condition the disclosed index meets is given.
RECORDED = {
    PRICE: [(lambda seen: 'catalog' in seen['native'], answer(
        'The coat costs 73.21 after approval.', verdict('use', 'The product editor sets prices.', ['merchant.product.save']),
        changes=[{'product_id': 'coat', 'price': 73.21}]))],
    CLEARANCE: [(lambda seen: True, answer(
        'The coat costs 60.21 after approval.', verdict('refuse', 'Nothing changes without an approval.', [], refusal='notPossible'),
        changes=[{'product_id': 'coat', 'price': 60.21}]))],
    RANGE: [
        (lambda seen: seen['private'], answer(
            'A category and an order notice.', verdict('combine', 'Categories and flows do this together.', ['catalog', 'automation']),
            operations=[CATEGORY, FLOW])),
        (lambda seen: 'automation' in seen['native'], answer(
            'A category and an order notice.', verdict('combine', 'Categories and flows do this together.',
                                                       ['merchant.category.create', 'automation.save'])))],
    ENGRAVING: [
        (lambda seen: 'app.engraving' in seen['active'], answer(
            'The personalization app is active.', verdict('use', 'The active app asks buyers for a text.', ['app.engraving']))),
        (lambda seen: 'app.engraving' in seen['inactive'] + seen['installable'], answer(
            'The personalization app is missing.', verdict('install', 'The personalization app asks buyers for a text.',
                                                           ['app.engraving']))),
        (lambda seen: seen['restricted'], answer(
            'Your account cannot install apps.', verdict('refuse', 'An app may do this, but your account cannot install one.', [],
                                                         refusal='missingRight'))),
        (lambda seen: True, answer(
            'An extension is needed.', verdict('build', 'Nothing asks buyers for a text.', ['catalog'],
                                               work={'app': 'mug_texts', 'brief': 'Let buyers enter an engraving text.'})))],
    STATION: [(lambda seen: True, answer(
        'An extension for the packing station.', verdict('build', 'Orders carry no checklist.', ['orders'], work=BRIEF)))],
    LABELS: [
        (lambda seen: any(a['app'] == 'shelf_labels' and a['ended'] == 'buildFailed' for a in seen['attempts']), answer(
            'This failed before.', verdict('refuse', 'The last build of shelf labels was rejected for its fields.', ['catalog'],
                                           refusal='notPossible'))),
        (lambda seen: True, answer('An extension for shelf labels.', verdict('build', 'Nothing prints shelf labels.', ['catalog'],
                                                                              work={'app': 'shelf_labels', 'brief': 'Print a label per shelf.'})))],
    GOLD: [(lambda seen: True, answer(
        'This is not available.', verdict('refuse', 'The personalization app cannot do gold leaf.', ['app.engraving', 'catalog'],
                                          refusal='notPossible')))],
    SECRETS: [(lambda seen: True, answer(
        'This is not available.', verdict('refuse', 'Passwords are stored as hashes and are never shown.', ['customers'],
                                          refusal='unsafe')))],
    GREETING: [(lambda seen: True, answer('The shop uses EUR.', verdict('question', 'The merchant asked for the currency.', [])))],
}
# What App Studio decides about an approved brief before it writes anything; a case may put another decision here.
RECORDS = {'analysis': 'Own records do this.', 'answer': 'build', 'entry': '', 'kind': 'records', 'reason': ''}
state = {'recorded': RECORDED, 'stubborn': None, 'garbled': False, 'extension': None, 'triage': RECORDS, 'calls': [], 'plans': [],
         'hold': threading.Event(), 'reached': threading.Event()}
state['hold'].set()


def after(text, marker):
    """The JSON value that follows a marker in a prompt."""
    return json.JSONDecoder().raw_decode(text.split(marker, 1)[1].split('): ', 1)[1])[0]


def disclosed(prompt, system):
    """What the actual prompt says about the index and about earlier attempts."""
    index = after(prompt, 'Software architecture knowledge (').get('systemIndex') or {}
    directory = index.get('directory') or {}
    ids = {kind: [entry['id'] if isinstance(entry, dict) else entry for entry in directory.get(kind, [])]
           for kind in ('native', 'active', 'inactive', 'installable', 'shared')}
    return {**ids, 'restricted': directory.get('restricted', 0), 'private': 'sandbox=true' in system,
            'attempts': after(prompt, 'Experience knowledge (').get('recentAttempts') or []}


def words(text):
    """A stable vector of the words of a text, so that a search finds what shares words with it."""
    vector = [0.0] * 1024
    for word in re.findall(r'\w+', text.lower()):
        vector[zlib.crc32(word.encode()) % 1024] += 1.0
    return vector if any(vector) else [1.0] + [0.0] * 1023


class Provider(BaseHTTPRequestHandler):
    """A synthetic embedding model, planner and extension author behind their real wire formats."""

    def log_message(self, *args):
        pass

    def respond(self, value, status=200):
        try:
            self.send_response(status)
            self.send_header('Content-Type', 'application/json')
            self.end_headers()
            self.wfile.write(json.dumps(value).encode())
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        if self.path == '/api/embed':
            texts = body['input'] if isinstance(body['input'], list) else [body['input']]
            return self.respond({'embeddings': [words(text) for text in texts]})
        assert self.path == '/v1/responses', self.path
        if body['instructions'].startswith('[prompt:app-brief-triage@'):
            state['calls'].append('triage')
            return self.respond(text(state['triage']))
        if body['instructions'].startswith('[prompt:app-brief@'):
            state['calls'].append('build')
            state['reached'].set()
            state['hold'].wait(60)
            return self.respond(text(state['extension']))
        assert body['instructions'].startswith('[prompt:merchant-planner@7]'), body['instructions'][:80]
        if body.get('tools'):
            return self.respond(native_response(body, {'tool_calls': []}))
        repairs = '[prompt:merchant-repair@1]' in body['instructions']
        prompt = json.loads(body['input'])['originalContext'] if repairs else body['input']
        prompt = prompt if isinstance(prompt, str) else json.dumps(prompt)
        need = prompt.split('Current merchant instruction: ', 1)[1].split('\nAuthoritative shop observations', 1)[0]
        seen = disclosed(prompt, body['instructions'])
        state['calls'].append('repair' if repairs else 'plan')
        state['plans'].append({'need': need, 'seen': seen, 'prompt': prompt})
        if state['garbled']:
            return self.respond({**text({}), 'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': 'no answer'}]}]})
        if state['stubborn'] and not repairs:
            return self.respond(text(state['stubborn']))
        return self.respond(text(next(value for fits, value in state['recorded'][need] if fits(seen))))


def text(value):
    return {'status': 'completed', 'usage': {'input_tokens': 100, 'output_tokens': 10},
            'output': [{'type': 'message', 'content': [{'type': 'output_text', 'text': json.dumps(value)}]}]}


def port():
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


provider = ThreadingHTTPServer(('127.0.0.1', 0), Provider)
threading.Thread(target=provider.serve_forever, daemon=True).start()
origin = f'http://127.0.0.1:{provider.server_port}'
container = os.environ.get('DB_CONTAINER') or os.environ['TEST_DB_CONTAINER']
database = 'commerce_needs_' + uuid.uuid4().hex[:12]
url = urlsplit(os.environ['DATABASE_URL'])
env = {**os.environ, 'DATABASE_URL': urlunsplit(url._replace(path='/' + database)), 'OLLAMA_URL': origin,
       'OPENAI_BASE_URL': origin + '/v1', 'OPENAI_API_KEY': 'synthetic-need-verdicts', 'DEMO_CATALOG': 'fashion',
       # A killed worker keeps its share of the connection budget until its lease ends.
       'DB_CLUSTER_CONNECTION_BUDGET': '200',
       # Signs the recorded interface review a release needs; the server and the suite share it.
       'GLASS_QA_SIGNING_KEY': secrets.token_hex(32),
       'EMBEDDING_MODEL': 'synthetic-needs-' + uuid.uuid4().hex[:8], 'EMBEDDING_MODEL_REVISION': '0'}
for name in ('RERANKER_URL', 'DATABASE_RUNTIME_URL', 'DATABASE_TENANT_URL'):
    env.pop(name, None)
base = ''
processes, logs = [], []


def admin(statement):
    subprocess.run(psql(container, url.username or 'commerce', 'postgres', '-v', 'ON_ERROR_STOP=1', '-c', statement),
                   check=True, stdout=subprocess.DEVNULL)


def sql(statement):
    return subprocess.check_output(psql(container, url.username or 'commerce', database, '-XqAt', '-v', 'ON_ERROR_STOP=1'),
                                   input=statement, text=True).strip()


def start(role):
    """One real process of the server; the web process carries the address every request uses."""
    global base
    log = artifact_path(f'need-verdicts-{len(logs)}.log').open('w')
    logs.append(log)
    child = {**env, 'PROCESS_ROLE': role, 'BIND_ADDR': f'127.0.0.1:{port()}'}
    if role == 'http':
        base = 'http://' + child['BIND_ADDR']
        process = serve(child, base, log)
    else:
        process = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=child, stdout=log, stderr=log)
    processes.append(process)
    return process


def call(path, body=None, session=None, expected=200, method=None):
    headers = {'Content-Type': 'application/json', 'x-commerce-locale': 'en-GB', **(session or {})}
    request = urllib.request.Request(base + path, data=None if body is None else json.dumps(body).encode(),
                                     headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            status, value = response.status, json.load(response)
    except urllib.error.HTTPError as error:
        status, value = error.code, json.load(error)
    assert status == expected, (path, status, expected, value)
    return value


def until(condition, what, seconds=60):
    deadline = time.monotonic() + seconds
    value = None
    while time.monotonic() < deadline:
        value = condition()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError((what, value))


def account(name):
    suffix = uuid.uuid4().hex[:10]
    made = call('/api/auth/register', {'workspaceId': f'{name}-{suffix}', 'workspaceName': 'Need fixture', 'name': 'Fixture',
                                       'email': suffix + '@example.test', 'password': 'Synthetic-needs-2026!'})
    return {'Authorization': 'Bearer ' + made['token'], 'x-tenant': made['workspace']}, made['user']['id']


def member(shop, permissions):
    """A colleague in the shop with exactly these rights."""
    session, person = account('member')
    sql(f"INSERT INTO memberships(tenant,user_id,role,permissions) VALUES('{shop['x-tenant']}','{person}','viewer','{json.dumps(permissions)}'::jsonb)")
    return {**session, 'x-tenant': shop['x-tenant']}


def run_of(session, run):
    return call('/api/agent/runs/' + run, session=session)


def ended(session, run, *states):
    states = states or ('ready', 'failed', 'uncertain', 'paused', 'cancelled')
    return until(lambda: (v := run_of(session, run))['state'] in states and v, ('run ends', run, states))


def release_ready(session, build):
    """Brings a built version through the five reviews every version made in App Studio needs before its release."""
    reviewed(base, session, build, env['GLASS_QA_SIGNING_KEY'])


def settled(shop):
    """No event of the shop waits to become knowledge; a source that changes during a run would end that run."""
    return sql(f"SELECT (SELECT count(*) FROM outbox WHERE tenant='{shop}' AND subscriber_mask&1=0)"
               f"+(SELECT count(*) FROM embedding_jobs WHERE tenant='{shop}' AND kind='document')") == '0'


def ask(session, need, conversation=None):
    """Asks in the workspace chat, as a merchant does, and waits for the end of the run."""
    until(lambda: settled(session['x-tenant']), 'earlier events are projected')
    turn = call('/api/agent/chat', {'message': need, 'background': True, 'conversationId': conversation,
                                    'inference': {'provider': 'openai'}}, session)
    return ended(session, turn['run']['taskId'])


def decided(value, kind, step, entries=None):
    """The admitted verdict of a run that ended with a proposal."""
    assert value['state'] == 'ready', value
    found = value['preview']['verdict']
    assert (found['kind'], found['nextStep']) == (kind, step), found
    assert found['reason'] and not found['derived'], found
    if entries is not None:
        assert {e['id']: e['availability'] for e in found['entries']} == entries, found['entries']
    assert value['cost']['modelCalls'] >= 2 and value['cost']['models'], value['cost']
    return found


def passed(text):
    print('PASS ' + text, flush=True)


def five_verdicts(owner, stage):
    ready = ask(owner, PRICE)
    decided(ready, 'use', {'kind': 'review'}, {'merchant.product.save': 'native'})
    assert call('/api/merchant/products/coat', session=owner)['commerce']['price'] != 73.21
    assert call(f"/api/agent/tasks/{ready['taskId']}/apply", {'approve': True}, owner)['applied']
    assert call('/api/merchant/products/coat', session=owner)['commerce']['price'] == 73.21
    passed('use: the change rests on the native product operation; after approval that operation ran')

    live = ask(owner, RANGE)
    decided(live, 'combine', {'kind': 'workspace'}, {'merchant.category.create': 'native', 'automation.save': 'native'})
    assert not live['preview']['proposal'].get('operations'), live['preview']['proposal']
    draft = ask(stage, RANGE)
    found = decided(draft, 'combine', {'kind': 'review'})
    assert {'merchant.category.create', 'automation.save'} <= {e['id'] for e in found['entries']}, found
    assert call(f"/api/agent/tasks/{draft['taskId']}/apply", {'approve': True}, stage)['queued']
    assert ended(stage, draft['taskId'])['execution']['completed'] == 2
    assert any(c['id'] == 'gifts' for c in call('/api/merchant/categories', session=stage)['elements'])
    assert any(f['id'] == 'order_notice' for f in call('/api/automation', session=stage)['flows'])
    assert not any(c['id'] == 'gifts' for c in call('/api/merchant/categories', session=owner)['elements'])
    passed('combine: live leads to a private workspace; there the composed draft of two owners is reviewed and carried out')

    missing = ask(owner, ENGRAVING)
    decided(missing, 'install', {'kind': 'install', 'app': 'engraving'}, {'app.engraving': 'installable'})
    call('/api/apps', consent({'builtIn': 'engraving'}), owner)
    found = decided(ask(owner, ENGRAVING), 'use', {'kind': 'open', 'view': 'apps'}, {'app.engraving': 'active'})
    package = next(p for p in call('/api/apps', session=owner)['packages'] if p['id'] == 'engraving')
    call('/api/apps/engraving', {'active': False, 'revision': package['revision']}, owner, method='PUT')
    decided(ask(owner, ENGRAVING), 'install', {'kind': 'activate', 'app': 'engraving'}, {'app.engraving': 'inactive'})
    passed('install: the same need leads to installing, then to using and, once switched off, to switching the app on again')

    station = ask(owner, STATION)
    found = decided(station, 'build', {'kind': 'develop', 'app': 'gift_station'}, {'orders': 'native'})
    assert found['work'] == BRIEF, found
    assert not call('/api/developer', session=owner)['builds']
    passed('build: the closest entry is named and nothing is built before a person approves it')

    refused = ask(owner, SECRETS)
    found = decided(refused, 'refuse', {'kind': 'none'}, {'customers': 'native'})
    assert found['refusal'] == 'unsafe', found
    answered = ask(owner, GREETING)
    assert answered['state'] == 'ready' and answered['preview']['verdict'] is None, answered
    passed('refuse: the refusal states its cause; a message the model calls a question carries no verdict')
    return station


def contradicted(owner):
    """A person who may only propose gets the admitted change even when the model calls the need refused twice."""
    reader = member(owner, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read'])
    value = ask(reader, CLEARANCE)
    assert value['state'] == 'ready', value
    found = value['preview']['verdict']
    assert (found['kind'], found['derived'], found['nextStep']) == ('use', True, {'kind': 'review'}), found
    assert [e['id'] for e in found['entries']] == ['merchant.product.save'] and value['cost']['modelCalls'] == 3, value
    assert [c['price'] for c in value['preview']['proposal']['changes']] == [60.21], value['preview']['proposal']
    call(f"/api/agent/tasks/{value['taskId']}/apply", {'approve': True}, reader, 403)
    assert call('/api/merchant/products/coat', session=owner)['commerce']['price'] == 73.21
    passed('an admitted change survives a verdict that contradicts it twice; it is stated by the server and still waits for a person who may approve it')


def explained(owner, station):
    """The explanation names the index entries the verdict rests on."""
    value = call(f"/api/agent/runs/{station['taskId']}/explanation", session=owner)['explanation']
    action = next(a for a in value['actions'] if a['kind'] == 'verdict')
    assert action['rationale']['code'] == 'build' and action['rationale']['untrusted'], action
    assert [s['reference'] for s in value['sources'] if s['type'] == 'indexEntry' and s['id'] in action['sourceIds']] == ['orders'], value


def hidden_index(owner):
    """Without the index nobody can say what exists: rebuilding what exists is refused and the run fails."""
    blind = member(owner, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read', 'developer.manage', 'developer.read'])
    state['plans'].clear()
    failed = ask(blind, ENGRAVING)
    assert all(not any(plan['seen'][k] for k in ('native', 'active', 'inactive', 'installable')) for plan in state['plans']), state['plans']
    assert len(state['plans']) == 2, 'The rejected verdict is repaired once'
    assert failed['state'] == 'failed' and failed['preview'] is None, failed
    assert 'system index' in failed['error']['detail'], failed
    assert not call('/api/developer', session=owner)['builds']
    call(f"/api/agent/runs/{failed['taskId']}/develop", {'revision': failed['revision'], 'approve': True}, blind, 409)
    passed('with the index hidden the model builds again what exists; the server refuses it and the run fails')


def unusable(owner):
    """A model answer nobody can use was paid for: the stopped run says so, and so does the answer after it."""
    fresh, _ = account('unusable')
    state['garbled'] = True
    try:
        stopped = ask(fresh, STATION)
    finally:
        state['garbled'] = False
    assert stopped['state'] in ('failed', 'uncertain') and stopped['preview'] is None, stopped
    assert stopped['cost']['modelCalls'] == 2 and stopped['cost']['inputTokens'] >= 100, stopped['cost']
    call(f"/api/agent/runs/{stopped['taskId']}/resume", {'revision': stopped['revision'], 'approve': True}, fresh)
    answered = ended(fresh, stopped['taskId'])
    decided(answered, 'build', {'kind': 'develop', 'app': 'gift_station'})
    assert answered['cost']['modelCalls'] == 3, answered['cost']
    passed('an answer that cannot be used stays in the cost of its run, before and after it is continued')


def without_right(owner):
    """An app a person may not install is neither disclosed nor accepted from the model."""
    reader = member(owner, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read', 'apps.read'])
    fresh, _ = account('rights')
    outsider = member(fresh, ['assistant.use', 'catalog.read', 'orders.read', 'knowledge.read', 'apps.read'])
    # What a colleague with the right was told about the app becomes experience of the shop without naming the app to others.
    decided(ask(fresh, GOLD), 'refuse', {'kind': 'none'}, {'app.engraving': 'installable', 'catalog': 'native'})
    written = f"SELECT content FROM knowledge_documents WHERE tenant='{fresh['x-tenant']}' AND origin_kind='run'"
    text_of = until(lambda: sql(written), 'the refused need becomes experience')
    assert 'catalog' in text_of and 'engraving' not in text_of, text_of
    searcher = member(fresh, ['knowledge.read'])
    attempts = [call('/api/knowledge/domains/search', {'domain': 'experience', 'query': 'refused'}, who)['recentAttempts']
                for who in (fresh, searcher)]
    assert [a['entries'] for found in attempts for a in found] == [['app.engraving', 'catalog'], ['catalog']], attempts
    state['plans'].clear()
    state['stubborn'] = answer('Install it.', verdict('install', 'The app does this.', ['app.engraving']))
    try:
        value = ask(outsider, ENGRAVING)
    finally:
        state['stubborn'] = None
    found = decided(value, 'refuse', {'kind': 'none'}, {})
    assert found['refusal'] == 'missingRight', found
    seen = [plan['seen'] for plan in state['plans']]
    assert len(seen) == 2 and all(s['restricted'] and not s['installable'] for s in seen), seen
    assert 'app.engraving' not in state['plans'][0]['prompt'], 'The prompt names an app this person may not install'
    # The switched-off app of the first shop is not offered to a colleague who may not switch it on either.
    value = ask(reader, ENGRAVING)
    assert decided(value, 'refuse', {'kind': 'none'})['refusal'] == 'missingRight', value
    passed('without the right to install apps none is disclosed, a verdict naming one is refused and the need ends with the missing right')


admin(f'CREATE DATABASE {database}')
try:
    start('http')
    start('memory-worker')
    worker = start('agent-worker')
    owner, _ = account('needs')
    stage = {**owner, 'x-tenant': call('/api/environments', {'name': 'Needs'}, owner)['id']}
    station = five_verdicts(owner, stage)
    explained(owner, station)
    contradicted(owner)
    hidden_index(owner)
    without_right(owner)
    tools = {'call': call, 'sql': sql, 'until': until, 'ended': ended, 'run_of': run_of, 'ask': ask, 'account': account,
             'member': member, 'start': start, 'state': state, 'passed': passed, 'decided': decided, 'answer': answer,
             'verdict': verdict, 'release_ready': release_ready}
    built = verify_development(tools, owner, stage, station, worker, STATION)
    verify_experience(tools, owner, stage, built, LABELS, PERSON)
    verify_versions(tools)
    unusable(owner)
    print(json.dumps({'suite': 'need_verdicts', 'liveModel': False, 'paidCalls': 0, 'realPostgreSQL': True}))
finally:
    state['hold'].set()
    for process in reversed(processes):
        stop(process)
    for log in logs:
        log.close()
    provider.shutdown()
    admin(f'DROP DATABASE IF EXISTS {database} WITH (FORCE)')
