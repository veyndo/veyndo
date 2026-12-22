#!/usr/bin/env python3
"""Bind component declarations to measured dependencies, ports, events, UI, HTTP and native operations."""
import argparse
import copy
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

import components
import component_mirrors
import component_releases
from sdks import contracts

ROOT = components.ROOT
CATALOG = ROOT / 'src/project/catalog.json'
REPORT = ROOT / 'docs/module-contracts.md'
KINDS = ('required', 'optional', 'projection', 'host')
# Interface languages a native capability title must carry; other languages may follow.
TITLES = {'en', 'de', 'es', 'fr'}
CAPABILITY = {'title', 'pattern', 'states', 'initialState', 'primaryOperation', 'transitions'}
# The verb of an agreement (`commerce.eis.<verb>`) through which people use the capability, when there is one.
AGREEMENT_VERB = 'agreementVerb'


def read(path):
    return json.loads((ROOT / path).read_text(encoding='utf-8'))


def digest(obj):
    return hashlib.sha256(json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(',', ':')).encode()).hexdigest()


def validate_capability(name, capability, operations, verbs):
    """A module's primary task names only its own operations and only states it declares."""
    def refuse(why):
        raise ValueError(f'{name}: capability {why}')
    if set(capability) - {AGREEMENT_VERB} != CAPABILITY:
        refuse('needs exactly ' + ', '.join(sorted(CAPABILITY)))
    if capability.get(AGREEMENT_VERB, next(iter(verbs))) not in verbs:
        refuse('names an unknown agreement verb')
    title, states, steps = capability['title'], capability['states'], capability['transitions']
    if set(title) != TITLES or any(not text.strip() for text in title.values()):
        refuse('needs a title in ' + ', '.join(sorted(TITLES)))
    if not capability['pattern'].strip() or not steps or len(set(states)) != len(states):
        refuse('needs a pattern, distinct states and transitions')
    if capability['initialState'] not in states:
        refuse('starts in an undeclared state')
    for step in steps:
        if set(step) != {'operation', 'from', 'to'} or not step['from'] or {*step['from'], step['to']} - set(states):
            refuse('has a transition between undeclared states')
    reached, left = {capability['initialState']}, True
    while left:
        left = {step['to'] for step in steps if reached.intersection(step['from'])} - reached
        reached |= left
    if set(states) - reached:
        refuse('declares unreachable states ' + ', '.join(sorted(set(states) - reached)))
    used = {step['operation'] for step in steps}
    if capability['primaryOperation'] not in used or used - set(operations):
        refuse('must use operations of its own module, including the primary one')


def capabilities(rows, operations):
    """Every module that serves operations says what they are for; the others cannot be a capability."""
    prefix = 'commerce.eis.'
    verbs = {op['name'].removeprefix(prefix) for op in operations if op['name'].startswith(prefix)}
    for name, row in rows.items():
        owned = [op['name'] for op in operations if op['component'] == name]
        capability = row['contract'].get('capability')
        if bool(owned) != bool(capability):
            raise ValueError(f'{name}: a capability is required exactly when the module owns operations')
        if capability:
            validate_capability(name, capability, owned, verbs)


def capability_controls(rows, operations):
    def refused(edit):
        candidate = copy.deepcopy(rows)
        edit(candidate)
        try:
            capabilities(candidate, operations)
        except ValueError:
            return
        raise AssertionError('accepted a broken native capability')
    checkout = lambda c: c['checkout']['contract']['capability']
    refused(lambda c: c['checkout']['contract'].pop('capability'))
    refused(lambda c: checkout(c)['title'].pop('es'))
    refused(lambda c: checkout(c).update(initialState='nowhere'))
    refused(lambda c: checkout(c).update(primaryOperation='merchant.payment'))
    refused(lambda c: checkout(c)['transitions'][0].update(operation='merchant.payment'))
    refused(lambda c: checkout(c)['states'].append('orphan'))
    refused(lambda c: checkout(c).update(agreementVerb='haggle'))
    refused(lambda c: c['core']['contract'].update(capability=checkout(c)))


