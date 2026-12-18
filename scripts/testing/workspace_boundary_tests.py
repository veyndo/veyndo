"""Mutation controls against real Cargo metadata: aliases, hidden helpers, build scripts and source-owner escapes."""
import copy
from workspace_boundaries import ROOT, check


def negative_controls(packages):
    cases = []
    def variant(name):
        rows = copy.deepcopy(packages)
        package = next(p for p in rows if p['name'] == name)
        cases.append(rows)
        return package
    for name, dependency in [('veyndo-host', 'veyndo'), ('veyndo-host', 'veyndo-core'),
                              ('veyndo-host', 'veyndo-shop'), ('veyndo-host', 'sqlx'),
                              ('veyndo-apps', 'sqlx'), ('veyndo-pricing', 'veyndo-cognition'),
                              ('veyndo-cognition', 'veyndo'), ('veyndo-kernel', 'tokio'), ('veyndo-marketplaces', 'veyndo'),
                              ('veyndo-marketplaces', 'sqlx'), ('veyndo-app-storage', 'veyndo'),
                              ('veyndo-app-storage', 'reqwest'), ('veyndo-apps', 'veyndo-app-storage'),
                              ('veyndo-pricing', 'veyndo-app-storage'), ('veyndo-app-model', 'sqlx'),
                              ('veyndo-app-model', 'veyndo-app-storage'), ('veyndo-app-model', 'veyndo-runtime'),
                              ('veyndo-app-model', 'veyndo'), ('veyndo-app-runtime', 'sqlx'),
                              ('veyndo-flow-graph', 'sqlx'), ('veyndo-flow-graph', 'veyndo'),
                              ('veyndo-automation', 'reqwest'), ('veyndo-automation', 'veyndo'),
                              ('veyndo-app-runtime', 'reqwest'), ('veyndo-app-runtime', 'veyndo-kernel'),
                              ('veyndo-app-runtime', 'veyndo-app-storage'), ('veyndo-app-runtime', 'veyndo')]:
        variant(name)['dependencies'].append({'name': dependency})
    for key, value in [('uses_default_features', True), ('features', ['service'])]:
        for name in ('veyndo-pricing', 'veyndo-geography'):
            dep = next(d for d in variant('veyndo-modules')['dependencies'] if d['name'] == name)
            dep[key] = value
    for key, value in [('uses_default_features', True), ('features', ['service'])]:
        dep = next(d for d in variant('veyndo-shop')['dependencies'] if d['name'] == 'veyndo-inventory')
        dep[key] = value
    # Manual orders are checkout clients. Neither normal nor renamed edges may pull a till into Studio.
    for alias in [None, 'assisted_orders']:
        for consumer in ('veyndo-shop', 'veyndo-checkout', 'veyndo-orders', 'veyndo-app-platform', 'veyndo-customers', 'veyndo-intelligence', 'veyndo-port-contracts'):
            variant(consumer)['dependencies'].append(
                {'name': 'veyndo-shipping', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/shipping')})
        variant('veyndo-checkout')['dependencies'].append(
            {'name': 'veyndo-marketing', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/marketing')})
        for consumer in ('veyndo-checkout', 'veyndo-marketing', 'veyndo-orders'):
            variant(consumer)['dependencies'].append(
                {'name': 'veyndo-b2b', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/b2b')})
        for consumer in ('veyndo-checkout', 'veyndo-orders', 'veyndo-payments'):
            variant(consumer)['dependencies'].append(
                {'name': 'veyndo-inventory', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/inventory')})
        for consumer in ('veyndo-checkout', 'veyndo-orders', 'veyndo-payments'):
            variant(consumer)['dependencies'].append(
                {'name': 'veyndo-customers', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/customers')})
        variant('veyndo-studio')['dependencies'].append(
            {'name': 'veyndo-pos', 'rename': alias, 'kind': None, 'path': str(ROOT / 'components/pos')})
    for feature in ['database', 'oauth']:
        dependency = next(d for d in variant('veyndo-cognition')['dependencies'] if d['name'] == 'veyndo-app-authority')
        dependency['features'] = ['vault', feature]
    dependency = next(d for d in variant('veyndo-cognition')['dependencies'] if d['name'] == 'veyndo-app-authority')
    dependency['uses_default_features'] = True
    dependency = next(d for d in variant('veyndo-runtime')['dependencies'] if d['name'] == 'veyndo-app-authority')
    dependency['features'] = ['oauth']
    for kind in [None, 'dev', 'build']:
        variant('veyndo-apps')['dependencies'].append(
            {'name': 'sqlx', 'rename': 'harmless_helpers', 'kind': kind, 'optional': True,
             'target': 'cfg(target_os = "linux")'})
    # A test-only crate stays test-only: as a normal or build dependency it is unreviewed.
    for kind in [None, 'build']:
        variant('veyndo-pricing')['dependencies'].append({'name': 'proptest', 'kind': kind})
    variant('veyndo-pricing')['dependencies'].append({'name': 'business-helper'})
    variant('veyndo-pricing')['dependencies'].append(
        {'name': 'serde', 'path': str(ROOT / 'src')})
    dependency = next(d for d in variant('veyndo-apps')['dependencies'] if d['name'] == 'veyndo-kernel')
    dependency['path'] = str(ROOT / 'src')
    dependency = next(d for d in variant('veyndo-apps')['dependencies'] if d['name'] == 'veyndo-kernel')
    dependency.pop('path', None)
    variant('veyndo-pricing')['targets'][0]['src_path'] = str(ROOT / 'src/lib.rs')
    variant('veyndo-apps')['targets'][0]['src_path'] = str(ROOT / 'components/pricing/src/domain/lib.rs')
    variant('veyndo-kernel')['targets'].append(
        {'kind': ['custom-build'], 'src_path': str(ROOT / 'crates/kernel/build.rs')})
    host_script = next(t for t in variant('veyndo-host')['targets'] if 'custom-build' in t['kind'])
    host_script['src_path'] = str(ROOT / 'crates/host/another.rs')
    variant('veyndo-host')['targets'].append(
        {'kind': ['custom-build'], 'src_path': str(ROOT / 'crates/host/build.rs')})
    variant('veyndo-pricing')['manifest_path'] = str(ROOT / 'crates/apps/Cargo.toml')
    unknown = copy.deepcopy(packages)
    unknown.append({'name': 'business-helper'})
    cases.append(unknown)
    cases.append([p for p in copy.deepcopy(packages) if p['name'] != 'veyndo-kernel'])
    for index, rows in enumerate(cases):
        try:
            check(rows)
        except AssertionError:
            continue
        raise AssertionError(f'Workspace boundary silently accepted negative control {index}')
    return len(cases)
