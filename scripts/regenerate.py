#!/usr/bin/env python3
"""Regenerate every derived file in dependency order; development and docs-build tool only.

Run it before pushing a change that touches Rust sources, contracts or routes, so per-change CI
never fails on a stale generated file. It never records a source review: `scripts/formal.py
--record-review` stays a deliberate step for changed reviewed inputs.

    python3 scripts/regenerate.py               all derived files (needs node for the route catalogue)
    python3 scripts/regenerate.py --pages-only  only the handbook pages with repository-wide totals
"""
import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

# Pages whose totals change with every merged change; the handbook build regenerates them.
PAGES = [
    ['scripts/formal/domain_inventory.py', '--write'],
    ['scripts/formal/coverage_page.py'],
]
# Generated sources and references, in dependency order: routes feed the contracts and SDKs, contracts feed
# the reference, and the inventory lists whatever the others wrote.
SOURCES = [
    ['scripts/api_catalogue.py'],
    ['scripts/sdks/generate.py'],
    ['scripts/api_reference.py'],
]
INVENTORY = [['scripts/testing/source_inventory.py', '--write']]


def run(steps):
    for step in steps:
        print('==', ' '.join(step), flush=True)
        subprocess.run([sys.executable, *step], cwd=ROOT, check=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--pages-only', action='store_true', help='only the pages with repository-wide totals')
    args = parser.parse_args(argv)
    run(PAGES if args.pages_only else SOURCES + PAGES + INVENTORY)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
