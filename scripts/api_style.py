#!/usr/bin/env python3
"""Lint the API v1 route table (src/api_v1/routes.json) against docs/api-style.md.

Checks paths, methods, idempotency, revision rules, list shapes, schemas, the existing route each
v1 route delegates to, the header table and the deprecation policy; then proves with negative
controls that every rule rejects a route that breaks it. Runs in scripts/structure.py."""
import copy
import datetime
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TABLE = ROOT / 'src/api_v1/routes.json'
ROUTES_TS = ROOT / 'frontend/src/kit/api/generated/routes.ts'
AREAS = ('storefront', 'merchant')
SEGMENT = re.compile(r'^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$')
PARAMETER = re.compile(r'^\{[a-z][a-zA-Z0-9]*\}$')
# Operations are resources (a transition, a session); a verb in a path is refused.
VERBS = {'get', 'list', 'create', 'update', 'delete', 'remove', 'add', 'set', 'cancel', 'approve', 'refund',
         'send', 'run', 'execute', 'do', 'login', 'logout', 'register', 'checkout-now', 'place', 'save', 'edit'}
# Singular nouns that name a collection-like read without being one.
SINGULAR_LISTS = {'search'}
METHODS = {'GET', 'POST', 'PUT', 'DELETE'}
KINDS = {'read', 'list', 'create', 'update', 'delete', 'action'}
MODES = {'replay', 'header', 'field'}
NOTICE = datetime.timedelta(days=365)
# A failure the adapter states itself: the status and the kind next to it.
ADAPTER_KIND = re.compile(r'StatusCode::[A-Z_]+,\s*"([a-z_]+)"')
GUIDE = (ROOT / 'docs/api-style.md').read_text()
GUIDE_LINK = re.compile(r'docs/api-style\.md#([\w-]+)')
RAW_ROUTE = re.compile(r'\.(?:secure_)?route\(\s*"/v1')


def routes_ts():
    """`METHOD /path` of every existing route, with path parameters normalised."""
    keys = re.findall(r'^\s*"([A-Z]+ /[^"]*)":', ROUTES_TS.read_text(), re.M)
    return {normal(key) for key in keys}


def guide_kinds():
    """The problem kinds a client can read about."""
    return set(re.findall(r'`([a-z_]+)`', GUIDE.split('\n## Errors: Problem JSON\n')[1].split('\n## ')[0]))


def guide_anchors():
    titles = re.findall(r'^#+ (.+)$', GUIDE, re.M)
    return {re.sub(r'\s+', '-', re.sub(r'[^\w\s-]', '', title.lower()).strip()) for title in titles}


def normal(key):
    return re.sub(r'\{[^}]+\}', '{}', key)


def rust_sources():
    return {str(p.relative_to(ROOT)): p.read_text() for p in (ROOT / 'src').rglob('*.rs')}


def refs(value):
    if isinstance(value, dict):
        if isinstance(value.get('$ref'), str):
            yield value['$ref']
        for member in value.values():
            yield from refs(member)
    elif isinstance(value, list):
        for member in value:
            yield from refs(member)


def date(text):
    return datetime.date.fromisoformat(str(text))


