#!/usr/bin/env python3
"""Load test from several source addresses: server, PostgreSQL and N load clients on one Docker network.

The production composition (deploy/compose.yaml with deploy/compose.load.yaml) runs on a small
network of its own. Every client is a container with a fixed address and an own seed; all clients
of a run start at the same instant and drive equal shares of one committed load profile:

* `hot-sku`: 500 buyers race for 100 units from N addresses (enterprise plan);
* `client-limits`: N buyers read, one of them twelve times as much as planned, and only that one
  may reach its own limit (standard plan);
* `same-order`: all clients confirm one cart at the same instant, with one and with N keys.

`veyndo-load compare` joins the client results: the server's capacity on one side, the limit of
each client on the other. PostgreSQL then has to hold exactly the orders the clients were told
about and the stock those orders leave. The command fails on an SLO breach, more than 1 %
errors, wrong stock, a duplicate or unknown order, and on a client that is limited unexpectedly
or not at all.

Every result says that it is no acceptance for two hosts, because everything runs on one.

The default subnet is a documentation range (RFC 5737): no Internet host has such an address, and
the server treats it as public. Behind private addresses it has no client identity and no
per-client limit. Everything created here is removed at the end, and nothing else is touched.

Without `--server-image` and `--load-image` both images are built from deploy/Dockerfile and
deploy/Dockerfile.load. A Docker VM with 8 GB was not enough for the server's release build next to
other containers; 24 GB were.
"""
import argparse
from contextlib import contextmanager
import ipaddress
import json
import os
from pathlib import Path
import re
import secrets
import signal
import subprocess
import sys
import threading
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/testing'))
from runtime import artifact_path  # noqa: E402

DATASET = 'builtin-demo'
# Written into every result: whoever reads one alone must not take it for a run across machines.
ACCEPTANCE = {'twoHosts': False,
              'reason': 'server, PostgreSQL and all clients ran on one Docker host: no network between machines was measured, '
                        'and they shared its processors and disk'}
# Between naming the common start and the start itself, clients check the server and open connections.
LEAD_SECONDS = 8
# Every client container is up before the start is named, however long Docker takes to create them.
WAIT_FOR_START = 'while [ ! -s "$0" ]; do sleep 0.1; done; exec /app/veyndo-load "$@" --start-at "$(cat "$0")"'
NOISY_SCALE = 12
RUNS = {
    'hot-sku': {'plan': 'enterprise', 'noisy': {}},
    # Client 3 offers 12 x 8 = 96 requests/s against its 20/s; the others stay at 8/s.
    'client-limits': {'plan': 'standard', 'noisy': {3: NOISY_SCALE}},
}


def docker(*arguments, check=True, stdin=None):
    result = subprocess.run(['docker', *arguments], cwd=ROOT, text=True, input=stdin, capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f'docker {" ".join(arguments)[:200]} failed ({result.returncode}): '
                           f'{result.stdout[-1500:]}{result.stderr[-3000:]}')
    return result.stdout.strip() if check else result


def addresses(subnet, clients):
    """Fixed addresses for the server and the clients in the lower half of the subnet, the rest above."""
    network = ipaddress.ip_network(subnet)
    lower, upper = network.subnets(prefixlen_diff=1)
    fixed = [str(host) for host in lower][2:]  # without the network address and Docker's gateway
    if len(fixed) < clients + 1 or upper.num_addresses < 8:
        raise SystemExit(f'{subnet} is too small for {clients} clients')
    return {'server': fixed[0], 'clients': fixed[1:clients + 1], 'dynamic': str(upper)}