def validate(rows, suites):
    seen = set()
    for name, row in rows.items():
        spec = row['contract']
        cap = spec['provides']
        if cap in seen or not re.fullmatch(r'[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+', cap):
            raise ValueError(f'{name}: duplicate or invalid capability {cap}')
        seen.add(cap)
        if not re.fullmatch(r'(?:0|[1-9]\d*)(?:\.(?:0|[1-9]\d*)){2}', spec['version']):
            raise ValueError(f'{name}: invalid contract version')
        if not spec['tests'] or set(spec['tests']) - suites:
            raise ValueError(f'{name}: unknown or missing acceptance suite')
        if not spec['transition'].strip() or not row['title'].strip():
            raise ValueError(f'{name}: missing responsibility or transition')
        bindings = spec['bindings']
        direct = set(row['uses'])
        via_ports = spec.get('portBindings', {})
        if (set(bindings) != direct | set(via_ports) or direct.intersection(via_ports)
                or any(bindings.get(dep) != 'optional' for dep in via_ports)
                or name in bindings or set(bindings) - rows.keys()
                or set(bindings.values()) - set(KINDS)):
            raise ValueError(f'{name}: classify each declared relationship once')
        for table, reason in row.get('foreign_tables', {}).items():
            if not re.fullmatch(r'(read|write):\s*\S.+', reason):
                raise ValueError(f'{name}: missing reason for {table}')
    visited = set()

    def visit(name, path):
        if name in path:
            raise ValueError('required capability cycle: ' + ' -> '.join((*path, name)))
        if name not in visited:
            for dep, kind in rows[name]['contract']['bindings'].items():
                if kind == 'required':
                    visit(dep, (*path, name))
            visited.add(name)
    for name in rows:
        visit(name, ())


def negative_controls(rows, suites):
    def edit(key, value):
        candidate = copy.deepcopy(rows)
        candidate['checkout']['contract'][key] = value
        try:
            validate(candidate, suites)
        except ValueError:
            return
        raise AssertionError(f'accepted broken checkout contract: {key}')
    edit('provides', rows['orders']['contract']['provides'])
    edit('tests', ['nonexistent/suite'])
    edit('version', 'latest')
    edit('bindings', {})
    edit('bindings', dict(rows['checkout']['contract']['bindings'], inventory='any'))
    edit('portBindings', {})
    edit('portBindings', dict(rows['checkout']['contract']['portBindings'], catalog='also-direct'))
    edit('transition', '')


def ui_imports():
    # The existing TS compiler walk enforces all of its regular checks before emitting edges.
    return json.loads(subprocess.check_output(
        ['node', 'frontend/scripts/architecture.mjs'], cwd=ROOT,
        env={**os.environ, 'VEYNDO_MODULE_IMPORTS': 'stdout'}))


def port_sites(tree):
    """Connect declared port traits to source imports and implementations, excluding unit test bodies."""
    ports = defaultdict(dict)
    traits = defaultdict(list)
    for name, crates in component_mirrors.components().items():
        for crate in crates:
            for trait in component_mirrors.port_traits(crate):
                symbol = component_mirrors.crate_name(crate).replace('-', '_') + '::ports::' + trait
                traits[trait].append((name, symbol))
                ports[name][symbol] = {'references': [], 'adapters': []}
    implements = re.compile(r'\bimpl(?:<[^>]*>)?\s+(?:[\w:]+::)?(\w+)(?:<[^>]*>)?\s+for\b')
    for file, (code, _) in tree.parsed.items():
        if not file.endswith('.rs') or '/tests/' in file or file.endswith('_tests.rs'):
            continue
        code = code.split('#[cfg(test)]')[0]
        adapters = set(implements.findall(code))
        for trait in set(re.findall(r'\b[A-Z]\w+\b', code)).intersection(traits):
            for name, symbol in traits[trait]:
                crate = symbol.split('::')[0]
                if tree.owner[file] != name and f'{crate}::' not in code:
                    continue
                if trait in adapters:
                    ports[name][symbol]['adapters'].append(file)
                if re.search(r'\b(?:use\s+[^;]*\b|\w+::ports::|dyn\s+|:\s*)' + trait + r'\b', code):
                    ports[name][symbol]['references'].append(file)
    return ports


def source_fingerprints(tree):
    """Fingerprint owned runtime sources, separate from the public interface and generated catalog."""
    paths = defaultdict(list)
    for path, owner in tree.owner.items():
        paths[owner].append(path)
    paths['shop'].append('fixtures/geography.json')
    for name in tree.map['components']:
        folders = [ROOT / 'components' / name / 'ui']
        if name == 'connectors':
            folders.extend(ROOT / 'extensions/services' / d for d in ('connectors', 'connector-runtime'))
        for folder in folders:
            for path in folder.rglob('*'):
                if (path.suffix in ('.rs', '.sql', '.ts', '.tsx', '.css', '.wit') and
                        not {'target', 'node_modules'} & set(path.parts) and path.is_file()):
                    paths[name].append(str(path.relative_to(ROOT)))
    return {name: component_releases.files_digest(files) for name, files in paths.items()}


def bind_protocol_routes(routes, rows):
    """Keep the SDK namespace stable. Install optional protocol routes with their provider."""
    index = {r['method'] + ' ' + r['path']: r for r in routes}
    for owner, row in rows.items():
        for key in row['contract'].get('protocolRoutes', []):
            route = index.get(key)
            if not route or route['component'] != 'protocols' or owner == 'protocols':
                raise ValueError(f'{owner}: unknown or already assigned protocol route {key}')
            route['component'] = owner


