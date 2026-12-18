"""Run a protected CI job and collect its raw evidence outside the checkout.

Only the deployment controller may pin a manifest. This recorder cannot grant
trust, issue approvals, choose pilot sites, or replace independent reviewers.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
SUITES = ('moduleIsolation', 'checkout', 'tasks', 'browser', 'accessibility',
          'handover', 'experiments', 'recovery', 'providers', 'independentReview', 'pilots')


def sha(body):
    return hashlib.sha256(body).hexdigest()


def clean_head():
    if subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT):
        raise ValueError('Release evidence requires a clean CI checkout')
    return subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()


def counts(data):
    # Keep the original bytes for hashing. Ignore terminal styling and indent only for verdicts.
    lines = [re.sub(rb'\x1b\[[0-9;]*m', b'', line).strip() for line in data.splitlines()]
    if any(line.startswith((b'FAIL', b'SKIP', b'ERROR')) for line in lines):
        raise ValueError('CI suite failed or omitted checks')
    n = sum(line.startswith(b'PASS ') and bool(line[5:].strip()) for line in lines)
    if not n:
        raise ValueError('No completed checks')
    return n


def record(directory, suite, command, metadata):
    path = directory / (suite + '.log')
    output = directory / (suite + '.json')
    if not command or path.exists() or output.exists():
        raise ValueError('A new job needs a command and an unused output path')
    with path.open('xb') as log:
        proc = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, check=True)
    data = path.read_bytes()
    checks = counts(data)
    if metadata['commit'] != clean_head():
        raise ValueError('Checkout changed during execution')
    now = int(time.time())
    receipt = dict(metadata, suite=suite, logSha256=sha(data), checks=checks, exitCode=proc.returncode,
                   finishedAt=now, expiresAt=now + 86400)
    with output.open('x') as out:
        json.dump(receipt, out, sort_keys=True)


def unique_fields(pairs):
    row = dict(pairs)
    if len(row) != len(pairs):
        raise ValueError('Ambiguous evidence with duplicate JSON fields')
    return row


def collect(directory, metadata):
    results = {}
    seen = set()
    now = int(time.time())
    for name in SUITES:
        row = json.loads((directory / (name + '.json')).read_bytes(), object_pairs_hook=unique_fields)
        numbers = {'checks', 'exitCode', 'finishedAt', 'expiresAt'}
        if (not isinstance(row, dict) or set(row) != set(metadata) | numbers | {'suite', 'logSha256'}
                or any(type(row[k]) is not int or row[k] < 0 for k in numbers)):
            raise ValueError('Invalid receipt fields for ' + name)
        log = (directory / (name + '.log')).read_bytes()
        pin = sha(log)
        if (pin in seen or row['logSha256'] != pin or row['suite'] != name or row['exitCode'] != 0
                or row['checks'] != counts(log) or any(row[k] != v for k, v in metadata.items())
                or not row['finishedAt'] <= now < row['expiresAt'] <= row['finishedAt'] + 86400):
            raise ValueError('Unusable or duplicated evidence for ' + name)
        results[name] = row
        seen.add(pin)
    return json.dumps(results, sort_keys=True, separators=(',', ':')).encode()


def verify(directory, metadata, pin, cli, server, shop):
    """Read-only check by an independent runner using its own checkout and deployment pin."""
    manifest = (directory / 'manifest.json').read_bytes()
    if sha(manifest) != pin or manifest != collect(directory, metadata):
        raise ValueError('Pinned manifest differs from the submitted job evidence')
    # The CLI resolves credentials itself. No bearer material or test logs go into the report.
    result = subprocess.run(
        [str(cli), '--server', server, '--shop', shop, '--json', 'model', 'release-status',
         '--expect-commit', metadata['commit'], '--expect-project', metadata['projectDigest']],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, timeout=60)
    status = json.loads(result.stdout, object_pairs_hook=unique_fields)['release']
    if (status['commit'] != metadata['commit'] or status['projectDigest'] != metadata['projectDigest']
            or status['status'] != 'Verified' or status['reasons'] != []):
        raise ValueError('Active project or build is unverified or differs from the CI checkout')
    recovery = status.get('recovery')
    if not isinstance(recovery, dict):
        raise ValueError('Missing recovery status')
    outstanding = recovery.get('openObligations')
    if (type(outstanding) is not int or outstanding < 0
            or recovery.get('canSwitchVersionSafely') is not (outstanding == 0)):
        raise ValueError('Inconsistent version switch status')
    if (clean_head() != metadata['commit'] or manifest != collect(directory, metadata)
            or (directory / 'manifest.json').read_bytes() != manifest):
        raise ValueError('Checkout or evidence changed or expired while checking the active project')
    return {**metadata, 'manifestSha256': pin, 'suites': len(SUITES), 'shop': shop,
            'openObligations': outstanding, 'canSwitchVersionSafely': recovery['canSwitchVersionSafely']}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--directory', type=Path, required=True)
    parser.add_argument('--environment', required=True)
    parser.add_argument('--project', required=True, help='Exact deployed project digest')
    parser.add_argument('--manifest-sha256', help='Independent deployment pin, required for verify')
    parser.add_argument('--cli', type=Path, help='Trusted veyndo CLI binary')
    parser.add_argument('--server')
    parser.add_argument('--shop')
    parser.add_argument('suite', choices=(*SUITES, 'collect', 'verify'))
    parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    directory = args.directory.resolve()
    if ROOT == directory or ROOT in directory.parents:
        parser.error('Use a restricted job artifact directory outside the repository')
    if not re.fullmatch('[a-f0-9]{64}', args.project) or not args.environment.strip():
        parser.error('Expected environment and SHA-256 project digest')
    os.umask(0o077)
    if args.suite in ('verify', 'collect') and args.command:
        parser.error('No job command allowed in verify or collect. Put all options before the action.')
    if args.suite == 'verify':
        if not (args.server and args.shop and args.cli and args.cli.is_file()
                and re.fullmatch('[a-f0-9]{64}', args.manifest_sha256 or '')):
            parser.error('verify requires --manifest-sha256, --cli, --server and --shop')
    else:
        directory.mkdir(parents=True, exist_ok=True)
    metadata = dict(commit=clean_head(), environment=args.environment, projectDigest=args.project)
    if args.suite == 'verify':
        print(json.dumps(verify(directory, metadata, args.manifest_sha256, args.cli.resolve(),
                                args.server, args.shop), sort_keys=True))
    elif args.suite == 'collect':
        body = collect(directory, metadata)
        with (directory / 'manifest.json').open('xb') as out:
            out.write(body)
        print(sha(body))
    else:
        record(directory, args.suite, args.command, metadata)
