#!/usr/bin/env python3
"""Measure isolated project installations. The optional commerce run requires a migrated test DB."""
import argparse
import json
import os
from pathlib import Path
import selectors
import subprocess
import sys
import tempfile
import time
import urllib.request

from host_process import APP, HOST, MODULES, isolated, run


def line(process, until):
    with selectors.DefaultSelector() as selector:
        selector.register(process.stdout, selectors.EVENT_READ)
        if not selector.select(max(0, until - time.perf_counter())):
            raise TimeoutError('no startup response')
    data = process.stdout.readline()
    if not data:
        raise RuntimeError('process stopped before readiness')
    return data


def measure(cwd, binary, name, env):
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
    return dict(project=name, binaryBytes=binary.stat().st_size, startupMs=round(elapsed * 1000, 2),
                probe=probe, peakRssKiB=peak, **{k: len(v) for k, v in selected.items()
                if k in ('migrationFiles', 'operations', 'modules', 'tables')})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--small-bin', type=Path, default=HOST.parent, help='isolated host and modules directory')
    parser.add_argument('--with-commerce', action='store_true', help='also run the shop against the configured test DB')
    args = parser.parse_args()
    host = args.small_bin.resolve() / HOST.name
    modules = args.small_bin.resolve() / MODULES.name
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp)
        run(cwd, host, 'init', 'empty')
        rows = [measure(cwd, host, 'empty', isolated())]
        for name, function in [('single', 'pricing.quantity'), ('pair', 'pricing.allocate')]:
            run(cwd, modules, 'add', function)
            rows.append(measure(cwd, modules, name, isolated()))
        if args.with_commerce:
            (cwd / 'veyndo.json').unlink()
            run(cwd, APP, 'init', 'commerce')
            env = dict(os.environ, BIND_ADDR='127.0.0.1:0', BOOTSTRAP_MODE='serve', PROCESS_ROLE='http', RUST_LOG='error')
            env.pop('VEYNDO_PROJECTS_FILE', None)
            rows.append(measure(cwd, APP, 'commerce', env))
        print(json.dumps(rows, indent=2))


if __name__ == '__main__':
    main()