def build(tree):
    rows = tree.map['components']
    suites = {s for group in read('scripts/testing/suites.json').values() for s in group}
    validate(rows, suites)
    negative_controls(rows, suites)
    routes = contracts.routes()
    operations = read(contracts.OPERATIONS)['operations']
    contracts.assign(routes, operations, list(rows))
    bind_protocol_routes(routes, rows)
    capabilities(rows, operations)
    capability_controls(rows, operations)
    ui = ui_imports()
    ports = port_sites(tree)
    events = read('contracts/events/index.json')['events']
    producers = {p for e in events for p in e['producers']}
    ui_owners = {edge[field] for edge in ui for field in ('from', 'to')}
    unknown = (producers | ui_owners) - rows.keys()
    if unknown or any(not event['producers'] for event in events):
        raise ValueError(f'unknown or missing event or UI owner: {sorted(unknown)}')
    migrations = tree.migration_files()
    edges = tree.code_edges()
    table_owners = {t: n for n, row in rows.items() for t in row['tables']}
    used = tree.table_use(table_owners)
    fingerprints = source_fingerprints(tree)
    modules, details = {}, {}
    for name, row in sorted(rows.items()):
        spec = row['contract']
        bindings = spec['bindings']
        ui_rows = sorted((i for i in ui if i['from'] == name), key=lambda x: (x['source'], x['target']))
        sources = sorted(str(p.relative_to(ROOT)) for p in (ROOT / 'components' / name / 'ui').glob('*/*/studio-extension.ts'))
        views = sorted(p.name for p in (ROOT / 'components' / name / 'ui').glob('*') if p.is_dir())
        http = [r for r in routes if r['component'] == name]
        ops = [o for o in operations if o['component'] == name]
        emitted = [e for e in events if name in e['producers']]
        files = migrations.get(name, [])
        # Keep the interface digest independent of local paths, test-only adapters and build timestamps.
        schemas = {op['name']: {k: op[k] for k in ('inputSchema', 'outputSchema') if k in op} for op in ops}
        port_ids = sorted(ports[name])
        for dep, symbol in spec.get('portBindings', {}).items():
            sites = ports[name].get(symbol, {})
            if not sites.get('references') or not sites.get('adapters'):
                raise ValueError(f'{name}: missing port or implementation for {dep}: {symbol}')
            if not any(tree.owner[site] == 'host' for site in sites['adapters']):
                raise ValueError(f'{name}: missing host adapter for {dep}: {symbol}')
        foreign = {}
        for table, reason in row.get('foreign_tables', {}).items():
            mode = used.get((name, table))
            # The connector binary has its own source tree and no foreign table entries.
            if not mode or not reason.startswith(mode + ':'):
                raise ValueError(f'{name}: foreign access drift for {table}')
            foreign[table] = dict(owner=table_owners[table], access=mode, reason=reason)
        details[name] = {
            'rustReferences': {other: dict(counter) for (src, other), counter in edges.items() if src == name},
            'forbidden': sorted(rows.keys() - {name} - set(row['uses'])),
            'portBindings': spec.get('portBindings', {}),
            'ports': ports[name], 'uiImports': ui_rows, 'foreignTables': foreign,
            'tableAccess': {table: mode for (owner, table), mode in used.items() if owner == name},
            'http': http, 'events': emitted,
        }
        modules[name] = {
            'id': spec['provides'], 'version': spec['version'], 'bindings': bindings,
            'ports': port_ids, 'sourceHash': fingerprints[name],
            'operations': {op['name']: {'permissions': op['facts']['permissions'],
                                        'requires': op['facts']['requires'],
                                        'schemaHash': digest(schemas[op['name']]),
                                        'requiresApproval': op['requiresApproval'],
                                        'hasOutput': 'outputSchema' in op} for op in ops},
            'routes': [r['method'] + ' ' + r['path'] for r in http],
            'events': [e['file'] for e in emitted],
            'migrations': [str(p.relative_to(ROOT)) for p in files],
            'surfaces': views, 'studio': sources, 'tables': row['tables'], 'tests': spec['tests'],
            **({'capability': spec['capability']} if 'capability' in spec else {}),
            'contractHash': digest([spec, ops, http, emitted, row['tables'], sources, views, port_ids,
                                    [[p.name, hashlib.sha256(p.read_bytes()).hexdigest()] for p in files]]),
        }
    return modules, details


