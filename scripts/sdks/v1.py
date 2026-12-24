"""API v1 contract and typed v1 clients, rendered from the route table the server embeds (src/api_v1/routes.json).

Development tooling only; called by scripts/sdks/contracts.py (the OpenAPI document) and
scripts/sdks/generate.py (the TypeScript, Python and Rust clients). docs/api-style.md describes the
API; docs/sdks.md#api-v1-clients the clients.
"""
import copy
from dataclasses import dataclass, field
import json
from pathlib import Path

from model import Array, Enum, Json, Map, Nullable, Prim, Struct, camel, pascal, snake, to_type

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / 'src/api_v1/routes.json'
SCHEMA_PREFIX = '#/components/schemas/'
FILTER_TYPES = {'string': 'string', 'csv': 'string', 'list': 'string', 'boolean': 'boolean', 'number': 'number',
                'integer': 'integer'}


def table():
    return json.loads(TABLE.read_text())


def filter_wire(name):
    """`price.gte` -> `filter[price][gte]`; `category` -> `filter[category]`."""
    field_name, _, op = name.partition('.')
    return f'filter[{field_name}]' + (f'[{op}]' if op else '')


def sort_values(route):
    sort = route.get('sort')
    if not sort:
        return []
    if sort.get('style') == 'token':
        return list(sort['values'])
    return [v for name in sort['values'] for v in (name, '-' + name)]


# The OpenAPI document ---------------------------------------------------------------------------
def open_documents():
    """The documents of a `merge_conflict`: what `veyndo_core::document_merge::Met` serializes in a refusal."""
    place = {'type': 'object', 'required': ['pointer', 'kind', 'human', 'ai'], 'properties': {
        'pointer': {'type': 'string'}, 'kind': {'type': 'string', 'enum': ['changed', 'removed', 'restored', 'order']},
        'human': {'description': 'The value a person saved.'}, 'ai': {'description': 'The proposed value.'}}}
    open_document = {'type': 'object', 'required': ['key', 'kind', 'id', 'revision', 'conflicts'], 'properties': {
        'key': {'type': 'string'}, 'kind': {'type': 'string'}, 'id': {'type': 'string'}, 'revision': {'type': 'integer'},
        'conflicts': {'type': 'array', 'items': place}}}
    return {'type': 'array', 'items': open_document, 'description': 'On `merge_conflict`: the documents that wait for a person.'}


def problem_schema():
    entry = {'type': 'object', 'required': ['kind', 'status', 'detail'], 'properties': {
        'kind': {'type': 'string'}, 'status': {'type': 'integer'}, 'detail': {'type': 'string'},
        'retryable': {'type': 'boolean'}, 'pointer': {'type': 'string'}, 'scope': {'type': 'string'},
        'currentRevision': {'type': 'integer'}, 'approval': {'type': 'object', 'additionalProperties': True},
        'documents': open_documents()}}
    return {'type': 'object', 'description': 'RFC 9457 Problem JSON; `errors` keeps every problem the owner reported.',
            'required': ['type', 'title', 'status', 'kind', 'errors'], 'properties': {
                'type': {'type': 'string', 'description': '`urn:veyndo:problem:<kind>`'}, 'title': {'type': 'string'},
                'status': {'type': 'integer'}, 'detail': {'type': 'string'}, 'instance': {'type': 'string'},
                'kind': {'type': 'string'}, 'retryable': {'type': 'boolean'}, 'pointer': {'type': 'string'},
                'scope': {'type': 'string'}, 'currentRevision': {'type': 'integer'},
                'approval': {'type': 'object', 'additionalProperties': True},
                'errors': {'type': 'array', 'items': entry}}}


