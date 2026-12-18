#!/usr/bin/env python3
"""Measure isolated project installations. The optional commerce run requires a migrated test DB."""
import argparse
import json
import math
import os
from pathlib import Path
import selectors
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.request

from host_process import APP, HOST, MODULES, ROOT, isolated, run


def line(process, until):
    with selectors.DefaultSelector() as selector:
        selector.register(process.stdout, selectors.EVENT_READ)
        if not selector.select(max(0, until - time.perf_counter())):
            raise TimeoutError('no startup response')
    data = process.stdout.readline()
    if not data:
        raise RuntimeError('process stopped before readiness')
    return data


def measure(cwd, binary, name, env, lock=None):
    delivered = lock is not None
    if lock is None:
        lock = cwd / 'project.lock.json'
        lock.write_text(run(cwd, binary, '--project-lock', cwd / 'veyndo.json'))
    selected = json.loads(lock.read_text())['lock']['selected']
    started = time.perf_counter()
    until = started + 30
    with subprocess.Popen([binary, '--serve-project', lock], cwd=cwd, env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, bufsize=0) as child:
        try:
            if name in ('single', 'pair'):
                call = {'name': 'pricing.quantity', 'input': {'unitMinor': 100, 'quantity': 1, 'scale': 2, 'taxBps': 0}}
                child.stdin.write(json.dumps(call).encode() + b'\n')
                assert json.loads(line(child, until))['result']['totalMinor'] == 100
                probe = 'first local result'
            else:
                while True:
                    message = line(child, until).decode()
                    if message.startswith('veyndo listening on http://127.0.0.1:'):
                        break
                with urllib.request.urlopen(message.split()[-1] + '/health', timeout=5) as response:
                    assert response.status == 200
                probe = 'first HTTP health'
            elapsed = time.perf_counter() - started
            # wait4's maximum may include the Python parent's address space before exec.
            ready_rss = None
            if delivered and sys.platform == 'linux':
                status = Path(f'/proc/{child.pid}/status')
                if status.is_file():
                    ready_rss = next((int(row.split()[1]) for row in status.read_text().splitlines()
                                      if row.startswith('VmRSS:')), None)
        finally:
            child.stdin.close()
            if name in ('empty', 'commerce'):
                try:
                    os.kill(child.pid, 15)
                except ProcessLookupError:
                    pass
            until = time.perf_counter() + 15
            while True:
                pid, status, usage = os.wait4(child.pid, os.WNOHANG)
                if pid:
                    child.returncode = os.waitstatus_to_exitcode(status)
                    break
                if time.perf_counter() > until:
                    child.kill()
                    raise TimeoutError('server did not stop')
                time.sleep(.01)
            peak = usage.ru_maxrss // (1024 if sys.platform == 'darwin' else 1)
        assert child.returncode == 0
    memory = {'readyRssKiB': ready_rss} if delivered else {'peakRssKiB': peak}
    return dict(project=name, binaryBytes=binary.stat().st_size, startupMs=round(elapsed * 1000, 2),
                probe=probe, **memory, **{k: len(v) for k, v in selected.items()
                if k in ('migrationFiles', 'operations', 'modules', 'tables')})


def standalone(cwd, name, expected, samples):
    """Time the installed program with its delivered lock, outside the build and verification steps."""
    out = cwd / name
    builder = [sys.executable, ROOT / 'scripts/build_project.py']
    pin = json.loads(subprocess.check_output([*builder, cwd / 'veyndo.json', out]))['artifactSha256']
    binary, lock = out / 'veyndo', out / 'project.lock.json'

    def verify():
        subprocess.run([*builder, '--verify-sha256', pin, out], check=True, stdout=subprocess.DEVNULL)
        compiled = sorted(json.loads(run(out, binary, '--project-catalog')))
        installed = sorted(json.loads(lock.read_text())['lock']['selected']['modules'])
        if compiled != sorted(expected) or installed != compiled:
            raise ValueError(f'{name} does not contain exactly the requested providers')

    verify()
    runs = [measure(out, binary, name, isolated(), lock) for _ in range(samples)]
    verify()
    times = [r['startupMs'] for r in runs]
    rss = [r['readyRssKiB'] for r in runs]
    row = {k: v for k, v in runs[0].items() if k not in ('startupMs', 'readyRssKiB')}
    return dict(row, artifactSha256=pin, providers=sorted(expected), samples=samples,
                startupMsMedian=round(statistics.median(times), 3), startupMsP95=sorted(times)[math.ceil(.95 * samples) - 1],
                startupMsSamples=times, readyRssKiBSamples=rss)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--small-bin', type=Path, default=HOST.parent, help='isolated host and modules directory')
    parser.add_argument('--with-commerce', action='store_true', help='also run the shop against the configured test DB')
    parser.add_argument('--standalone', action='store_true', help='build a separate program for each local selection')
    parser.add_argument('--samples', type=int, help='fresh starts per standalone build (default 20)')
    args = parser.parse_args()
    if args.samples is not None and (not args.standalone or args.samples < 1):
        parser.error('--samples requires --standalone and a positive sample count')
    if args.standalone and args.with_commerce:
        parser.error('Measure the full commerce process separately from standalone builds')
    host = args.small_bin.resolve() / HOST.name
    modules = args.small_bin.resolve() / MODULES.name
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        run(cwd, host, 'init', 'empty')
        expected = []
        rows = [standalone(cwd, 'empty', expected, args.samples or 20) if args.standalone
                else measure(cwd, host, 'empty', isolated())]
        for name, function in [('single', 'pricing.quantity'), ('pair', 'pricing.allocate')]:
            run(cwd, modules, 'add', function)
            expected.append(function)
            rows.append(standalone(cwd, name, expected, args.samples or 20) if args.standalone
                        else measure(cwd, modules, name, isolated()))
        if args.with_commerce:
            (cwd / 'veyndo.json').unlink()
            run(cwd, APP, 'init', 'commerce')
            env = dict(os.environ, BIND_ADDR='127.0.0.1:0', BOOTSTRAP_MODE='serve', PROCESS_ROLE='http', RUST_LOG='error')
            env.pop('VEYNDO_PROJECTS_FILE', None)
            rows.append(measure(cwd, APP, 'commerce', env))
        print(json.dumps(rows, indent=2))


if __name__ == '__main__':
    main()
