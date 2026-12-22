#!/usr/bin/env python3
"""A complete installation does a merchant's first work while the kernel of this machine blocks every other address and no AI key exists.

It starts commerce with its workers, the connector service and the page verifier from the built binaries and repeats
six steps over HTTP and then in Chromium: create a shop, publish a rental offer, order it on invoice, store an app
secret, recover a password by mail (a mail server on loopback receives it) and publish a generated page. In between it
stops the page verifier and shows that nothing unmeasured goes live, and it refuses to start with a missing key.
A business package is not covered: that format does not exist yet.
"""
import json
import os
from pathlib import Path
import re
import secrets
import signal
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
from email import policy
from email.parser import BytesParser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing import offline  # noqa: E402
from testing.app_approval import consent  # noqa: E402
from testing.database import create_temp_db, drop_temp_db  # noqa: E402
from testing.mail_contracts.wire import SMTP  # noqa: E402
from testing.runtime import artifact_path, browser_driver, require_fresh_binary, serve, stop  # noqa: E402
from testing.self_hosted_steps import Installation  # noqa: E402

BINARY = ROOT / 'target/debug/veyndo'
CONNECTORS = ROOT / 'target/debug/connectors'
#: The shop whose Email app sends the account mails of this installation; the operator chooses the name before it exists.
MAIL_SHOP = 'account-mail'
#: All an installation takes from the machine it runs on; every other setting of the caller stays outside, keys of AI providers included.
MACHINE = re.compile(r'(PATH|HOME|USER|TMPDIR|LANG|LC_\w+|TZ|QDRANT_URL|DOCKER_\w+|LLVM_PROFILE_FILE)')


class Mailbox:
    """A mail server on loopback, and the received messages for the browser part."""

    def __init__(self):
        self.smtp = socketserver.ThreadingTCPServer(('127.0.0.1', 0), SMTP)
        self.smtp.daemon_threads, self.smtp.implicit, self.smtp.messages = True, False, []
        self.port, mailbox = self.smtp.server_address[1], self

        class Read(BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                address = urllib.parse.unquote(self.path.removeprefix('/'))
                data = json.dumps(mailbox.links(address)).encode()
                self.send_response(200)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)
        self.http = ThreadingHTTPServer(('127.0.0.1', 0), Read)
        for server in (self.smtp, self.http):
            threading.Thread(target=server.serve_forever, daemon=True).start()

    def links(self, address):
        """The recovery links mailed to one address, oldest first."""
        found = []
        for recipients, raw in list(self.smtp.messages):
            if any(f'<{address}>' in line for line in recipients):
                message = BytesParser(policy=policy.default).parsebytes(raw)
                text = message.get_body(('plain',)).get_content()
                found += re.findall(r'https?://\S+#recover/\S+', text)
        return found

    def close(self):
        self.smtp.shutdown()
        self.http.shutdown()


def free_port():
    with socketserver.TCPServer(('127.0.0.1', 0), None) as probe:
        return probe.server_address[1]


def settings(database, commerce, connectors):
    """The settings scripts/try.sh gives an installation, with keys made for this run and no AI provider."""
    kept = {name: value for name, value in os.environ.items() if MACHINE.fullmatch(name)}
    return {
        **kept, 'INSTALLATION': 'complete', 'DATABASE_URL': database, 'BIND_ADDR': commerce.removeprefix('http://'),
        'PUBLIC_BASE_URL': commerce, 'BASE_URL': commerce, 'COMMERCE_PUBLIC_ORIGIN': commerce, 'BOOTSTRAP_MODE': 'auto',
        'SEED_DEMO': 'true', 'ALLOW_PUBLIC_SIGNUP': 'true', 'ALLOW_BOOTSTRAP_AUTH': 'false', 'IMAGE_GENERATION_ENABLED': 'false',
        'PROCESS_ROLE': 'all', 'DB_POOL_MAX': '8', 'DB_POOL_MIN': '0', 'APP_SERVICES': '{}',
        'PLATFORM_SECRET_KEY': secrets.token_hex(32), 'GLASS_QA_SIGNING_KEY': secrets.token_hex(32),
        'CONNECTOR_SERVICE_URL': connectors, 'APP_SERVICE_PRIVATE_ORIGINS': connectors,
        'CONNECTOR_GATEWAY_TOKEN': secrets.token_hex(32), 'ACCOUNT_MAIL_SHOP': MAIL_SHOP,
        # A model server of this machine must not help either: port 1 answers nobody.
        'OLLAMA_URL': 'http://127.0.0.1:1',
    }


