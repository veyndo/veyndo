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
    lines = data.splitlines()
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


def collect(directory, metadata):
    results = {}
    seen = set()
    now = int(time.time())
    for name in SUITES:
        row = json.loads((directory / (name + '.json')).read_bytes())
        log = (directory / (name + '.log')).read_bytes()
        pin = sha(log)
        if (pin in seen or row['logSha256'] != pin or row['suite'] != name or row['exitCode'] != 0
                or row['checks'] != counts(log) or any(row[k] != v for k, v in metadata.items())
                or not row['finishedAt'] <= now < row['expiresAt'] <= row['finishedAt'] + 86400):
            raise ValueError('Unusable or duplicated evidence for ' + name)
        results[name] = row
        seen.add(pin)
    return json.dumps(results, sort_keys=True, separators=(',', ':')).encode()


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--directory', type=Path, required=True)
    parser.add_argument('--environment', required=True)
    parser.add_argument('--project', required=True, help='Exact deployed project digest')
    parser.add_argument('suite', choices=(*SUITES, 'collect'))
    parser.add_argument('command', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    directory = args.directory.resolve()
    if ROOT == directory or ROOT in directory.parents:
        parser.error('Use a restricted job artifact directory outside the repository')
    if not re.fullmatch('[a-f0-9]{64}', args.project) or not args.environment.strip():
        parser.error('Expected environment and SHA-256 project digest')
    os.umask(0o077)
    directory.mkdir(parents=True, exist_ok=True)
    metadata = dict(commit=clean_head(), environment=args.environment, projectDigest=args.project)
    if args.suite == 'collect':
        body = collect(directory, metadata)
        with (directory / 'manifest.json').open('xb') as out:
            out.write(body)
        print(sha(body))
    else:
        record(directory, args.suite, args.command, metadata)