def findings(table, existing, sources):
    problems = []
    schemas = table.get('schemas', {})
    headers = table.get('headers', {})
    if not re.fullmatch(r'\d+\.\d+\.\d+', str(table.get('version', ''))):
        problems.append('version must be semantic (MAJOR.MINOR.PATCH)')
    for role, header in sorted(headers.items()):
        if not str(header.get('name', '')).startswith('Veyndo-'):
            problems.append(f'header {role}: the v1 name starts with Veyndo-')
        if not header.get('alias'):
            problems.append(f'header {role}: keep the older header as alias')
    seen = set()
    for route in table.get('routes', []):
        rid, method, path = route.get('id', '?'), route.get('method'), route.get('path', '')
        where = f'{rid} ({method} {path})'
        if (method, path) in seen:
            problems.append(f'{where}: declared twice')
        seen.add((method, path))
        if not route.get('summary'):
            problems.append(f'{where}: summary required')
        if method not in METHODS:
            problems.append(f'{where}: method must be one of GET, POST, PUT, DELETE')
        if route.get('kind') not in KINDS:
            problems.append(f'{where}: kind must be one of {sorted(KINDS)}')
        segments = path.split('/')[1:]
        if segments[:1] != ['v1'] or len(segments) < 3 or segments[1] not in AREAS:
            problems.append(f'{where}: path must start with /v1/storefront/ or /v1/merchant/')
        elif not rid.startswith(segments[1] + '.'):
            problems.append(f'{where}: id must start with {segments[1]}.')
        for i, segment in enumerate(segments[2:], start=2):
            if segment.startswith('{'):
                if not PARAMETER.match(segment):
                    problems.append(f'{where}: path parameter {segment} must be {{camelCase}}')
                elif not segments[i - 1].endswith('s'):
                    problems.append(f'{where}: the collection before {segment} must be a plural noun')
            elif not SEGMENT.match(segment):
                problems.append(f'{where}: segment {segment} must be lower-case kebab-case')
            elif segment in VERBS:
                problems.append(f'{where}: segment {segment} is a verb; model the action as a resource')
        last = segments[-1] if segments else ''
        if route.get('kind') == 'list':
            if method != 'GET':
                problems.append(f'{where}: a list is read with GET')
            if not (route.get('list') or {}).get('items'):
                problems.append(f'{where}: a list declares list.items for the data/page shape')
            if not last.startswith('{') and not last.endswith('s') and last not in SINGULAR_LISTS:
                problems.append(f'{where}: a list path ends in a plural noun')
        if method == 'POST':
            idempotency = route.get('idempotency') or {}
            if idempotency.get('mode') not in MODES:
                problems.append(f'{where}: every POST declares idempotency (replay, header or field)')
            if idempotency.get('mode') == 'field' and not idempotency.get('field'):
                problems.append(f'{where}: field idempotency names the owner field')
        elif route.get('idempotency'):
            problems.append(f'{where}: only POST takes Idempotency-Key')
        if method in ('PUT', 'DELETE'):
            reason = str(route.get('concurrency') or '')
            if not route.get('ifMatch') and len(reason) < 20:
                problems.append(f'{where}: PUT and DELETE declare ifMatch or a written concurrency reason')
        if route.get('ifMatch') and not (route['ifMatch'] or {}).get('field'):
            problems.append(f'{where}: ifMatch names the owner revision field')
        if method == 'GET' and route.get('ifMatch'):
            problems.append(f'{where}: a read takes If-None-Match, not If-Match')
        for key in ('request', 'response'):
            name = route.get(key)
            if name and name not in schemas:
                problems.append(f'{where}: {key} schema {name} is not declared')
        if method in ('POST', 'PUT') and route.get('input') == 'body' and not route.get('request'):
            problems.append(f'{where}: a body route declares its request schema')
        if not route.get('response') and method != 'DELETE':
            problems.append(f'{where}: response schema required')
        target = route.get('target') or {}
        key = f'{target.get("method")} {target.get("path")}'
        if normal(key) not in existing:
            problems.append(f'{where}: target {key} is not an existing route')
        if path.count('{') != str(target.get('path', '')).count('{'):
            problems.append(f'{where}: path and target take different parameters')
        deprecated = route.get('deprecated')
        if deprecated:
            try:
                if date(deprecated['sunset']) - date(deprecated['since']) < NOTICE:
                    problems.append(f'{where}: sunset must be at least 12 months after since')
            except (KeyError, ValueError):
                problems.append(f'{where}: deprecated needs ISO dates since and sunset')
            if not str(deprecated.get('successor', '')).startswith('/v'):
                problems.append(f'{where}: deprecated names its successor path')
    ids = [r.get('id') for r in table.get('routes', [])]
    for rid in sorted({i for i in ids if ids.count(i) > 1}):
        problems.append(f'{rid}: id declared twice')
    for name in sorted(schemas):
        for ref in refs(schemas[name]):
            if not ref.startswith('#/components/schemas/') or ref.rsplit('/', 1)[1] not in schemas:
                problems.append(f'schema {name}: unresolved {ref}')
    for file, text in sorted(sources.items()):
        if RAW_ROUTE.search(text):
            problems.append(f'{file}: /v1 routes are declared in src/api_v1/routes.json, not with .route')
        if file.startswith('src/api_v1/'):
            problems.extend(f'{file}: problem kind {kind} is not described in docs/api-style.md'
                            for kind in ADAPTER_KIND.findall(text) if kind not in guide_kinds())
            problems.extend(f'{file}: docs/api-style.md has no section #{anchor}'
                            for anchor in GUIDE_LINK.findall(text) if anchor not in guide_anchors())
    return problems