def query_parameters(route):
    out = []
    lst = route.get('list') if route.get('kind') == 'list' else None
    if lst and lst.get('limit'):
        out.append(('limit', {'type': 'integer', 'minimum': 1, 'maximum': lst.get('maxLimit', 100)}, 'Page size.'))
    if lst and lst.get('cursor'):
        out.append(('cursor', {'type': 'string'}, '`page.nextCursor` of the previous page.'))
    if route.get('search'):
        out.append(('q', {'type': 'string'}, 'Search text.'))
    if route.get('sort'):
        out.append(('sort', {'type': 'string', 'enum': sort_values(route)}, 'Sort field; `-` sorts descending.'))
    for name, rule in route.get('filters', {}).items():
        kind = rule.get('type', 'string')
        hint = ' Comma-separated.' if kind in ('csv', 'list') else ''
        out.append((filter_wire(name), {'type': FILTER_TYPES[kind]}, f'Filter `{name}`.{hint}'))
    if route.get('expand'):
        out.append(('expand', {'type': 'string'}, 'Comma-separated: ' + ', '.join(f'`{e}`' for e in route['expand']) + '.'))
    for name, schema in route.get('query', {}).items():
        out.append((name, {k: v for k, v in schema.items() if k != 'description'}, schema.get('description', '')))
    if route['method'] == 'GET':
        out.append(('fields', {'type': 'string'}, 'Comma-separated top-level members to keep.'))
    return out


def openapi(t=None):
    t = t or table()
    schemas = copy.deepcopy(t['schemas'])
    schemas['V1Problem'] = problem_schema()
    schemas['PageInfo'] = {'type': 'object', 'required': ['nextCursor', 'hasMore'], 'properties': {
        'nextCursor': {'type': ['string', 'null']}, 'hasMore': {'type': 'boolean'}, 'limit': {'type': 'integer'}}}
    headers = t['headers']
    problem = {'application/problem+json': {'schema': {'$ref': SCHEMA_PREFIX + 'V1Problem'}}}
    paths = {}
    for route in t['routes']:
        method = route['method'].lower()
        params = [{'name': p[1:-1], 'in': 'path', 'required': True, 'schema': {'type': 'string'}}
                  for p in route['path'].split('/') if p.startswith('{')]
        for role, header in headers.items():
            needed = role in route.get('requires', [])
            params.append({'name': header['name'], 'in': 'header', 'required': needed, 'schema': {'type': 'string'},
                           'description': f'{header["description"]} Alias: `{header["alias"]}`.'})
        if route['method'] == 'POST':
            params.append({'name': 'Idempotency-Key', 'in': 'header', 'required': True,
                           'schema': {'type': 'string', 'minLength': 8 if route['idempotency']['mode'] == 'field' else 1,
                                      'maxLength': 200}, 'description': 'Unique per intended operation; see docs/api-style.md.'})
        if route.get('ifMatch'):
            params.append({'name': 'If-Match', 'in': 'header', 'required': not route['ifMatch'].get('optional'),
                           'schema': {'type': 'string'}, 'description': f'Strong ETag of `{route["ifMatch"]["field"]}`, for example `"3"`.'})
        if route['method'] == 'GET' and route.get('etag'):
            params.append({'name': 'If-None-Match', 'in': 'header', 'required': False, 'schema': {'type': 'string'}})
        for name, schema, description in query_parameters(route):
            params.append({'name': name, 'in': 'query', 'required': name == 'q' and route.get('searchRequired', False),
                           'schema': schema, **({'description': description} if description else {})})
        name = route.get('response')
        if route.get('kind') == 'list':
            list_name = name + 'Page'
            schemas.setdefault(list_name, {'type': 'object', 'required': ['data', 'page'], 'properties': {
                'data': {'type': 'array', 'items': {'$ref': SCHEMA_PREFIX + name}},
                'page': {'$ref': SCHEMA_PREFIX + 'PageInfo'},
                **{extra: {} for extra in route['list'].get('extras', [])}}})
            name = list_name
        success = {'description': route['summary'], 'headers': {
            'Veyndo-Api-Version': {'schema': {'type': 'string'}}}}
        if name:
            success['content'] = {'application/json': {'schema': {'$ref': SCHEMA_PREFIX + name}}}
        if route.get('etag'):
            success['headers']['ETag'] = {'schema': {'type': 'string'}, 'description': f'Strong ETag of `{route["etag"]}`.'}
        responses = {str(route.get('status', 200)): success}
        if route['method'] == 'GET' and route.get('etag'):
            responses['304'] = {'description': 'Unchanged since If-None-Match.'}
        if route.get('ifMatch'):
            responses['412'] = {'description': 'The resource changed since If-Match.', 'content': problem}
            responses['428'] = {'description': 'If-Match required.', 'content': problem}
        if route['method'] == 'POST' and route['idempotency']['mode'] == 'replay':
            responses['409'] = {'description': 'A request with this Idempotency-Key still runs.', 'content': problem}
            responses['422'] = {'description': 'The Idempotency-Key was used for a different request.', 'content': problem}
        responses['default'] = {'description': 'Problem JSON', 'content': problem}
        operation = {'operationId': camel(route['id'].replace('.', '_')), 'summary': route['summary'],
                     'tags': [route['path'].split('/')[2]], 'parameters': params, 'responses': responses,
                     'x-veyndo-route': route['id'],
                     'x-veyndo-target': f'{route["target"]["method"]} {route["target"]["path"]}'}
        if route.get('request'):
            operation['requestBody'] = {'required': True, 'content': {
                'application/json': {'schema': {'$ref': SCHEMA_PREFIX + route['request']}}}}
        if route.get('concurrency'):
            operation['x-veyndo-concurrency'] = route['concurrency']
        if route.get('deprecated'):
            operation['deprecated'] = True
            operation['x-veyndo-deprecation'] = route['deprecated']
        paths.setdefault(route['path'], {})[method] = operation
    return {'openapi': '3.1.0', 'info': {
        'title': 'Veyndo API v1', 'version': t['version'],
        'description': 'Versioned storefront and merchant API; every route delegates to an existing route. See docs/api-style.md.'},
        'servers': [{'url': '/'}], 'tags': [{'name': 'storefront'}, {'name': 'merchant'}],
        'paths': paths, 'components': {'schemas': schemas, 'securitySchemes': {
            'bearer': {'type': 'http', 'scheme': 'bearer', 'description': 'Personal session or integration key.'}}},
        'security': [{}, {'bearer': []}], 'x-veyndo-headers': headers}


