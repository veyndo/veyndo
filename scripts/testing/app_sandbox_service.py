"""A service app with two loopback endpoints: a private stage reaches only the operator's sandbox service, a released app only the live one."""
import copy
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from .app_approval import digest
from .app_reviews import held_by, reviewed

APP = 'example_sandboxed'


class Endpoint:
    """One loopback service that records what reached it and refuses a foreign credential."""

    def __init__(self, name):
        self.name, self.token, self.seen = name, f'{name}-service-fixture', []
        endpoint = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                endpoint.seen.append({'path': self.path, 'authorization': self.headers['Authorization'], 'tenant': self.headers['x-tenant'], 'environment': self.headers['x-app-environment'], 'body': body})
                self.send_response(200 if self.headers['Authorization'] == 'Bearer ' + endpoint.token else 401)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps({'answeredBy': endpoint.name}).encode())

            def log_message(self, *_):
                pass

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_port}'


class SandboxService:
    """The fixture pair, the package versions and which endpoint the operator approved each one for."""

    def __init__(self, base_manifest):
        self.live, self.sandbox = Endpoint('live'), Endpoint('sandbox')
        self.versions = {}
        for version in ['0.1.0', '0.2.0', '0.3.0', '0.4.0']:
            m = copy.deepcopy(base_manifest)
            m['id'], m['version'] = APP, version
            m['settings'] = [{'key': 'api_token', 'label': {'en': 'Token', 'de': 'Token', 'fr': 'Jeton', 'es': 'Token'}, 'kind': 'secret', 'required': True}]
            # Its own data shape: an app that repeats another one of the shop would not pass its architecture review.
            m['entities'][0]['fields'].append({'name': 'account', 'kind': 'string', 'label': m['settings'][0]['label']})
            self.versions[version] = m

    def config(self):
        pins = {version: digest(m) for version, m in self.versions.items()}
        return {APP: {
            'url': self.live.url, 'token': self.live.token, 'approvedDigests': [pins['0.2.0'], pins['0.3.0']],
            'sandbox': {'url': self.sandbox.url, 'token': self.sandbox.token, 'approvedDigests': [pins['0.1.0'], pins['0.2.0']], 'settings': {'api_token': 'operator-test-account', 'undeclared': 'never sent'}},
        }}

    def close(self):
        self.live.server.shutdown()
        self.sandbox.server.shutdown()

    def verify(self, call, headers, stage, base):
        """Runs the whole life of the app: only for the sandbox, for both, for the live service only, for neither."""
        private = {**headers, 'x-tenant': stage}
        action = f'/api/apps/{APP}/actions/synchronize'

        built = []

        def build(version, expected=200):
            m = self.versions[version]
            saved = call('/api/developer/import', {'environment': stage, 'prompt': 'Sandbox fixture', 'summary': m['name'], 'manifest': m}, headers)
            call(f"/api/developer/builds/{saved['id']}/stage", {'approve': True, 'digest': saved['digest']}, headers, expected)
            listed = next(b for b in call('/api/developer', headers=headers)['builds'] if b['id'] == saved['id'])
            assert listed['service'] == saved['service'] and listed['service']['digest'] == digest(m), listed['service']
            built.append(saved)
            return {side: listed['service'][side]['approved'] for side in ['live', 'sandbox']}

        # Approved for the sandbox only: it runs in the stage and cannot become live.
        assert build('0.1.0') == {'live': False, 'sandbox': True}
        call(action, {'payload': 'not an object'}, private, 400)
        call(action, {'payload': {}, 'extra': True}, private, 400)
        assert not self.sandbox.seen, 'Input outside the declared schema must not reach the service'
        assert call(action, {'payload': {'order': 7}}, private) == {'answeredBy': 'sandbox'}
        assert self.sandbox.seen == [{'path': '/actions/synchronize', 'authorization': 'Bearer ' + self.sandbox.token, 'tenant': stage, 'environment': 'sandbox', 'body': {'payload': {'order': 7}, '_appSettings': {'api_token': 'operator-test-account'}}}], self.sandbox.seen
        egress = call(f'/api/apps/{APP}/sandbox', headers=private)['declared']['egress']
        assert egress == {'service': True, 'approved': True, 'origins': [self.sandbox.url]}, egress
        call('/api/apps', {'manifest': self.versions['0.1.0']}, headers, 403)
        change = next(c for c in call(f'/api/environments/{stage}/diff', headers=headers)['changes'] if c['key'] == 'app:' + APP)
        call(f'/api/environments/{stage}/release', {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}, headers, 400)
        assert held_by(base, headers, built[-1], 'security') == ['service_unapproved']
        assert not self.live.seen

        # Approved for both: the same package answers from the sandbox in the stage and from the live service after release.
        assert build('0.2.0') == {'live': True, 'sandbox': True}
        assert call(action, {'payload': {}}, private) == {'answeredBy': 'sandbox'}
        reviewed(base, headers, built[-1])
        change = next(c for c in call(f'/api/environments/{stage}/diff', headers=headers)['changes'] if c['key'] == 'app:' + APP)
        call(f'/api/environments/{stage}/release', {'approve': True, 'selections': [{'key': change['key'], 'digest': change['digest']}]}, headers)
        settings = f'/api/apps/{APP}/settings'
        call(settings, {'revision': 0, 'digest': call(settings, headers=headers)['digest'], 'approve': True, 'values': {'api_token': 'real-merchant-account'}}, headers, method='PUT')
        calls = len(self.sandbox.seen)
        assert call(action, {'payload': {'order': 8}}, headers) == {'answeredBy': 'live'}
        assert len(self.sandbox.seen) == calls and len(self.live.seen) == 1
        reached = self.live.seen[0]
        assert reached['authorization'] == 'Bearer ' + self.live.token and reached['environment'] is None and reached['tenant'] == headers['x-tenant'], reached
        assert reached['body'] == {'payload': {'order': 8}, '_appSettings': {'api_token': 'real-merchant-account'}}, reached
        # The merchant's account of the live shop never reaches the test service.
        assert call(action, {'payload': {}}, private) == {'answeredBy': 'sandbox'}
        assert 'real-merchant-account' not in json.dumps(self.sandbox.seen) and len(self.live.seen) == 1

        # Approved for the live service only: the stage installs it, its action is refused and nothing is sent.
        assert build('0.3.0') == {'live': True, 'sandbox': False}
        calls = len(self.sandbox.seen)
        call(action, {'payload': {}}, private, 403)
        # Approved for neither: not even the stage takes it.
        assert build('0.4.0', 403) == {'live': False, 'sandbox': False}
        assert len(self.sandbox.seen) == calls and len(self.live.seen) == 1
