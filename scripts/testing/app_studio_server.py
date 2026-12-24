"""An own shop server for App Studio suites: scratch database, the signed runner and a model that answers from a script or a recording."""
import json
import os
import secrets
import signal
import socket
import subprocess
import sys
import threading
import urllib.error
import urllib.request
import uuid
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .database import create_temp_db, drop_temp_db
from .runtime import ROOT, artifact_path, require_fresh_binary, serve, stop

MODEL = 'recorded-model'


class Model:
    """Answers chat requests in the order the suite wrote them down, and keeps what the server asked."""

    def __init__(self):
        self.answers, self.asked = [], []
        model = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_POST(self):
                request = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
                if self.path == '/api/embed':
                    out = {'embeddings': [[1.0] + [0.0] * 1023 for _ in request['input']]}
                else:
                    out = model.answer(request)
                raw = json.dumps(out).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.end_headers()
                self.wfile.write(raw)

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f'http://127.0.0.1:{self.server.server_port}'

    def answer(self, request):
        self.asked.append(request)
        assert self.answers, 'The server asked the model once more than the suite expects: ' + request['messages'][0]['content'][:200]
        return {'message': {'content': json.dumps(self.answers.pop(0))}, 'done_reason': 'stop'}

    def says(self, *answers):
        """The next answers of the model; everything written down before must have been used."""
        assert not self.answers, f'{len(self.answers)} answers were not asked for'
        self.answers = list(answers)


class Studio:
    """HTTP calls against the server of the suite."""

    def __init__(self, base):
        self.base = base

    def call(self, path, body=None, headers=None, expected=200, method=None, timeout=300):
        request = urllib.request.Request(self.base + path, data=None if body is None else json.dumps(body).encode(),
                                         headers={'Content-Type': 'application/json', **(headers or {})}, method=method)
        try:
            with urllib.request.urlopen(request, timeout=timeout) as response:
                status, value = response.status, json.load(response)
        except urllib.error.HTTPError as error:
            status, value = error.code, json.load(error)
        assert status == expected, (path, status, value)
        return value

    def owner(self, name):
        """A new shop with its owner's session and one private environment."""
        tag = f'{name}-{uuid.uuid4().hex[:8]}'
        account = {'workspaceId': tag, 'workspaceName': 'App Studio fixture', 'name': 'Fixture',
                   'email': f'{tag}@example.test', 'password': 'Synthetic-studio-2026!'}
        session = self.call('/api/auth/register', account)
        headers = {'x-tenant': session['workspace'], 'Authorization': 'Bearer ' + session['token']}
        stage = self.call('/api/environments', {'name': 'Fixture stage'}, headers)['id']
        return {**account, 'headers': headers, 'tenant': session['workspace'], 'stage': stage}


@contextmanager
def runner(base, tenant=None, **more):
    """The real runner, waiting for work; it needs the browser driver and Docker, or another builder named in `more`."""
    command = [sys.executable, str(ROOT / 'scripts/glass_qa_runner.py'), '--base', base, '--watch', '1']
    with artifact_path('app-studio-runner.log').open('a') as log:
        process = subprocess.Popen(command + (['--tenant', tenant] if tenant else []), cwd=ROOT, stdout=log, stderr=log,
                                   env={**os.environ, **more}, start_new_session=True)
        try:
            yield process
        finally:
            # The runner starts Node, which would outlive its parent. A suite may have stopped both already.
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
            process.wait(timeout=20)


@contextmanager
def studio(name, model_url, **more):
    """A server on an empty database; every shop it registers has the small demo catalogue."""
    require_fresh_binary()
    os.environ['GLASS_QA_SIGNING_KEY'] = secrets.token_hex(32)
    database, url, _, admin, tool = create_temp_db(os.environ['DATABASE_URL'], 'veyndo_' + name)
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
    base = f'http://127.0.0.1:{port}'
    env = {**os.environ, 'DATABASE_URL': url, 'BIND_ADDR': f'127.0.0.1:{port}', 'BASE_URL': base, 'PROCESS_ROLE': 'all',
           'OLLAMA_URL': model_url, 'INFERENCE_ALLOW_LOOPBACK': 'true', 'SEED_DEMO': 'true', 'DEMO_CATALOG': 'legacy-furniture', 'APP_SERVICES': '{}',
           'RATE_LIMITS': 'observe', 'DB_POOL_MAX': '8', 'DB_POOL_MIN': '0', 'PLATFORM_SECRET_KEY': '07' * 32, **more}
    for key in ('DATABASE_RUNTIME_URL', 'DATABASE_TENANT_URL', 'DATABASE_LISTENER_URL', 'PUBLIC_DEFAULT_TENANT'):
        env.pop(key, None)
    process = None
    try:
        # Migrate first: the readiness window is not meant for a complete schema on a busy machine.
        subprocess.run([str(ROOT / 'target/debug/veyndo')], cwd=ROOT, env={**env, 'BOOTSTRAP_MODE': 'migrate'}, check=True)
        with artifact_path(f'{name}.log').open('w') as log:
            process = serve(env, base, log)
            yield Studio(base), url
    finally:
        if process is not None:
            stop(process)
        drop_temp_db(tool, admin, database)