# The client model -------------------------------------------------------------------------------
@dataclass
class Query:
    wire: str       # query parameter name on the wire
    key: str        # name in the SDKs (filters keep their declared name, for example `price.gte`)
    type: object
    filter: bool = False
    csv: bool = False


@dataclass
class V1Route:
    id: str
    name: str
    method: str
    path: str
    summary: str
    params: list
    query: list
    body: object
    response: object
    paged: bool
    etag: str
    if_match: str       # '' | 'required' | 'optional'
    idempotency: str    # '' | replay | header | field
    requires: list


@dataclass
class V1:
    version: str
    headers: dict
    routes: list
    structs: list = field(default_factory=list)


def load():
    t = table()
    schemas, structs, named = t['schemas'], [], {}

    def resolve(ref):
        name = ref.rsplit('/', 1)[1]
        if name not in named:
            named[name] = Json()  # breaks a cycle; replaced below
            named[name] = to_type(schemas[name], name, structs, resolve)
        return named[name]

    for name in schemas:
        resolve(SCHEMA_PREFIX + name)
    page = Struct('PageInfo', [], False)
    page.fields = [model_field('nextCursor', Nullable(Prim('string')), True), model_field('hasMore', Prim('boolean'), True),
                   model_field('limit', Prim('integer'), False)]
    structs.append(page)
    routes = []
    for route in t['routes']:
        query = []
        for wire, schema, _ in query_parameters(route):
            if wire.startswith('filter['):
                name = next(n for n in route['filters'] if filter_wire(n) == wire)
                kind = route['filters'][name].get('type', 'string')
                typ = Array(Prim('string')) if kind in ('csv', 'list') else Prim(FILTER_TYPES[kind])
                query.append(Query(wire, name, typ, filter=True, csv=kind in ('csv', 'list')))
            elif wire == 'sort':
                query.append(Query(wire, wire, Enum(schema['enum'])))
            elif wire == 'expand':
                query.append(Query(wire, wire, Array(Enum(list(route['expand']))), csv=True))
            elif wire == 'fields':
                query.append(Query(wire, wire, Array(Prim('string')), csv=True))
            else:
                query.append(Query(wire, wire, to_type(schema, 'Query', [], resolve)))
        response = resolve(SCHEMA_PREFIX + route['response']) if route.get('response') else None
        routes.append(V1Route(
            route['id'], camel(route['id'].replace('.', '_')), route['method'], route['path'], route['summary'],
            [p[1:-1] for p in route['path'].split('/') if p.startswith('{')], query,
            resolve(SCHEMA_PREFIX + route['request']) if route.get('request') else None, response,
            route.get('kind') == 'list', route.get('etag', ''),
            '' if not route.get('ifMatch') else 'optional' if route['ifMatch'].get('optional') else 'required',
            (route.get('idempotency') or {}).get('mode', ''), route.get('requires', [])))
    names = [s.name for s in structs]
    assert len(names) == len(set(names)), 'Colliding v1 type names: ' + str({n for n in names if names.count(n) > 1})
    return V1(t['version'], t['headers'], routes, structs)


