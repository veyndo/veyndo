#!/usr/bin/env python3
"""The installation scripts/try.sh started from the finished images does a merchant's first work, and its page verifier is confined and cannot be skipped.

    python3 scripts/testing/packaged_install.py http://127.0.0.1:8788 veyndo-try

Password recovery by mail needs a mail server with TLS and is proved by scripts/testing/vendor_free_install.py.
"""
import json
from pathlib import Path
import subprocess
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts'))

from testing.self_hosted_steps import Installation  # noqa: E402

#: Prints how a connection attempt to an address nobody owns ends; without a route the kernel answers at once.
OUTSIDE = '''const socket = require("node:net").connect({ host: "192.0.2.1", port: 443, timeout: 3000 });
socket.on("connect", () => { console.log("CONNECTED"); process.exit(); });
socket.on("error", (error) => { console.log(error.code); process.exit(); });
socket.on("timeout", () => { console.log("ROUTED"); process.exit(); });'''


class Project:
    """The containers of one installation, addressed by its Compose project name."""

    def __init__(self, name):
        self.compose = ['docker', 'compose', '-p', name]

    def run(self, service, *command, text=None):
        done = subprocess.run([*self.compose, 'exec', '-T', service, *command], input=text, text=True, capture_output=True, timeout=120)
        assert done.returncode == 0, (service, command[0], done.returncode, done.stderr[-800:])
        return done.stdout.strip()

    def digest(self, manifest):
        """The consent digest of an app package, calculated by the packaged server itself."""
        file = f'/tmp/{uuid.uuid4().hex}.json'
        return self.run('commerce', 'sh', '-c', f'cat > {file} && /app/veyndo --app-digest {file}; code=$?; rm -f {file}; exit $code', text=json.dumps(manifest))

    def switch(self, action, service):
        subprocess.run([*self.compose, action, service], check=True, capture_output=True, timeout=120)

    def details(self, service):
        container = subprocess.check_output([*self.compose, 'ps', '--all', '-q', service], text=True).strip()
        return json.loads(subprocess.check_output(['docker', 'inspect', container], text=True))[0]


def check_confinement(project):
    """Generated code is compiled without network and key; the browser that opens it reaches the shop server only."""
    for service in ('page-builder', 'page-verifier'):
        details = project.details(service)
        host, settings = details['HostConfig'], {row.split('=', 1)[0] for row in details['Config']['Env']}
        assert host['ReadonlyRootfs'] and host['CapDrop'] == ['ALL'] and not host['Privileged'], (service, host['CapDrop'])
        assert not [mount for mount in details['Mounts'] if mount['Type'] == 'bind'], 'No folder of the machine, and not its Docker socket'
        assert ('GLASS_QA_SIGNING_KEY' in settings) == (service == 'page-verifier'), service
        assert not settings & {'PLATFORM_SECRET_KEY', 'CONNECTOR_SECRET_KEY', 'CONNECTOR_GATEWAY_TOKEN', 'DATABASE_URL', 'DB_PASSWORD'}, service
        assert project.run(service, 'id', '-u') != '0', service
        outcome = project.run(service, 'node', '-e', OUTSIDE)
        assert outcome == 'ENETUNREACH', (service, outcome)
    print('PASS the page builder has no network and no key, the page verifier reaches the shop server only, neither runs as root', flush=True)


def main(base, name):
    project, started = Project(name), time.monotonic()
    server = Installation(base, project.digest)

    def step(text):
        print(f'PASS packaged {text} ({time.monotonic() - started:.0f}s)', flush=True)
    check_confinement(project)
    shop = server.create_shop('packaged-' + uuid.uuid4().hex[:8])
    offer = server.rental_offer(shop)
    order = server.rent_on_invoice(shop, offer)
    step(f"a shop, a rental offer and an order on invoice for {order['totalMinor']} minor units")
    server.app_secret(shop)
    step('an app secret is stored encrypted and checks signed messages')
    status = server.call('/api/auth/recovery')
    assert status == {'available': False, 'url': None, 'mail': False}, status
    refused = server.call('/api/auth/recovery', {'email': shop['email']}, expected=503)
    assert 'ACCOUNT_MAIL_SHOP' in json.dumps(refused), refused
    step('password mail names the missing setting')
    server.publish_page(shop, offer)
    step('a generated page is measured by the packaged verifier and published')
    server.checkout_rule(shop)
    step('a checkout rule is compiled by the packaged builder')
    database = [*project.compose, 'exec', '-T', 'postgres', 'psql', '-U', 'commerce', '-X', '-q', '-v', 'ON_ERROR_STOP=1', 'commerce']
    for service, direction in (('page-verifier', 'expressive'), ('page-builder', 'utilitarian')):
        server.without_verifier(shop, offer, direction, lambda: project.switch('stop', service), lambda: project.switch('start', service), database)
        step(f'with a stopped {service} nothing new goes live, the reason is shown and the live page stays; the version is measured after the start')


if __name__ == '__main__':
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(*sys.argv[1:])