def check_missing_settings(env):
    """A complete installation names the missing setting and does not start."""
    for name in ('PLATFORM_SECRET_KEY', 'GLASS_QA_SIGNING_KEY', 'CONNECTOR_SERVICE_URL', 'CONNECTOR_GATEWAY_TOKEN', 'COMMERCE_PUBLIC_ORIGIN'):
        without = {key: value for key, value in env.items() if key != name}
        done = subprocess.run([BINARY], cwd=ROOT, env=without, capture_output=True, text=True, timeout=60)
        assert done.returncode != 0 and name in done.stderr, (name, done.returncode, done.stderr[-600:])
    print('PASS a complete installation refuses to start and names each missing setting', flush=True)


def start_connectors(env, log):
    port = env['CONNECTOR_SERVICE_URL'].rsplit(':', 1)[1]
    process = subprocess.Popen([CONNECTORS], cwd=ROOT, stdout=log, stderr=log, env={
        **env, 'CONNECTOR_DATABASE_URL': env['DATABASE_URL'], 'CONNECTOR_PORT': port, 'CONNECTOR_BIND': '127.0.0.1',
        'CONNECTOR_SECRET_KEY': __import__('base64').urlsafe_b64encode(secrets.token_bytes(32)).decode(),
        # Plain SMTP to loopback is a test switch of the Email app; a real mail server needs TLS and EMAIL_SMTP_HOSTS.
        'EMAIL_TEST_SMTP': '1'})
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        assert process.poll() is None, 'The connector service stopped during its start'
        try:
            urllib.request.urlopen(env['CONNECTOR_SERVICE_URL'] + '/health', timeout=2).close()
            return process
        except OSError:
            time.sleep(.2)
    stop(process)
    raise AssertionError('The connector service did not become ready')


class Verifier:
    """The page verifier as a separate program that asks the shop server for work."""

    def __init__(self, env, log):
        # The container engine of a Mac reaches folders below the home directory only.
        folder = ROOT / 'target/tmp'
        folder.mkdir(parents=True, exist_ok=True)
        node, module = browser_driver()
        self.command = [sys.executable, str(ROOT / 'scripts/glass_qa_runner.py'), '--base', env['BASE_URL'], '--watch', '1']
        self.env = {**env, 'TMPDIR': str(folder), 'BROWSER_NODE': node, 'BROWSER_MODULE': module}
        self.log, self.process = log, None

    def start(self):
        self.process = subprocess.Popen(self.command, cwd=ROOT, env=self.env, stdout=self.log, stderr=self.log, start_new_session=True)

    def stop(self):
        if self.process and self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            self.process.wait(timeout=60)


def connect_mail(server, shop, port):
    """The operator's shop connects its own mail server; the Email app stores the password encrypted."""
    server.call('/api/apps', consent({'builtIn': 'email'}), shop['headers'])
    known = server.call('/api/apps/email/actions/status', {}, shop['headers'])
    password = 'synthetic-mail-password-' + secrets.token_hex(8)
    server.call('/api/apps/email/actions/configure', {
        'revision': known.get('revision', 0), 'credentials': {'smtpPassword': password},
        'settings': {'provider': 'smtp', 'enabled': True, 'dryRun': False, 'fromEmail': 'accounts@example.test', 'fromName': 'Accounts',
                     'smtpHost': '127.0.0.1', 'smtpPort': port, 'smtpSecurity': 'test_plain'}}, shop['headers'])
    status = server.call('/api/apps/email/actions/status', {}, shop['headers'])
    assert status['connected'] and password not in json.dumps(status), status


