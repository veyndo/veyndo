#!/usr/bin/env python3
"""Does the work a shop server hands out: builds without network, checks in a browser, signed results.

For Glass it builds the experience in a local container without network and opens the exact
digest in Chromium at three sizes. For App Studio it compiles a hook program in the same
container, or opens every view of a build in four languages and three sizes for its interface
review. Each result is signed. It needs Docker with the image `node:24-bookworm-slim` (`GLASS_BUILD_IMAGE` selects
another), `npm ci` in `frontend/` and the browser driver of `scripts/testing/runtime.py`.

`GLASS_QA_SIGNING_KEY` is shared with the server and nobody else; give it in the
environment, never on the command line. Without `--watch` the runner stops when the
queue is empty.
"""
import argparse
import os
import subprocess
import sys

from testing.runtime import ROOT, browser_driver


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--base', default=os.environ.get('BASE_URL'), help='address of the shop server')
    parser.add_argument('--tenant', help='measure only this shop')
    parser.add_argument('--watch', type=int, default=0, metavar='SECONDS', help='keep running and ask again after a pause')
    args = parser.parse_args()
    if not args.base:
        parser.error('--base is required')
    if not os.environ.get('GLASS_QA_SIGNING_KEY'):
        parser.error('GLASS_QA_SIGNING_KEY is not set')
    node, module = browser_driver()
    env = {**os.environ, 'GLASS_QA_BASE': args.base, 'BROWSER_MODULE': module, 'GLASS_QA_WATCH_SECONDS': str(args.watch)}
    if args.tenant:
        env['GLASS_QA_TENANT'] = args.tenant
    return subprocess.run([node, str(ROOT / 'scripts/glass/qa_runner.mjs')], env=env).returncode


if __name__ == '__main__':
    sys.exit(main())
