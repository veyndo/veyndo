"""Shops of one installation for the suites about shared capabilities: real processes, accounts and the requests of the
Studio. Nothing here decides anything for the server."""
import json
import os
import socket
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from urllib.parse import urlsplit, urlunsplit

from testing.app_reviews import reviewed
from testing.database import psql
from testing.runtime import ROOT, artifact_path, serve, stop

CARD = {'title': {'de-DE': 'Checkliste am Packtisch', 'en-GB': 'Checklist for the packing station'},
        'description': {'de-DE': 'Checkliste für Geschenkbestellungen'}, 'publisher': 'Werkstatt Nord', 'license': 'MIT'}
BASE = '/api/shared-capabilities'


def port():
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        return probe.getsockname()[1]


class Installation:
    """One server with its workers, its own database and nothing else in it."""

    def __init__(self, name, models, **settings):
        self.name = name
        self.container = os.environ.get('DB_CONTAINER') or os.environ['TEST_DB_CONTAINER']
        self.database = 'commerce_reuse_' + uuid.uuid4().hex[:12]
        url = urlsplit(os.environ['DATABASE_URL'])
        self.owner = url.username or 'commerce'
        self.key = uuid.uuid4().hex + uuid.uuid4().hex
        self.env = {**os.environ, 'DATABASE_URL': urlunsplit(url._replace(path='/' + self.database)),
                    'DEMO_CATALOG': 'fashion', 'DB_CLUSTER_CONNECTION_BUDGET': '200', 'GLASS_QA_SIGNING_KEY': self.key,
                    **models, **settings}
        for unused in ('RERANKER_URL', 'DATABASE_RUNTIME_URL', 'DATABASE_TENANT_URL'):
            self.env.pop(unused, None)
        self.base = ''
        # The model a request names, and how long an answer of it may take.
        self.inference, self.patience = {'provider': 'openai'}, 180
        self.processes, self.logs = [], []

    def __enter__(self):
        self.admin(f'CREATE DATABASE {self.database}')
        for role in ('http', 'memory-worker', 'agent-worker'):
            self.start(role)
        return self

    def __exit__(self, *failed):
        for process in reversed(self.processes):
            stop(process)
        for log in self.logs:
            log.close()
        self.admin(f'DROP DATABASE IF EXISTS {self.database} WITH (FORCE)')

    def start(self, role):
        log = artifact_path(f'{self.name}-{role}.log').open('w')
        self.logs.append(log)
        child = {**self.env, 'PROCESS_ROLE': role, 'BIND_ADDR': f'127.0.0.1:{port()}'}
        if role == 'http':
            self.base = 'http://' + child['BIND_ADDR']
            process = serve(child, self.base, log)
        else:
            process = subprocess.Popen([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env=child, stdout=log, stderr=log)
        self.processes.append(process)
        return process

    def admin(self, statement):
        subprocess.run(psql(self.container, self.owner, 'postgres', '-v', 'ON_ERROR_STOP=1', '-c', statement),
                       check=True, stdout=subprocess.DEVNULL)

    def sql(self, statement):
        return subprocess.check_output(psql(self.container, self.owner, self.database, '-XqAt', '-v', 'ON_ERROR_STOP=1'),
                                       input=statement, text=True).strip()

    def call(self, path, body=None, session=None, expected=200, method=None):
        headers = {'Content-Type': 'application/json', 'x-commerce-locale': 'en-GB', **(session or {})}
        request = urllib.request.Request(self.base + path, data=None if body is None else json.dumps(body).encode(),
                                         headers=headers, method=method)
        try:
            with urllib.request.urlopen(request, timeout=self.patience) as response:
                status, value = response.status, json.load(response)
        except urllib.error.HTTPError as error:
            text = error.read().decode()
            status, value = error.code, json.loads(text) if text.startswith('{') else {'text': text}
        assert status == expected, (path, status, expected, value)
        return value['errors'][0] if status >= 400 and 'errors' in value else value


def until(condition, what, seconds=60):
    deadline = time.monotonic() + seconds
    value = None
    while time.monotonic() < deadline:
        value = condition()
        if value:
            return value
        time.sleep(.1)
    raise AssertionError((what, value))


class Shop:
    """A person in a shop of their own, with one private environment."""

    def __init__(self, server, name, locale, person='Fixture'):
        self.server = server
        suffix = uuid.uuid4().hex[:10]
        self.password = 'Synthetic-reuse-2026!'
        self.email = suffix + '@example.test'
        made = server.call('/api/auth/register', {'workspaceId': f'{name}-{suffix}', 'workspaceName': name.title() + ' ' + suffix,
                                                  'name': person, 'email': self.email, 'password': self.password})
        self.id, self.person = made['workspace'], made['user']['id']
        self.session = {'Authorization': 'Bearer ' + made['token'], 'x-tenant': self.id, 'x-commerce-locale': locale}
        settings = self.call('/api/merchant/commerce')
        if settings['data']['mainLocale'] != locale:
            settings['data']['mainLocale'] = locale
            self.call('/api/merchant/commerce', settings, method='PUT')
        self.environment = self.call('/api/environments', {'name': 'Private'})['id']
        self.stage = {**self.session, 'x-tenant': self.environment}

    def call(self, path, body=None, expected=200, method=None, session=None):
        return self.server.call(path, body, session or self.session, expected, method)

    def member(self, permissions):
        """A colleague in this shop with exactly these rights."""
        suffix = uuid.uuid4().hex[:10]
        made = self.server.call('/api/auth/register', {
            'workspaceId': 'member-' + suffix, 'workspaceName': 'Colleague ' + suffix, 'name': 'Colleague',
            'email': suffix + '@example.test', 'password': self.password})
        self.server.sql(f"INSERT INTO memberships(tenant,user_id,role,permissions) VALUES('{self.id}','{made['user']['id']}',"
                        f"'viewer','{json.dumps(permissions)}'::jsonb)")
        return {**self.session, 'Authorization': 'Bearer ' + made['token']}

    def customer(self, name, email):
        """A buyer the shop knows by name."""
        return self.server.call('/store-api/account/register', {'email': email, 'name': name, 'password': self.password},
                                {'x-tenant': self.id})

    # What the planner answers.
    def ask(self, need):
        """Asks in the workspace chat and waits for the end of the run."""
        waiting = (f"SELECT (SELECT count(*) FROM outbox WHERE tenant='{self.id}' AND subscriber_mask&1=0)"
                   f"+(SELECT count(*) FROM embedding_jobs WHERE tenant='{self.id}' AND kind='document')")
        until(lambda: self.server.sql(waiting) == '0', 'earlier events are projected')
        turn = self.call('/api/agent/chat', {'message': need, 'background': True, 'conversationId': None,
                                             'inference': self.server.inference})
        return self.ended(turn['run']['taskId'])

    def ended(self, run):
        states = ('ready', 'failed', 'uncertain', 'paused', 'cancelled')
        return until(lambda: (v := self.call('/api/agent/runs/' + run))['state'] in states and v, ('run ends', run), self.server.patience)

    def develop(self, run):
        """Approves the work a verdict proposed and returns the build it made."""
        now = self.call('/api/agent/runs/' + run)
        self.call(f'/api/agent/runs/{run}/develop', {'revision': now['revision'], 'approve': True, 'environment': self.environment})
        done = self.ended(run)
        assert done['state'] == 'ready' and done['development']['outcome'] == 'build', done
        return self.build(done['development']['buildId'])

    # Versions of this shop.
    def build(self, id):
        return next(build for build in self.call('/api/developer')['builds'] if build['id'] == id)

    def imported(self, manifest, expected=200):
        """A version a person hands in."""
        return self.call('/api/developer/import', {'environment': self.environment, 'prompt': 'Our own work',
                                                   'summary': manifest['name'], 'manifest': manifest}, expected)

    def reviewed(self, build):
        return reviewed(self.server.base, self.session, build, self.server.key)

    def release(self, build):
        """Sandbox, then the live shop, as for any other version."""
        self.call(f"/api/developer/builds/{build['id']}/stage", {'approve': True, 'digest': build['digest']})
        changes = self.call(f'/api/environments/{self.environment}/diff')['changes']
        found = next(change for change in changes if change['key'] == 'app:' + build['app'])
        return self.call(f'/api/environments/{self.environment}/release',
                         {'approve': True, 'selections': [{'key': found['key'], 'digest': found['digest']}]})

    def flow(self, id, data, expected=200, session=None):
        """Saves a flow and returns its revision."""
        known = {f['id']: f['revision'] for f in self.call('/api/automation', session=session)['flows']}
        saved = self.call(f'/api/automation/flows/{id}', {'revision': known.get(id, 0), 'data': data}, expected, 'PUT', session)
        return str(saved.get('revision'))

    # Offers of this shop.
    def preview(self, kind, id, version, card=None, decisions=(), expected=200):
        return self.call(BASE + '/preview', {'kind': kind, 'id': id, 'version': version, 'card': card or CARD,
                                             'decisions': list(decisions)}, expected)

    def offer(self, kind, id, version, seen, card=None, decisions=(), expected=200, approve=True, session=None):
        return self.call(BASE, {'kind': kind, 'id': id, 'version': version, 'card': card or CARD, 'decisions': list(decisions),
                                'offerDigest': seen, 'approve': approve}, expected, session=session)

    def share(self, kind, id, version, card=None, inputs=None):
        """Looks at every field, decides each open one and offers the version."""
        decisions = decided(self.preview(kind, id, version, card)['offer'], inputs)
        seen = self.preview(kind, id, version, card, decisions)
        assert seen['offer']['open'] == 0 and seen['reviews']['releasable'], seen
        made = self.offer(kind, id, version, seen['offer']['offerDigest'], card, decisions)
        return {**made, 'preview': seen['offer'], 'decisions': decisions}

    # What other shops offer.
    def found(self, need, session=None):
        """The complete answer of the system index to a need."""
        return self.call('/api/apps/system-index?' + urllib.parse.urlencode({'need': need}), session=session)

    def take(self, id, digest, inputs=None, expected=200, session=None, environment=None):
        return self.call(f'{BASE}/{id}/take', {'environment': environment or self.environment, 'digest': digest,
                                               'inputs': inputs or {}}, expected, session=session)


def decided(offer, inputs=None):
    """Lets every value leave that may, and turns the others into the inputs named here by the kind of value."""
    names = inputs or {}
    found = []
    for finding in offer['findings']:
        if finding.get('choice'):
            continue
        name = names.get(finding.get('input'))
        choice = {'as': 'input', 'name': name} if name else {'as': 'release'}
        found.append({'pointer': finding['pointer'], 'reason': finding['reason'], 'choice': choice})
    return found


def held(offer):
    """What holds an offer back, as place and reason."""
    return {(finding['pointer'], finding['reason']) for finding in offer['findings'] if not finding.get('choice')}