def model_field(key, typ, required):
    from model import Field
    return Field(key, typ, required)


# TypeScript -------------------------------------------------------------------------------------
def typescript(v):
    from typescript import comment, struct, ts_type
    header_names = {role: h['name'] for role, h in v.headers.items()}
    out = ['/** Typed client of the versioned API under /v1 (docs/api-style.md). Generated by scripts/sdks/v1.py from src/api_v1/routes.json; do not edit. */',
           'import { Transport, type JsonValue } from "./runtime.ts";', '',
           f'/** Version of the v1 route table the client was generated from. */', f'export const apiVersion = {json.dumps(v.version)};',
           '/** v1 header names by role (owner decision; one table in src/api_v1/routes.json). */',
           f'export const v1Headers = {json.dumps(header_names)} as const;', '']
    for s in v.structs:
        out += [struct(s), '']
    out += ['/** One page of a v1 list. */', 'export interface Page<T> {', '  data: T[];', '  page: PageInfo;', '  [key: string]: unknown;', '}', '',
            '/** Per-call options: cart context, customer session, idempotency key and revision preconditions. */',
            'export interface V1Options {', '  /** Cart context token, sent as the v1 context header. */', '  context?: string;',
            '  /** Customer session token, sent as the v1 customer header. */', '  customer?: string;',
            '  /** Idempotency-Key of a POST; a random UUID when absent. Reuse it only to retry the same request. */', '  idempotencyKey?: string;',
            '  /** Expected revision (the resource ETag); sent as a strong If-Match. */', '  ifMatch?: number | string;',
            '  /** Revision already held; a read then fails with status 304 while unchanged. */', '  ifNoneMatch?: number | string;',
            '  headers?: Record<string, string>;', '  signal?: AbortSignal;', '}', '',
            'type QueryValue = string | number | boolean | Array<string> | undefined;', '',
            'function strong(value: number | string): string {', '  const text = String(value);', '  return text.startsWith(\'"\') ? text : `"${text}"`;', '}', '']
    for r in v.routes:
        if r.query:
            out.append(f'/** Query of `{r.method} {r.path}`. */')
            out.append(f'export interface {pascal(r.name)}Query {{')
            for q in r.query:
                out.append(f'  {json.dumps(q.key)}?: {ts_type(q.type)};')
            out += ['}', '']
    out += ['/** The v1 API with the client\'s shop, channel and credential; header names come from the v1 table. */',
            'export class V1Api {', '  readonly #transport: Transport;',
            '  constructor(transport: Transport) {', '    const o = transport.options;', '    const headers: Record<string, string> = { ...o.headers };',
            f'    if (o.tenant) headers[v1Headers.shop] = o.tenant;', f'    if (o.salesChannel) headers[v1Headers.channel] = o.salesChannel;',
            f'    if (o.contextToken) headers[v1Headers.context] = o.contextToken;',
            '    this.#transport = new Transport({ ...o, tenant: undefined, salesChannel: undefined, contextToken: undefined, headers });', '  }',
            '  async #send(method: string, path: string, params: Record<string, string>, query: Record<string, QueryValue>,',
            '    filters: ReadonlyArray<string>, body: unknown, options: V1Options): Promise<JsonValue> {',
            '    const wire: Record<string, string> = {};', '    for (const [key, value] of Object.entries(query)) {',
            '      if (value === undefined) continue;', '      const name = filters.includes(key) ? `filter[${key.replace(".", "][")}]` : key;',
            '      wire[name] = Array.isArray(value) ? value.join(",") : String(value);', '    }',
            '    const headers: Record<string, string> = { ...options.headers };',
            '    if (options.context) headers[v1Headers.context] = options.context;',
            '    if (options.customer) headers[v1Headers.customer] = options.customer;',
            '    if (method === "POST") headers["idempotency-key"] = options.idempotencyKey ?? crypto.randomUUID();',
            '    if (options.ifMatch !== undefined) headers["if-match"] = strong(options.ifMatch);',
            '    if (options.ifNoneMatch !== undefined) headers["if-none-match"] = strong(options.ifNoneMatch);',
            '    return this.#transport.request(method, path, params, { query: wire, body, headers, signal: options.signal });', '  }']
    for r in v.routes:
        result = 'void' if r.response is None else (f'Page<{ts_type(r.response)}>' if r.paged else ts_type(r.response))
        args, call_params = [], '{}'
        if r.params:
            args.append('params: { ' + '; '.join(f'{p}: string' for p in r.params) + ' }')
            call_params = 'params'
        if r.body is not None:
            args.append(f'body: {ts_type(r.body)}')
        if r.query:
            args.append(f'query: {pascal(r.name)}Query = {{}}')
        args.append('options: V1Options = {}')
        filters = json.dumps([q.key for q in r.query if q.filter])
        notes = []
        if r.if_match:
            notes.append(f'If-Match {r.if_match}')
        if r.etag:
            notes.append(f'ETag `{r.etag}`')
        lines = [f'  /** `{r.method} {r.path}`: {comment(r.summary)}' + (f' ({", ".join(notes)})' if notes else '') + ' */',
                 f'  async {r.name}({", ".join(args)}): Promise<{result}> {{',
                 f'    const value = await this.#send({json.dumps(r.method)}, {json.dumps(r.path)}, {call_params}, '
                 f'{"query as unknown as Record<string, QueryValue>" if r.query else "{}"}, {filters}, {"body" if r.body is not None else "undefined"}, options);']
        lines.append('    return;' if r.response is None else f'    return value as unknown as {result};')
        lines.append('  }')
        out += lines
    out.append('}')
    return {'sdks/typescript/src/v1.ts': '\n'.join(out) + '\n'}


