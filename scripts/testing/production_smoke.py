#!/usr/bin/env python3
"""Read-only production smoke checks: API health and build commit, Store API, Studio and Veyndo Start."""
import argparse
import json
import re
import sys
import time
import urllib.error
import urllib.request

AGENT = 'veyndo-production-smoke/1'


def fetch(url, method='GET', body=None, headers=None, timeout=20):
    """Return (status, text); HTTP errors are answers, not exceptions."""
    data = json.dumps(body).encode() if body is not None else None
    request = urllib.request.Request(url, data=data, method=method,
                                     headers={'User-Agent': AGENT, 'Accept': '*/*', **(headers or {})})
    if data is not None:
        request.add_header('Content-Type', 'application/json')
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            return response.status, response.read().decode('utf-8', 'replace')
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode('utf-8', 'replace')


def health(api):
    status, text = fetch(api + '/health')
    assert status == 200, f'/health answered {status}: {text[:200]}'
    data = json.loads(text)
    assert data.get('status') == 'ok' and data.get('database') == 'postgresql', data
    return data


def check_health(args):
    data = health(args.api)
    commit = data.get('commit')
    if args.expect_commit:
        assert commit, '/health reports no build commit'
        assert args.expect_commit.startswith(commit) or commit.startswith(args.expect_commit), \
            f'/health serves {commit}, expected {args.expect_commit}'
    return f'status ok, version {data.get("version")}, commit {commit or "not reported"}'


def check_profile(args):
    status, text = fetch(args.api + '/.well-known/veyndo')
    assert status == 200, f'profile answered {status}'
    endpoints = json.loads(text).get('endpoints', {})
    assert {'store', 'admin', 'mcp', 'health'} <= set(endpoints), endpoints
    return 'API profile lists store, admin, MCP and health'


def check_store(args):
    # An unknown shop must be a structured 404, proving routing, shop resolution and the database.
    status, text = fetch(args.api + '/store-api/product', 'POST', {'limit': 1},
                         {'x-tenant': 'smoke-unknown-shop-0000000000'})
    assert status == 404 and json.loads(text)['errors'][0]['kind'] == 'not_found', (status, text[:200])
    if not args.demo_shop:
        return 'unknown shop is a structured 404; catalog skipped (no demo shop configured)'
    headers = {'x-tenant': args.demo_shop}
    status, text = fetch(args.api + '/store-api/context', headers=headers)
    assert status == 200, f'demo shop context answered {status}: {text[:200]}'
    status, text = fetch(args.api + '/store-api/product', 'POST', {'limit': 3}, headers)
    assert status == 200, f'demo shop catalog answered {status}: {text[:200]}'
    data = json.loads(text)
    products = data.get('elements', data.get('products', []))
    assert products, f'demo shop catalog is empty: {text[:200]}'
    return f'demo shop {args.demo_shop}: context and {len(products)} catalog products'


def check_spa(url, marker):
    status, text = fetch(url)
    assert status == 200 and marker in text, f'{url} answered {status}'
    scripts = re.findall(r'<script[^>]+src="([^"]+\.js)"', text)
    assert scripts, f'{url} references no application script'
    asset = scripts[0] if scripts[0].startswith('http') else url.rstrip('/') + '/' + scripts[0].lstrip('/')
    status, body = fetch(asset)
    assert status == 200 and len(body) > 1000, f'{asset} answered {status} ({len(body)} bytes)'
    return asset


def check_studio(args):
    asset = check_spa(args.studio, '<div id="root">')
    # The sign-in API answers an anonymous session read without a server error.
    status, text = fetch(args.api + '/api/auth/session')
    assert status in (401, 403), f'/api/auth/session answered {status}: {text[:200]}'
    return f'login page and {asset.rsplit("/", 1)[-1]} load; anonymous session read is {status}'


def check_start(args):
    asset = check_spa(args.start, '<div id="root">')
    return f'start page and {asset.rsplit("/", 1)[-1]} load'


CHECKS = {'health': check_health, 'api-profile': check_profile, 'store-api': check_store,
          'studio-login': check_studio, 'start': check_start}


def wait_for(args):
    """Wait until /health serves the expected commit (the Northflank release takes ~15 minutes)."""
    deadline = time.time() + args.wait * 60
    while True:
        try:
            commit = health(args.api).get('commit')
        except (AssertionError, OSError, ValueError) as error:
            commit = f'unavailable ({error})'
        if commit and isinstance(commit, str) and args.expect_commit.startswith(commit[:40]) and len(commit) >= 7:
            print(f'Release {commit} is serving', flush=True)
            return
        if time.time() > deadline:
            sys.exit(f'FAILED 1 suites: release (after {args.wait} minutes /health serves {commit}, '
                     f'expected {args.expect_commit})')
        print(f'Waiting for {args.expect_commit[:12]}; /health serves {commit}', flush=True)
        time.sleep(30)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--api', default='https://api.veyndo.ai')
    parser.add_argument('--studio', default='https://app.veyndo.ai/')
    parser.add_argument('--start', default='https://start.veyndo.ai/')
    parser.add_argument('--demo-shop', default='', help='public shop ID whose catalog must be non-empty')
    parser.add_argument('--expect-commit', default='', help='require /health to report this commit')
    parser.add_argument('--wait', type=int, default=0, help='minutes to wait for --expect-commit first')
    parser.add_argument('--retry-after', type=int, default=60, help='seconds before retrying a failed check once')
    parser.add_argument('--summary', default='')
    args = parser.parse_args()
    for url in ('api', 'studio', 'start'):
        assert getattr(args, url).startswith('https://'), f'--{url} must be https'
    args.api = args.api.rstrip('/')
    if args.wait and args.expect_commit:
        wait_for(args)
    failed, lines = [], ['| Check | Result |', '| --- | --- |']
    for name, check in CHECKS.items():
        try:
            try:
                result = check(args)
            except Exception as first:  # a rolling deploy may briefly answer 502: retry once
                print(f'RETRY {name} in {args.retry_after}s: {first}', flush=True)
                time.sleep(args.retry_after)
                result = check(args)
            print(f'PASS {name}: {result}', flush=True)
            lines.append(f'| {name} | ✅ {result} |')
        except Exception as error:  # every check reports, one failure must not hide the others
            failed.append(name)
            print(f'FAIL {name}: {error}', flush=True)
            lines.append(f'| {name} | ❌ {str(error)[:300]} |')
    if args.summary:
        with open(args.summary, 'a') as handle:
            handle.write('## Production smoke (read-only)\n\n' + '\n'.join(lines) + '\n')
    if failed:
        sys.exit(f'FAILED {len(failed)} suites: ' + ', '.join(failed))
    print('PASS production smoke: every read-only check passed')


if __name__ == '__main__':
    main()
