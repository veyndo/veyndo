"""Neutral contract-fixture risk provider for the fraud and risk layer: a local private service that answers the
documented `POST /v1/risk/assess` operations (`assess`, `feedback`, `claim`) of docs/risk.md.

It never calls a fraud provider. Tests steer the next verdict through `RiskFixture.verdict` and read every request
from `RiskFixture.calls`. `RiskFixture.malformed` answers with a score Core must refuse."""
import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

IDENTITY = ['apiVersion', 'provider', 'tenant', 'assessmentId']


class RiskFixture:
    """One running risk provider with its credential, recorded calls and steerable verdict."""

    def __init__(self, secret):
        self.secret = secret
        self.calls = []
        self.verdict = {'decision': 'approve', 'score': 5}
        self.malformed = False
        fixture = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_POST(self):
                assert self.headers['Authorization'] == 'Bearer ' + fixture.secret
                body = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                assert self.headers['x-tenant'] == body['tenant']
                assert self.path == '/v1/risk/assess', self.path
                fixture.calls.append(body)
                answer = fixture.answer(body)
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(json.dumps(answer).encode())

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    @property
    def url(self):
        return f'http://127.0.0.1:{self.server.server_address[1]}'

    def stop(self):
        self.server.shutdown()

    def answer(self, b):
        v = {k: b[k] for k in IDENTITY}
        op = b['operation']
        if op == 'assess':
            if self.malformed:
                return {**v, 'score': 500}
            verdict = dict(self.verdict)
            guarantee = verdict.pop('guarantee', False)
            v.update(verdict, reasons=verdict.get('reasons', ['fixture_checked']), reference='case-' + b['assessmentId'])
            if guarantee:
                v['guarantee'] = {'guaranteed': True, 'amountMinor': b['amountMinor'], 'currency': b['currency'], 'reference': 'g-' + b['assessmentId']}
        elif op == 'feedback':
            v['accepted'] = True
        elif op == 'claim':
            v['claim'] = {'id': 'claim-' + b['assessmentId'], 'status': 'submitted', 'amountMinor': b['input']['dispute']['amountMinor']}
        return v

    def of(self, assessment, op='assess'):
        """The requests of one operation for one assessment."""
        return [c for c in self.calls if c['assessmentId'] == assessment and c['operation'] == op]