def recovery_link(mailbox, address, known=0, seconds=60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if len(links := mailbox.links(address)) > known:
            return links[-1]
        time.sleep(.2)
    raise AssertionError('No recovery mail arrived')


def recover_password(server, mailbox, shop):
    """The mailed link sets a new password once, ends earlier sessions and signs nobody in."""
    entry = server.call('/api/auth/recovery')
    assert entry == {'available': True, 'url': None, 'mail': True}, entry
    known = server.call('/api/auth/recovery', {'email': shop['email'], 'locale': 'de'}, expected=202)
    unknown = server.call('/api/auth/recovery', {'email': 'nobody@example.test', 'locale': 'de'}, expected=202)
    assert known == unknown, 'The answer must not tell whether an account exists'
    link = recovery_link(mailbox, shop['email'])
    assert link.startswith(server.base + '/#recover/'), link
    token, password = link.split('#recover/')[1], 'Recovered-owner-' + secrets.token_hex(6) + '!'
    server.call('/api/auth/recovery/complete', {'token': token[:-4] + 'AAAA', 'password': password}, expected=401)
    done = server.call('/api/auth/recovery/complete', {'token': token, 'password': password})
    assert 'token' not in done and 'session' not in json.dumps(done), done
    server.call('/api/auth/recovery/complete', {'token': token, 'password': password + 'x'}, expected=401)
    server.call('/api/merchant/commerce', headers=shop['headers'], expected=401)
    server.call('/api/auth/login', {'email': shop['email'], 'password': shop['password']}, expected=401)
    session = server.call('/api/auth/login', {'email': shop['email'], 'password': password})
    shop.update(password=password, token=session['token'], headers={**shop['headers'], 'Authorization': 'Bearer ' + session['token']})
    assert not mailbox.links('nobody@example.test')


def stopped_verifier(server, shop, offer, verifier, database):
    """Without the verifier a new version waits, the server says why, and the live page stays."""
    verifier.stop()
    before = server.shown_page(shop)
    waiting = server.build_page(shop, offer, 'expressive')
    refused = server.promote(shop, waiting, 409)
    assert 'browser audit' in json.dumps(refused), refused
    # The server reports a silent verifier after two minutes; the stored time is moved instead of waiting for them.
    subprocess.run(database, input="SELECT set_config('rac.system','on',false); UPDATE glass_build_runs SET updated_at=updated_at-interval '1 hour' "
                   f"WHERE id='{waiting['run']}';", text=True, check=True, stdout=subprocess.DEVNULL)
    state = server.page_state(shop, waiting)
    assert state['verifier']['configured'] and state['verifier']['unansweredSince'], state['verifier']
    refused = server.promote(shop, waiting, 409)
    assert 'start the page verifier' in json.dumps(refused), refused
    assert server.shown_page(shop) == before
    verifier.start()
    server.measured(shop, waiting)
    server.promote(shop, waiting)
    return server.live_page(shop, waiting)


def in_browser(server, mailbox):
    """The same six steps by hand in Chromium; the browser itself may open no other address."""
    node, module = browser_driver()
    with tempfile.NamedTemporaryFile('w', suffix='.json', delete=False) as handle:
        os.chmod(handle.name, 0o600)
        manifest = json.loads((ROOT / 'extensions/apps/assistant-examples/webhook.json').read_text())
        json.dump({'base': server.base, 'mailbox': f'http://127.0.0.1:{mailbox.http.server_address[1]}', 'app': consent({'manifest': manifest}),
                   'screens': str(artifact_path('vendor-free/screens/.keep').parent)}, handle)
    try:
        subprocess.run([node, str(ROOT / 'scripts/testing/vendor_free_install.mjs')], cwd=ROOT, check=True,
                       env={**os.environ, 'BROWSER_MODULE': module, 'VENDOR_FREE_FIXTURE': handle.name})
    finally:
        os.unlink(handle.name)


def main():
    offline.enter()
    require_fresh_binary()
    assert (ROOT / 'frontend/dist/index.html').is_file(), 'Run npm run build in frontend first'
    name, scratch, _, admin, tool = create_temp_db(os.environ['DATABASE_URL'], 'veyndo_vendor_free')
    commerce, connectors = (f'http://127.0.0.1:{free_port()}' for _ in range(2))
    env, running, mailbox = settings(scratch, commerce, connectors), [], Mailbox()
    logs = {part: artifact_path(f'vendor-free/{part}.log').open('w') for part in ('commerce', 'connectors', 'verifier')}
    verifier = Verifier(env, logs['verifier'])
    started = time.monotonic()
    try:
        subprocess.run([BINARY], cwd=ROOT, env={**env, 'BOOTSTRAP_MODE': 'migrate'}, check=True, stdout=logs['commerce'], stderr=logs['commerce'])
        check_missing_settings(env)
        running += [serve(env, commerce, logs['commerce']), start_connectors(env, logs['connectors'])]
        verifier.start()
        server = Installation(commerce)

        def step(text):
            print(f'PASS HTTP {text} ({time.monotonic() - started:.0f}s)', flush=True)
        server.call('/api/auth/recovery', {'email': 'owner@example.test'}, expected=503)
        shop = server.create_shop(MAIL_SHOP)
        step('a shop is created; password mail is refused with a reason until its Email app is connected')
        offer = server.rental_offer(shop)
        order = server.rent_on_invoice(shop, offer)
        step(f"a rental offer is published and ordered on invoice for {order['totalMinor']} minor units")
        server.app_secret(shop)
        step('an app secret is stored encrypted and checks signed messages')
        connect_mail(server, shop, mailbox.port)
        recover_password(server, mailbox, shop)
        step('a password is recovered by mail; the link works once')
        server.publish_page(shop, offer)
        step('a generated page is measured and published')
        from testing.database import client
        stopped_verifier(server, shop, offer, verifier, [*client(scratch), '-X', '-q', '-v', 'ON_ERROR_STOP=1'])
        step('with a stopped verifier nothing new goes live, the reason is shown and the live page stays')
        in_browser(server, mailbox)
        print('PASS a complete installation without any address of ours and without AI keys; open: the business package', flush=True)
    finally:
        verifier.stop()
        for process in reversed(running):
            stop(process)
        for log in logs.values():
            log.close()
        mailbox.close()
        drop_temp_db(tool, admin, name)


if __name__ == '__main__':
    main()
