#!/usr/bin/env python3
"""Compiled contract pre-check: build the server and the host programs, compare every generated contract with its registry and run the project tests.

Run it after a change to `src/capabilities/`, `src/project/`, `crates/host/` or `contracts/`,
before pushing. Verify prototype runs the same three steps for pushes and pull requests whose
diff touches those paths (`ci_scope.CONTRACT_SOURCES`). Needs Rust, Node and
`npm ci` in `frontend/`; no database or service.
"""
import re
import subprocess
import sys
import time

from runtime import ROOT

# The profile check also starts the shared host and the module catalogue as processes of their own.
PROGRAMS = ('veyndo', 'veyndo-host', 'veyndo-modules')
BUILD = ['cargo', 'build', '--locked', *(part for name in PROGRAMS for part in ('-p', name, '--bin', name))]
# Includes scripts/testing/project_profiles.py against src/project/catalog.json.
CONTRACTS = [sys.executable, 'scripts/testing/operation_contracts.py', '--check']
PROJECT_TESTS = ['cargo', 'test', '--locked', '-p', 'veyndo', '--bin', 'veyndo', 'project::']


def step(name, command, capture=False):
    started = time.monotonic()
    print('START', name, flush=True)
    result = subprocess.run(command, cwd=ROOT, text=True, stdout=subprocess.PIPE if capture else None)
    if capture:
        print(result.stdout, end='', flush=True)
    if result.returncode:
        raise SystemExit(f'FAIL {name}: {" ".join(command)}')
    print(f'PASS {name} in {time.monotonic() - started:.0f} s', flush=True)
    return result.stdout


def passed_tests(output):
    """Tests that ran and passed; a filter that matches nothing also exits 0."""
    return sum(int(n) for n in re.findall(r'^test result: ok\. (\d+) passed', output, re.M))


def main():
    step('server and host build', BUILD)
    step('generated contracts match the compiled registry', CONTRACTS)
    count = passed_tests(step('project tests', PROJECT_TESTS, capture=True))
    if not count:
        raise SystemExit('FAIL project tests: the filter project:: matched no test')
    print(f'PASS compiled contract pre-check ({count} project tests)')


if __name__ == '__main__':
    main()