def negative_controls(table, existing, sources):
    """Each broken copy must be refused with the named rule."""
    def broken(change, expected, files=None):
        copied = copy.deepcopy(table)
        change(copied)
        found = findings(copied, existing, files if files is not None else sources)
        assert any(expected in line for line in found), (expected, found[:5])

    def route(t, rid):
        return next(r for r in t['routes'] if r['id'] == rid)

    broken(lambda t: route(t, 'merchant.products.list').update(path='/api/v1/products'), 'path must start')
    broken(lambda t: route(t, 'merchant.products.list').update(path='/v1/merchant/Products'), 'kebab-case')
    broken(lambda t: route(t, 'merchant.orders.notes.create').update(path='/v1/merchant/orders/{orderId}/cancel'),
           'is a verb')
    broken(lambda t: route(t, 'merchant.orders.get').update(path='/v1/merchant/order/{orderId}'), 'plural noun')
    broken(lambda t: route(t, 'merchant.orders.get').update(path='/v1/merchant/orders/{order_id}'), 'camelCase')
    broken(lambda t: route(t, 'merchant.categories.create').pop('idempotency'), 'every POST declares idempotency')
    broken(lambda t: route(t, 'merchant.categories.update').pop('ifMatch'), 'declare ifMatch')
    broken(lambda t: route(t, 'merchant.products.list').update(method='POST', idempotency={'mode': 'replay'}),
           'a list is read with GET')
    broken(lambda t: route(t, 'merchant.products.list').pop('list'), 'list.items')
    broken(lambda t: route(t, 'merchant.products.get').update(response='Nothing'), 'is not declared')
    broken(lambda t: route(t, 'merchant.products.get').update(target={'method': 'GET', 'path': '/api/merchant/nope'}),
           'not an existing route')
    broken(lambda t: route(t, 'merchant.products.get').update(
        target={'method': 'DELETE', 'path': '/api/merchant/products/{id}'}), 'not an existing route')
    broken(lambda t: route(t, 'merchant.products.get').update(
        deprecated={'since': '2027-01-01', 'sunset': '2027-06-01', 'successor': '/v2/merchant/products/{productId}'}),
        'at least 12 months')
    broken(lambda t: t['headers']['shop'].update(name='X-Shop'), 'starts with Veyndo-')
    broken(lambda t: t['routes'].append(copy.deepcopy(route(t, 'merchant.products.get'))), 'declared twice')
    broken(lambda t: t['schemas']['Cart'].update({'$ref': '#/components/schemas/Missing'}), 'unresolved')
    broken(lambda t: None, '/v1 routes are declared in src/api_v1/routes.json',
           {**sources, 'src/rogue.rs': 'Router::new().route("/v1/merchant/x", get(handler))'})
    rogue = 'src/api_v1/rogue.rs'
    broken(lambda t: None, 'problem kind on_holiday',
           {**sources, rogue: 'refusal(StatusCode::SERVICE_UNAVAILABLE, "on_holiday", "closed", true)'})
    broken(lambda t: None, 'has no section #nowhere', {**sources, rogue: '/// See docs/api-style.md#nowhere.'})
    return 19


def main():
    table = json.loads(TABLE.read_text())
    existing, sources = routes_ts(), rust_sources()
    problems = findings(table, existing, sources)
    if problems:
        print('\n'.join(problems), file=sys.stderr)
        raise SystemExit(f'FAIL API v1 style: {len(problems)} problems; see docs/api-style.md')
    controls = negative_controls(table, existing, sources)
    print(f'PASS API v1 style: {len(table["routes"])} routes follow docs/api-style.md; {controls} negative controls rejected')


if __name__ == '__main__':
    main()