def database_findings(before, after, confirmed, product_units):
    """What PostgreSQL contradicts: `before` and `after` hold the stock and the order ids of the shop."""
    findings = []
    created = [order for order in after['orders'] if order not in set(before['orders'])]
    if repeated := len(confirmed) - len(set(confirmed)):
        findings.append(f'{repeated} confirmations name an order that another one already named')
    if unknown := set(confirmed) - set(created):
        findings.append(f'{len(unknown)} confirmed orders are not in the database')
    if extra := set(created) - set(confirmed):
        findings.append(f'{len(extra)} orders in the database were never confirmed to a client')
    expected = before['stock'] - product_units
    if after['stock'] != expected or after['stock'] < 0:
        findings.append(f'stock {before["stock"]} -> {after["stock"]}, but the orders took {product_units} units')
    return findings


def same_order_findings(answers, orders, one_key):
    """One cart, confirmed by every client at once, is one order; with one key everybody gets it."""
    findings = []
    ids = {answer['orderId'] for answer in answers if answer['status'] < 300}
    if len(orders) != 1:
        findings.append(f'{len(orders)} orders for one cart')
    if ids != set(orders):
        findings.append(f'clients were told about {len(ids)} orders, the database has {len(orders)}')
    refused = sorted({answer['status'] for answer in answers if answer['status'] >= 300})
    if one_key and refused:
        findings.append(f'a repeated confirmation with the same key was refused: {refused}')
    if any(status >= 500 for status in refused):
        findings.append(f'server errors: {refused}')
    if len({answer['address'] for answer in answers}) != len(answers):
        findings.append('two clients shared an address')
    return findings


def stalled(before, after, seconds):
    """Share of a run in which work on the Docker host waited, from two readings of /proc/pressure.

    `io` counts the time in which everything waited for the disk, `cpu` the time in which something
    waited for a processor. Other containers on the host count, too: that is the point.
    """
    def totals(text):
        found = dict(re.findall(r'^(io|cpu):(?:full|some) .*total=(\d+)$', text, re.M))
        return {resource: int(total) for resource, total in found.items()}
    first, last = totals(before), totals(after)
    return {f'{resource}StalledPercent': round((last[resource] - first[resource]) / seconds / 1e4, 1)
            for resource in sorted(first) if resource in last}


class Usage(threading.Thread):
    """CPU and memory of the server, PostgreSQL and the clients while a run lasts."""

    def __init__(self, containers):
        super().__init__(daemon=True)
        self.containers, self.samples, self.done = containers, {}, threading.Event()

    def run(self):
        while not self.done.is_set():
            result = docker('stats', '--no-stream', '--format', '{{json .}}', *self.containers.values(), check=False)
            for line in result.stdout.splitlines():
                row = json.loads(line)
                if row['CPUPerc'] == '--':  # already stopped
                    continue
                role = next(role for role, container in self.containers.items() if container == row['Container'])
                self.samples.setdefault(role.split('-')[0], []).append(
                    (float(row['CPUPerc'].rstrip('%')), row['MemUsage'].split(' / ')[0]))
            self.done.wait(1)

    def summary(self):
        self.done.set()
        self.join(timeout=20)
        return {role: {'samples': len(rows), 'meanCpuPercent': round(sum(cpu for cpu, _ in rows) / len(rows), 1),
                       'maxCpuPercent': max(cpu for cpu, _ in rows), 'lastMemory': rows[-1][1]}
                for role, rows in sorted(self.samples.items())}