# Python -----------------------------------------------------------------------------------------
def python(v):
    from python import py_type, struct
    out = ['"""Typed client of the versioned API under /v1 (docs/api-style.md). Generated by scripts/sdks/v1.py from src/api_v1/routes.json; do not edit."""',
           'from __future__ import annotations', '', 'from dataclasses import MISSING, dataclass, field, fields, is_dataclass',
           'import sys', 'import typing', 'from typing import Any, Generic, Literal, Optional, TypeVar', 'import uuid', '',
           'from .runtime import Transport, encode', '',
           f'API_VERSION = {json.dumps(v.version)}',
           '#: v1 header names by role (owner decision; one table in src/api_v1/routes.json).',
           f'V1_HEADERS = {json.dumps({role: h["name"] for role, h in v.headers.items()})}', '']
    for s in v.structs:
        out += ['', struct(s).replace('tool contract', 'v1 contract'), '']
    out += ['', 'T = TypeVar("T")', '', '', '@dataclass', 'class Page(Generic[T]):', '    """One page of a v1 list."""',
            '    data: list[T]', '    page: PageInfo', '    extra: dict[str, Any] = field(default_factory=dict)', '', '',
            'def decode(kind: Any, value: Any) -> Any:', '    """JSON values -> the generated dataclasses (unknown members go to `extra`)."""',
            '    if value is None or kind is Any:', '        return value',
            '    origin, args = typing.get_origin(kind), typing.get_args(kind)',
            '    if origin is typing.Union:', '        inner = [a for a in args if a is not type(None)]',
            '        return decode(inner[0], value) if len(inner) == 1 else value',
            '    if origin is list:', '        return [decode(args[0], item) for item in value]',
            '    if origin is dict:', '        return {k: decode(args[1], item) for k, item in value.items()}',
            '    if origin is Literal or not (isinstance(kind, type) and is_dataclass(kind)) or not isinstance(value, dict):',
            '        return value', '    hints = typing.get_type_hints(kind, vars(sys.modules[__name__]))', '    known, extra = {}, None',
            '    for f in fields(kind):', '        if f.metadata.get("extra"):', '            extra = f.name', '            continue',
            '        key = f.metadata.get("json", f.name)', '        if key in value:', '            known[f.name] = decode(hints[f.name], value[key])',
            '        elif f.default is MISSING and f.default_factory is MISSING:',
            '            known[f.name] = None  # left out by `fields` selection',
            '    taken = {f.metadata.get("json", f.name) for f in fields(kind)}',
            '    if extra:', '        known[extra] = {k: item for k, item in value.items() if k not in taken}',
            '    return kind(**known)', '', '',
            'def _page(item: Any, value: Any) -> Page[Any]:',
            '    rest = {k: v for k, v in value.items() if k not in ("data", "page")}',
            '    return Page([decode(item, i) for i in value["data"]], decode(PageInfo, value["page"]), rest)', '', '',
            'def _strong(value: Any) -> str:', '    text = str(value)', '    return text if text.startswith(\'"\') else f\'"{text}"\'', '', '',
            'class V1Api:', '    """The v1 API with the client\'s shop, channel and credential; header names come from the v1 table."""', '',
            '    def __init__(self, transport: Transport):', '        o = transport.options()', '        headers = dict(o["headers"])',
            '        for role, value in (("shop", o["tenant"]), ("channel", o["sales_channel"]), ("context", o["context_token"])):',
            '            if value:', '                headers[V1_HEADERS[role]] = value',
            '        self.transport = Transport(transport.base_url, auth=o["auth"], headers=headers, timeout=o["timeout"])', '',
            '    def _send(self, method: str, path: str, params: dict[str, str], query: dict[str, Any], filters: tuple[str, ...],',
            '              body: Any, context: Optional[str], customer: Optional[str], idempotency_key: Optional[str],',
            '              if_match: Any, if_none_match: Any) -> Any:', '        wire: dict[str, Any] = {}', '        for key, value in query.items():',
            '            if value is None:', '                continue',
            '            name = "filter[" + key.replace(".", "][") + "]" if key in filters else key',
            '            wire[name] = ",".join(value) if isinstance(value, (list, tuple)) else value',
            '        headers: dict[str, str] = {}', '        if context:', '            headers[V1_HEADERS["context"]] = context',
            '        if customer:', '            headers[V1_HEADERS["customer"]] = customer',
            '        if method == "POST":', '            headers["Idempotency-Key"] = idempotency_key or str(uuid.uuid4())',
            '        if if_match is not None:', '            headers["If-Match"] = _strong(if_match)',
            '        if if_none_match is not None:', '            headers["If-None-Match"] = _strong(if_none_match)',
            '        return self.transport.request(method, path, params, body=None if body is None else encode(body), query=wire, headers=headers)']
    for r in v.routes:
        args = [f'{snake(p)}: str' for p in r.params]
        if r.body is not None:
            args.append(f'body: {py_type(r.body)}')
        star = ['*']
        for q in r.query:
            star.append(f'{"filter_" + snake(q.key.replace(".", "_")) if q.filter else snake(q.key)}: Optional[{py_type(q.type)}] = None')
        star += ['context: Optional[str] = None', 'customer: Optional[str] = None', 'idempotency_key: Optional[str] = None',
                 'if_match: Optional[int | str] = None', 'if_none_match: Optional[int | str] = None']
        result = 'None' if r.response is None else (f'Page[{py_type(r.response)}]' if r.paged else py_type(r.response))
        query = '{' + ', '.join(f'{json.dumps(q.key)}: {"filter_" + snake(q.key.replace(".", "_")) if q.filter else snake(q.key)}' for q in r.query) + '}'
        params = '{' + ', '.join(f'{json.dumps(p)}: {snake(p)}' for p in r.params) + '}'
        filters = '(' + ''.join(f'{json.dumps(q.key)}, ' for q in r.query if q.filter) + ')'
        out += ['', f'    def {snake(r.name)}(self, {", ".join(args + star)}) -> {result}:',
                f'        """`{r.method} {r.path}`: {r.summary}"""',
                f'        value = self._send({json.dumps(r.method)}, {json.dumps(r.path)}, {params}, {query}, {filters}, '
                f'{"body" if r.body is not None else "None"}, context, customer, idempotency_key, if_match, if_none_match)']
        if r.response is None:
            out.append('        del value')
        elif r.paged:
            out.append(f'        return _page({py_type(r.response)}, value)')
        else:
            out.append(f'        return decode({py_type(r.response)}, value)')
    return {'sdks/python/veyndo_sdk/v1.py': '\n'.join(out) + '\n'}