def report(rows, modules, details):
    out = ['# Module contracts', '',
           'Generated from [components.json](../components.json) and verified source registries. '
           'Run `python3 scripts/module_contracts.py --write` after a reviewed contract change. '
           'Use `--inspect checkout` for exact source references or `--inspect all` for the entire inventory.', '',
           'Required, optional, projection and host describe the target installation contract. '
           'The default profile is complete. Tenant installations may omit B2B, POS or both. Undeclared direct component dependencies are forbidden. '
           'Rust references are static estimates. UI imports use the TypeScript architecture check. '
           'Port sites are conservative source matches, not a call trace. '
           'Connector code belongs to its separate service and lies outside the Rust component scan.', '',
           '| Module | Capability | Rust edges | Foreign tables | Ports | UI imports | Operations | HTTP | Published events |',
           '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |']
    for name, m in modules.items():
        d = details[name]
        counts = [len(d[k]) for k in ('rustReferences', 'foreignTables', 'ports', 'uiImports')]
        counts += [len(m[k]) for k in ('operations', 'routes', 'events')]
        out.append(f"| [{name}](#{name}) | `{m['id']}@{m['version']}` | " + ' | '.join(map(str, counts)) + ' |')
    for name, m in modules.items():
        row, d = rows[name], details[name]
        out.extend(['', f'## {name}', '', row['title'], '', row['contract']['transition'], ''])
        for kind in KINDS:
            names = sorted(n for n, k in m['bindings'].items() if k == kind)
            if names:
                out.append(f"- {kind.title()} · {', '.join(names)}")
        for dep, port in d['portBindings'].items():
            out.append(f"- Optional via `{port}` · {dep}")
        for label, values in [('Forbidden direct dependencies', d['forbidden']), ('Owned tables', m['tables']),
                              ('Published events', m['events']), ('UI surfaces', m['surfaces']), ('Checks', m['tests'])]:
            out.append(f"- {label} · " + (', '.join(f'`{v}`' for v in values) or 'none'))
        if d['foreignTables']:
            out.extend(['', '### Foreign table decisions', ''])
            for table, entry in sorted(d['foreignTables'].items()):
                out.append(f"- `{entry['owner']}.{table}` · {entry['reason']}")
    return '\n'.join(out) + '\n'


def geography_sources():
    paths = [ROOT / 'fixtures/geography.json', ROOT / 'crates/geography/Cargo.toml',
             ROOT / 'crates/modules/Cargo.toml', *list((ROOT / 'crates/geography/src').rglob('*.rs'))]
    paths.extend(ROOT / 'crates/modules/src' / name for name in ('lib.rs', 'main.rs', 'region.rs'))
    return digest([[str(p.relative_to(ROOT)), hashlib.sha256(p.read_bytes()).hexdigest()] for p in sorted(paths)])


def calculation_sources():
    """Bind standalone domain adapters to the exact code they execute, without service-only files."""
    paths = [ROOT / 'components/pricing/src/lib.rs', ROOT / 'components/pricing/Cargo.toml',
             ROOT / 'crates/modules/Cargo.toml', ROOT / 'crates/kernel/Cargo.toml']
    paths.extend(ROOT / 'crates/modules/src' / name for name in ('lib.rs', 'main.rs', 'allocate.rs', 'quantity.rs'))
    for directory in ('components/pricing/src/domain', 'crates/kernel/src'):
        paths.extend((ROOT / directory).rglob('*.rs'))
    return digest([[str(p.relative_to(ROOT)), hashlib.sha256(p.read_bytes()).hexdigest()] for p in sorted(paths)])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--write', action='store_true')
    mode.add_argument('--inspect', metavar='MODULE')
    args = parser.parse_args()
    tree = components.Tree()
    if tree.problems:
        raise SystemExit('\n'.join(tree.problems))
    rows = tree.map['components']
    modules, details = build(tree)
    if args.inspect:
        names = list(modules) if args.inspect == 'all' else [args.inspect]
        if set(names) - modules.keys():
            parser.error('unknown module')
        print(json.dumps({n: {**modules[n], **details[n]} for n in names}, indent=2, sort_keys=True))
        return
    for path, data in [(ROOT / 'crates/modules/src/pricing.sha256', calculation_sources() + '\n'),
                       (ROOT / 'crates/modules/src/geography.sha256', geography_sources() + '\n'),
                       (CATALOG, json.dumps(modules, sort_keys=True, indent=2) + '\n'),
                       (REPORT, report(rows, modules, details))]:
        if args.write:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(data, encoding='utf-8')
        elif not path.exists() or path.read_text(encoding='utf-8') != data:
            raise SystemExit(f'Stale {path.relative_to(ROOT)}. Run python3 scripts/module_contracts.py --write')
    print(f"PASS {len(modules)} module contracts and frontend architecture checks")


if __name__ == '__main__':
    main()