class LoadNetwork:
    def __init__(self, args, out):
        self.args, self.out = args, out
        self.project = 'veyndo-load-' + secrets.token_hex(4)
        self.plan = addresses(args.subnet, args.clients)
        self.base = f'http://{self.plan["server"]}:8787'
        self.token, self.clients = 'load-' + secrets.token_hex(24), []
        passwords = {name: secrets.token_hex(16) for name in ('DB_PASSWORD', 'DB_RUNTIME_PASSWORD', 'DB_CONNECTOR_PASSWORD')}
        self.environment = {
            **passwords,
            'DATABASE_URL': f'postgres://commerce:{passwords["DB_PASSWORD"]}@postgres:5432/commerce',
            'DATABASE_RUNTIME_URL': f'postgres://veyndo_runtime_login:{passwords["DB_RUNTIME_PASSWORD"]}@postgres:5432/commerce',
            'COMMERCE_DOMAIN': 'load.example', 'COMPOSE_DISABLE_ENV_FILE': '1',
            # Compose requires the values of the services that do not start here, too.
            'CONNECTOR_DATABASE_URL': 'not-started', 'PLATFORM_ADMIN_EMAIL': 'not-started@load.example',
            'LOAD_SERVER_IMAGE': args.server_image, 'LOAD_MERCHANT_TOKEN': self.token,
            'LOAD_SERVER_ADDRESS': self.plan['server'], 'LOAD_SUBNET': args.subnet,
            'LOAD_DYNAMIC_RANGE': self.plan['dynamic'],
        }
        # Compose reads JSON as YAML: the settings under test on top of the committed files.
        self.settings = out / 'server-settings.json'
        self.settings.write_text(json.dumps({'services': {'commerce': {'environment': args.server_env}}}, indent=2) + '\n')

    def compose(self, *arguments, check=True, **environment):
        # Only the values above: an operator's deploy/.env or shell must not reach a load run.
        kept = {name: os.environ[name] for name in ('PATH', 'HOME', 'DOCKER_HOST', 'DOCKER_CONTEXT', 'DOCKER_CONFIG')
                if name in os.environ}
        command = ['docker', 'compose', '-p', self.project, '--env-file', os.devnull,
                   '-f', 'deploy/compose.yaml', '-f', 'deploy/compose.load.yaml', '-f', str(self.settings), *arguments]
        result = subprocess.run(command, cwd=ROOT, env={**kept, **self.environment, **environment},
                                text=True, capture_output=True)
        if check and result.returncode:
            logs = docker('ps', '-a', '--filter', f'label=com.docker.compose.project={self.project}',
                          '--format', '{{.Names}}: {{.Status}}', check=False).stdout
            raise RuntimeError(f'docker compose {" ".join(arguments)} failed ({result.returncode}): '
                               f'{result.stderr[-3000:]}\n{logs}')
        return result.stdout.strip()

    def container(self, service):
        return self.compose('ps', '-q', service)

    @contextmanager
    def running(self):
        try:
            self.compose('up', '-d', '--wait', 'seed')
            self.compose('stop', '-t', '40', 'seed')
            yield self
        except BaseException:
            for service in ('migrate', 'provision', 'seed', 'commerce'):
                logs = self.compose('logs', '--no-log-prefix', '--tail', '40', service, check=False)
                print(f'--- last lines of {service}\n{logs[-4000:]}', file=sys.stderr)
            raise
        finally:
            for name in self.clients:
                docker('rm', '-f', name, check=False)
            self.compose('down', '-v', '--remove-orphans', '-t', '5', check=False)
            print(f'removed {self.project}: containers, volumes and network', flush=True)

    def serve(self, plan):
        """A new server process: full buckets, and the only one that registers as a replica."""
        self.compose('stop', '-t', '40', 'commerce', check=False)
        self.compose('up', '-d', '--wait', '--no-deps', '--force-recreate', 'commerce', LOAD_RATE_PLAN=plan)
        replicas = self.sql("SELECT count(*) FROM resource_leases WHERE class='http-replicas' AND expires_at>now()")
        if replicas != '1':
            raise RuntimeError(f'{replicas} registered replicas would each enforce only their share of the limits')
        port = self.compose('port', 'commerce', '8787').rsplit(':', 1)[1]
        self.local = f'http://127.0.0.1:{port}'

    def sql(self, statement):
        return docker('exec', '-i', self.container('postgres'), 'psql', '-U', 'commerce', '-d', 'commerce',
                      '-X', '-qAt', '-v', 'ON_ERROR_STOP=1', stdin=statement + ';\n')

    def http(self, method, path, body=None, **headers):
        request = urllib.request.Request(self.local + path, method=method,
                                         data=None if body is None else json.dumps(body).encode(),
                                         headers={'Content-Type': 'application/json', 'x-tenant': self.tenant, **headers})
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)

    def prepare(self):
        """The hot SKU at its dataset stock, set through the merchant editor like a merchant would."""
        path = f'/api/merchant/products/{self.product}'
        credential = {'Authorization': f'Bearer {self.token}'}
        editor = self.http('GET', path, **credential)
        editor['commerce']['stock'] = self.stock
        self.http('PUT', path, editor, **credential)

    def state(self):
        shop, product = self.tenant, self.product
        return {'stock': int(self.sql(f"SELECT stock FROM products WHERE tenant='{shop}' AND id='{product}'")),
                'orders': self.sql(f"SELECT id FROM orders WHERE tenant='{shop}' ORDER BY id").split()}

    def units(self, orders):
        """Units of the hot SKU in these orders, from their stored lines."""
        if not orders:
            return 0
        ids = ','.join(f"'{order}'" for order in orders)
        return int(self.sql(
            "SELECT coalesce(sum((line->>'quantity')::bigint),0) FROM orders o, jsonb_array_elements(o.data->'lineItems') line "
            f"WHERE o.tenant='{self.tenant}' AND line->>'id'='{self.product}' AND o.id IN ({ids})"))

    def together(self, label, command):
        """Runs `command(index)` in one container per client, all with one common start."""
        names, start = [], self.out / f'{label}.start'
        start.unlink(missing_ok=True)
        for index, address in enumerate(self.plan['clients'], 1):
            name = f'{self.project}-{label}-{index}'
            self.clients.append(name)
            names.append(name)
            docker('create', '--name', name, '--network', f'{self.project}_default', '--ip', address,
                   '--user', f'{os.getuid()}:{os.getgid()}', '-v', f'{self.out}:/out', '--entrypoint', 'sh',
                   self.args.load_image, '-c', WAIT_FOR_START, f'/out/{start.name}', *command(index))
        docker('start', *names)
        # The clock of the Docker host, which the clients read; it may differ from this machine's.
        now = int(docker('exec', self.container('postgres'), 'date', '+%s'))
        start.with_suffix('.new').write_text(f'{now + LEAD_SECONDS}\n')
        start.with_suffix('.new').replace(start)
        usage = Usage({'server': self.container('commerce'), 'postgres': self.container('postgres'),
                       **{f'client-{index}': name for index, name in enumerate(names, 1)}})
        pressure, begun = self.pressure(), time.monotonic()
        usage.start()
        codes = docker('wait', *names).split()
        waited = stalled(pressure, self.pressure(), time.monotonic() - begun)
        outputs = [docker('logs', name, check=False) for name in names]
        for index, (code, output) in enumerate(zip(codes, outputs), 1):
            if code != '0':
                raise RuntimeError(f'client {index} failed ({code}): {output.stdout[-500:]}{output.stderr[-1500:]}')
        docker('rm', '-f', *names)
        start.unlink()
        return [output.stdout for output in outputs], {'containers': usage.summary(), 'dockerHost': waited}

    def pressure(self):
        """What the kernel under all containers counted so far; empty where it does not count."""
        return docker('exec', self.container('postgres'), 'sh', '-c',
                      'sed -n "s/^full/io:full/p" /proc/pressure/io; sed -n "s/^some/cpu:some/p" /proc/pressure/cpu',
                      check=False).stdout

    def host(self, run, usage):
        engine = json.loads(docker('info', '--format', '{"cpus":{{.NCPU}},"memoryBytes":{{.MemTotal}},"version":"{{.ServerVersion}}"}'))
        system = os.uname()  # scripts/platform.py hides the standard module of that name here
        cpu = system.machine
        if sys.platform == 'darwin':
            cpu = subprocess.check_output(['sysctl', '-n', 'machdep.cpu.brand_string'], text=True).strip()
        elif Path('/proc/cpuinfo').exists():
            cpu = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                        if line.startswith('model name')), cpu)
        return {'acceptance': ACCEPTANCE,
                'os': f'{system.sysname} {system.release} {system.machine}', 'cpu': cpu, 'cpus': os.cpu_count(),
                'loadAverage': [round(value, 1) for value in os.getloadavg()], 'dockerEngine': engine,
                'network': {'driver': 'bridge', 'subnet': self.args.subnet, 'server': self.plan['server'],
                            'clients': self.plan['clients']},
                'server': {'image': docker('image', 'inspect', '-f', '{{.Id}}', self.args.server_image),
                           'ratePlan': run['plan'], 'settings': self.args.server_env},
                'database': docker('exec', self.container('postgres'), 'postgres', '--version'),
                **usage}

    def profile(self, name, run):
        """One committed profile, shared by all clients. Returns what failed."""
        self.serve(run['plan'])
        self.prepare()
        before = self.state()
        files = [f'{name}-client-{index}.json' for index in range(1, self.args.clients + 1)]
        _, usage = self.together(name, lambda index: [
            'run', '--base-url', self.base, '--profile', name, '--dataset', DATASET,
            '--client', f'{index}/{self.args.clients}',
            '--seed', str(self.args.seed + index), '--scale', str(run['noisy'].get(index, 1)),
            '--out', f'/out/{files[index - 1]}'])
        after = self.state()
        host_file = self.out / f'{name}-host.json'
        host_file.write_text(json.dumps(self.host(run, usage), indent=2) + '\n')
        limited = ['--limited-clients', ','.join(map(str, run['noisy']))] if run['noisy'] else []
        verdict = docker('run', '--rm', '--network', 'none', '--user', f'{os.getuid()}:{os.getgid()}',
                         '-v', f'{self.out}:/out', self.args.load_image, 'compare', *(f'/out/{file}' for file in files),
                         '--host-file', f'/out/{host_file.name}', '--out', f'/out/{name}.json', *limited,
                         *(['--correctness-only'] if self.args.correctness_only else []), check=False)
        print(verdict.stdout + verdict.stderr, flush=True)
        confirmed = [order for file in files for order in json.loads((self.out / file).read_text())['client']['orders']]
        created = sorted(set(after['orders']) - set(before['orders']))
        findings = database_findings(before, after, confirmed, self.units(created))
        print(f'database after {name}: {len(created)} orders, stock {before["stock"]} -> {after["stock"]}', flush=True)
        print(f'Docker host during {name}: {json.dumps(usage["dockerHost"])}', flush=True)
        return findings + ([f'veyndo-load compare exited {verdict.returncode}'] if verdict.returncode else [])

    def cart(self):
        cart = self.http('POST', '/store-api/checkout/cart', {'session': secrets.token_hex(16)})
        return self.http('POST', '/store-api/checkout/cart/line-item',
                         {'items': [{'referencedId': self.product, 'quantity': 1}]},
                         **{'sw-context-token': cart['token']})['token']

    def same_order(self):
        """Every client confirms the same cart at once: first with one key, then each with its own."""
        self.serve('standard')
        self.prepare()
        findings = []
        for label, one_key in (('one-key', True), ('own-keys', False)):
            before, cart, key = self.state(), self.cart(), 'load-' + secrets.token_hex(12)
            outputs, _ = self.together(label, lambda index, cart=cart, key=key, one_key=one_key: [
                'confirm', '--base-url', self.base, '--dataset', DATASET, '--cart', cart,
                '--key', key if one_key else f'{key}-{index}'])
            answers, after = [json.loads(output) for output in outputs], self.state()
            created = sorted(set(after['orders']) - set(before['orders']))
            found = same_order_findings(answers, created, one_key)
            if before['stock'] - after['stock'] != 1:
                found.append(f'stock {before["stock"]} -> {after["stock"]} for one unit')
            print(f'same-order {label}: {len(answers)} confirmations answered '
                  f'{sorted(answer["status"] for answer in answers)}, {len(created)} order, '
                  f'stock {before["stock"]} -> {after["stock"]}', flush=True)
            (self.out / f'same-order-{label}.json').write_text(json.dumps(
                {'acceptance': ACCEPTANCE, 'answers': answers, 'ordersInDatabase': created, 'findings': found}, indent=2) + '\n')
            findings += [f'{label}: {finding}' for finding in found]
        return findings

    def load(self):
        dataset = json.loads((ROOT / f'fixtures/load/datasets/{DATASET}.json').read_text())
        self.tenant, hot = dataset['tenant'], dataset['hotSku']
        self.product, self.stock = hot['id'], hot['stock']
        failures = {}
        for name in self.args.runs:
            print(f'START {name}: {self.args.clients} clients on {self.args.subnet}', flush=True)
            started = time.monotonic()
            findings = self.same_order() if name == 'same-order' else self.profile(name, RUNS[name])
            for finding in findings:
                print(f'FAIL {name}: {finding}', flush=True)
            print(f'{"FAIL" if findings else "PASS"} {name} in {time.monotonic() - started:.0f} s', flush=True)
            failures.update({name: findings} if findings else {})
        return failures