def rust_query(q):
    name = snake(q.key.replace('.', '_'))
    return 'filter_' + name if q.filter else name


# Rust -------------------------------------------------------------------------------------------
def rust(v):
    from rust import doc, rs_type, struct
    out = ['//! Typed client of the versioned API under /v1 (docs/api-style.md). Generated by scripts/sdks/v1.py from src/api_v1/routes.json; do not edit.',
           'use crate::runtime::{Client, Error, RequestOptions};', 'use reqwest::Method as Http;', 'use serde::de::DeserializeOwned;',
           'use serde::{Deserialize, Serialize};', 'use serde_json::Value;', 'use std::collections::BTreeMap;',
           'use std::sync::atomic::{AtomicU64, Ordering};', '',
           '/// Version of the v1 route table the client was generated from.', f'pub const API_VERSION: &str = {json.dumps(v.version)};',
           '/// v1 header names by role (owner decision; one table in src/api_v1/routes.json).']
    for role, h in v.headers.items():
        out.append(f'pub const {snake(role).upper()}_HEADER: &str = {json.dumps(h["name"])};')
    out.append('')
    for s in v.structs:
        out += [struct(s, f'Part of the v1 contract (`{s.name}`).'), '']
    out += ['/// One page of a v1 list.', '#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]', 'pub struct Page<T> {',
            '    /// The items.', '    pub data: Vec<T>,', '    /// Cursor of the next page.', '    pub page: PageInfo,',
            '    /// Extra list members such as `revision`.', '    #[serde(flatten)]', '    pub extra: BTreeMap<String, Value>,', '}', '',
            '/// Per-call options: cart context, customer session, idempotency key and revision preconditions.',
            '#[derive(Clone, Debug, Default)]', 'pub struct V1Options {', '    /// Cart context token.', '    pub context: Option<String>,',
            '    /// Customer session token.', '    pub customer: Option<String>,',
            '    /// Idempotency-Key of a POST; generated when absent. Reuse it only to retry the same request.',
            '    pub idempotency_key: Option<String>,', '    /// Expected revision (the resource ETag), sent as a strong If-Match.',
            '    pub if_match: Option<i64>,', '    /// Revision already held; a read then fails with status 304 while unchanged.',
            '    pub if_none_match: Option<i64>,', '}', '',
            'static KEYS: AtomicU64 = AtomicU64::new(0);', '',
            'fn fresh_key() -> String {', '    let nanos = std::time::SystemTime::now()',
            '        .duration_since(std::time::UNIX_EPOCH)', '        .map_or(0, |d| d.as_nanos());',
            '    format!("{nanos:x}-{:x}-{:x}", std::process::id(), KEYS.fetch_add(1, Ordering::Relaxed))', '}', '']
    for r in v.routes:
        if not r.query:
            continue
        out += [f'/// Query of `{r.method} {r.path}`.', '#[derive(Clone, Debug, Default)]', f'pub struct {pascal(r.name)}Query {{']
        for q in r.query:
            out += [f'    /// `{q.wire}`', f'    pub {rust_query(q)}: Option<{rs_type(q.type)}>,']
        out += ['}', '', f'impl {pascal(r.name)}Query {{', '    fn pairs(&self) -> Vec<(String, String)> {',
                '        let mut out = Vec::new();']
        for q in r.query:
            name = rust_query(q)
            value = 'value.join(",")' if isinstance(q.type, Array) else 'value.to_string()'
            out += [f'        if let Some(value) = &self.{name} {{', f'            out.push(({json.dumps(q.wire)}.to_string(), {value}));', '        }']
        out += ['        out', '    }', '}', '']
    out += ['/// The v1 API with the client\'s shop, channel and credential; header names come from the v1 table.', '#[derive(Debug)]',
            'pub struct V1Api {', '    client: Client,', '}', '', 'impl V1Api {',
            '    /// The v1 API over a copy of `client` that sends the v1 header names.', '    pub fn new(client: &Client) -> Self {',
            '        let client = client.with(|o| {', '            for (name, value) in [',
            '                (SHOP_HEADER, o.tenant.take()),', '                (CHANNEL_HEADER, o.sales_channel.take()),',
            '                (CONTEXT_HEADER, o.context_token.take()),', '            ] {', '                if let Some(value) = value {',
            '                    o.headers.push((name.to_string(), value));', '                }', '            }', '        });',
            '        Self { client }', '    }', '',
            '    async fn send<T: DeserializeOwned>(', '        &self,', '        method: Http,', '        path: &str,',
            '        params: &[(&str, &str)],', '        query: Vec<(String, String)>,', '        body: Option<Value>,', '        options: V1Options,',
            '    ) -> Result<T, Error> {', '        let mut headers = Vec::new();', '        if let Some(value) = options.context {',
            '            headers.push((CONTEXT_HEADER.to_string(), value));', '        }', '        if let Some(value) = options.customer {',
            '            headers.push((CUSTOMER_HEADER.to_string(), value));', '        }', '        if method == Http::POST {',
            '            headers.push(("idempotency-key".to_string(), options.idempotency_key.unwrap_or_else(fresh_key)));', '        }',
            '        if let Some(revision) = options.if_match {', '            headers.push(("if-match".to_string(), format!("\\"{revision}\\"")));', '        }',
            '        if let Some(revision) = options.if_none_match {', '            headers.push(("if-none-match".to_string(), format!("\\"{revision}\\"")));', '        }',
            '        let request = RequestOptions { body, query, headers };',
            '        let value = self.client.request(method, path, params, request).await?;',
            '        serde_json::from_value(value).map_err(|error| Error::Decode(error.to_string()))', '    }']
    for r in v.routes:
        args = ''.join(f', {snake(p)}: &str' for p in r.params)
        if r.body is not None:
            args += f', body: &{rs_type(r.body)}'
        if r.query:
            args += f', query: &{pascal(r.name)}Query'
        result = 'Value' if r.response is None else (f'Page<{rs_type(r.response)}>' if r.paged else rs_type(r.response))
        params = '&[' + ', '.join(f'({json.dumps(p)}, {snake(p)})' for p in r.params) + ']'
        body = 'Some(serde_json::to_value(body).map_err(|error| Error::Decode(error.to_string()))?)' if r.body is not None else 'None'
        out += [f'    /// `{r.method} {r.path}`: {doc(r.summary)}',
                f'    pub async fn {snake(r.name)}(&self{args}, options: V1Options) -> Result<{result}, Error> {{',
                f'        self.send(Http::{r.method}, {json.dumps(r.path)}, {params}, {"query.pairs()" if r.query else "Vec::new()"}, {body}, options)',
                '            .await', '    }']
    out += ['}', '', 'impl Client {', '    /// The versioned API under /v1 (docs/api-style.md).', '    pub fn v1(&self) -> V1Api {', '        V1Api::new(self)', '    }', '}']
    return {'sdks/rust/src/v1.rs': '\n'.join(out) + '\n'}