def image(dockerfile, name):
    """Builds one image from the committed Dockerfile with the current commit."""
    commit = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    tag = f'{name}:{commit[:12]}'
    print(f'building {tag} from {dockerfile}', flush=True)
    subprocess.run(['docker', 'build', '-f', dockerfile, '--build-arg', f'VEYNDO_BUILD_COMMIT={commit}', '-t', tag, '.'],
                   cwd=ROOT, check=True)
    return tag


def setting(text):
    name, separator, value = text.partition('=')
    if not separator or not re.fullmatch('[A-Z][A-Z0-9_]*', name):
        raise argparse.ArgumentTypeError(f'{text}: expected NAME=VALUE')
    return name, value


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--clients', type=int, default=8, help='client containers, each with an own address (default 8)')
    parser.add_argument('--runs', nargs='+', choices=[*RUNS, 'same-order'], default=[*RUNS, 'same-order'])
    parser.add_argument('--subnet', default='203.0.113.0/26', help='small free subnet (default 203.0.113.0/26)')
    parser.add_argument('--server-image', help='release server image; built from deploy/Dockerfile when absent')
    parser.add_argument('--load-image', help='load client image; built from deploy/Dockerfile.load when absent')
    parser.add_argument('--seed', type=int, default=100, help='client i uses seed + i (default 100)')
    parser.add_argument('--server-env', nargs='+', type=setting, action='extend', default=[], metavar='NAME=VALUE',
                        help='server settings under test, recorded in the result; production defaults otherwise')
    parser.add_argument('--correctness-only', action='store_true',
                        help='show latencies and error rates without judging them, for a busy machine; '
                             'stock, orders and limits still decide')
    parser.add_argument('--out', type=Path, default=artifact_path('load-network'), help='result folder')
    args = parser.parse_args()
    if args.clients < max(max(run['noisy'], default=2) for run in RUNS.values()):
        parser.error('--clients must include the noisy client 3')
    args.server_env = dict(args.server_env)
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    # A stopped run still removes its network and containers.
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    args.server_image = args.server_image or image('deploy/Dockerfile', 'veyndo')
    args.load_image = args.load_image or image('deploy/Dockerfile.load', 'veyndo-load')
    with LoadNetwork(args, out).running() as network:
        failures = network.load()
    print(f"NO ACCEPTANCE for two hosts: {ACCEPTANCE['reason']}", flush=True)
    if failures:
        raise SystemExit(f'FAILED {len(failures)} of {len(args.runs)} load runs: {", ".join(failures)}; results in {out}')
    print(f'PASS {len(args.runs)} load runs from {args.clients} addresses; results in {out}')


if __name__ == '__main__':
    main()
