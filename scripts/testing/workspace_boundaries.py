"""Enforce reviewed Cargo owners and dependency capabilities, including aliases and unnamed helper crates."""
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OWNERS = {name: ROOT / 'crates' / name.removeprefix('veyndo-') for name in (
    'veyndo-modules', 'veyndo-geography', 'veyndo-host', 'veyndo-kernel', 'veyndo-flow-graph', 'veyndo-runtime', 'veyndo-apps', 'veyndo-cognition',
    'veyndo-automation', 'veyndo-ui-catalog')}
# Complete components live under components/<name>; the plan in docs/plans moves the root crate there.
OWNERS.update({'veyndo-core': ROOT / 'components/core', 'veyndo-pricing': ROOT / 'components/pricing',
               'veyndo-identity': ROOT / 'components/identity',
               'veyndo-catalog': ROOT / 'components/catalog',
               'veyndo-inventory': ROOT / 'components/inventory',
               'veyndo-shipping': ROOT / 'components/shipping',
               'veyndo-customers': ROOT / 'components/customers',
               'veyndo-shop': ROOT / 'components/shop',
               'veyndo-marketing': ROOT / 'components/marketing',
               'veyndo-orders': ROOT / 'components/orders',
               'veyndo-payments': ROOT / 'components/payments',
               'veyndo-b2b': ROOT / 'components/b2b',
               'veyndo-pos': ROOT / 'components/pos',
               'veyndo-checkout': ROOT / 'components/checkout',
               'veyndo-intelligence': ROOT / 'components/intelligence',
               'veyndo-studio': ROOT / 'components/studio',
               'veyndo-app-platform': ROOT / 'components/apps'})
OWNERS.update({'veyndo': ROOT, 'veyndo-port-contracts': ROOT / 'crates/port-contracts', 'veyndo-migration': ROOT / 'extensions/apps/migration',
               'veyndo-marketplaces': ROOT / 'extensions/apps/marketplaces',
               'veyndo-app-storage': ROOT / 'extensions/services/app-storage',
               'veyndo-app-model': ROOT / 'extensions/services/app-storage/model',
               'veyndo-app-runtime': ROOT / 'extensions/services/app-storage/runtime',
               'veyndo-app-authority': ROOT / 'extensions/services/app-storage/authority',
               'veyndo-connectors': ROOT / 'extensions/services/connectors',
               'veyndo-paypal': ROOT / 'extensions/apps/paypal',
               'veyndo-site-builder': ROOT / 'extensions/apps/site-builder',
               'veyndo-site-forms': ROOT / 'extensions/apps/site-forms',
               'veyndo-connector-runtime': ROOT / 'extensions/services/connector-runtime',
               'veyndo-catalog-import': ROOT / 'extensions/apps/catalog-import',
               'veyndo-provider-email': ROOT / 'extensions/apps/email',
               'veyndo-provider-gmail': ROOT / 'extensions/apps/gmail',
               'veyndo-provider-google-analytics': ROOT / 'extensions/apps/google-analytics',
               'veyndo-provider-slack': ROOT / 'extensions/apps/slack',
               'veyndo-provider-algolia': ROOT / 'extensions/apps/algolia',
               'veyndo-provider-contentful': ROOT / 'extensions/apps/contentful',
               'veyndo-provider-hubspot': ROOT / 'extensions/apps/hubspot',
               'veyndo-provider-klaviyo': ROOT / 'extensions/apps/klaviyo',
               'veyndo-provider-vercel': ROOT / 'extensions/apps/vercel',
               'veyndo-provider-stripe': ROOT / 'extensions/apps/stripe',
               'veyndo-provider-google-merchant': ROOT / 'extensions/apps/google-merchant',
               'veyndo-provider-meta-catalog': ROOT / 'extensions/apps/meta-catalog',
               'veyndo-provider-openai-feed': ROOT / 'extensions/apps/openai-feed',
               'veyndo-provider-webhooks': ROOT / 'extensions/apps/webhooks',
               # Generated external client: speaks HTTP only, never links a workspace crate.
               'veyndo-sdk': ROOT / 'sdks/rust',
               # Load generator: an HTTP client of the running server, never linked into it.
               'veyndo-load': ROOT / 'crates/load',
               # Dataset seeding: an operator tool over Core's HTTP API and the owner connection, never linked into the server.
               'veyndo-dataset': ROOT / 'tools/dataset'})
ALLOWED = {
    'veyndo-port-contracts': {'veyndo-core', 'veyndo-shop', 'veyndo-pricing', 'veyndo-payments', 'veyndo-intelligence', 'veyndo-app-platform', 'veyndo-app-model'},
    'veyndo-app-model': set(),
    # The component catalog contract: pure data and validation, shared by apps, Studio and MCP.
    'veyndo-ui-catalog': set(),
    'veyndo-sdk': set(),
    'veyndo-load': set(),
    'veyndo-dataset': set(),
    'veyndo-app-runtime': {'veyndo-app-model'},
    'veyndo-app-storage': {'veyndo-app-model'},
    'veyndo-marketplaces': set(),
    'veyndo-modules': {'veyndo-host', 'veyndo-pricing', 'veyndo-geography'},
    'veyndo-geography': {'veyndo-core'},
    'veyndo-host': {'veyndo-kernel'},
    'veyndo-kernel': set(),
    'veyndo-flow-graph': set(),
    'veyndo-automation': {'veyndo-kernel'},
    'veyndo-runtime': {'veyndo-app-authority'},
    'veyndo-app-authority': set(),
    # Standard app services: provider code never runs inside commerce request workers.
    'veyndo-connectors': {'veyndo-kernel', 'veyndo-pricing', 'veyndo-runtime', 'veyndo-connector-runtime', 'veyndo-provider-email', 'veyndo-provider-gmail', 'veyndo-provider-google-analytics', 'veyndo-provider-slack', 'veyndo-provider-algolia', 'veyndo-provider-contentful', 'veyndo-provider-hubspot', 'veyndo-provider-klaviyo', 'veyndo-provider-vercel', 'veyndo-provider-stripe', 'veyndo-provider-google-merchant', 'veyndo-provider-meta-catalog', 'veyndo-provider-openai-feed', 'veyndo-provider-webhooks'},
    # Standard app services: runtime, provider crates per app, service on top.
    'veyndo-connector-runtime': {'veyndo-runtime'},
    'veyndo-catalog-import': {'veyndo-core', 'veyndo-catalog', 'veyndo-pricing', 'veyndo-shop'},
    'veyndo-provider-email': {'veyndo-connector-runtime', 'veyndo-pricing', 'veyndo-runtime'},
    'veyndo-provider-gmail': {'veyndo-connector-runtime'},
    'veyndo-provider-google-analytics': {'veyndo-connector-runtime'},
    'veyndo-provider-slack': {'veyndo-connector-runtime', 'veyndo-provider-email'},
    'veyndo-provider-algolia': {'veyndo-connector-runtime'},
    'veyndo-provider-contentful': {'veyndo-connector-runtime'},
    'veyndo-provider-hubspot': {'veyndo-connector-runtime', 'veyndo-provider-email'},
    'veyndo-provider-klaviyo': {'veyndo-connector-runtime', 'veyndo-provider-email'},
    'veyndo-provider-vercel': {'veyndo-connector-runtime'},
    # The Stripe payment provider: the connector runtime only, never the payments ledger or checkout.
    'veyndo-provider-stripe': {'veyndo-connector-runtime'},
    'veyndo-provider-google-merchant': {'veyndo-connector-runtime'},
    'veyndo-provider-meta-catalog': {'veyndo-connector-runtime'},
    'veyndo-provider-openai-feed': {'veyndo-connector-runtime'},
    # Merchant webhooks without an app: signed delivery through the connector runtime's egress and queue.
    'veyndo-provider-webhooks': {'veyndo-connector-runtime', 'veyndo-runtime'},
    # The bundled PayPal adapter works over the payments ledger and its ports only.
    'veyndo-paypal': {'veyndo-core', 'veyndo-payments', 'veyndo-shop'},
    # Bundled site apps: component reads plus the SiteHost port for the server-owned steps.
    'veyndo-site-builder': {'veyndo-core', 'veyndo-identity', 'veyndo-shop', 'veyndo-catalog', 'veyndo-app-model', 'veyndo-app-platform', 'veyndo-intelligence', 'veyndo-studio'},
    'veyndo-site-forms': {'veyndo-core', 'veyndo-app-model'},
    # The optional `service` feature adds the shared error contract; the domain alone needs only the kernel.
    'veyndo-pricing': {'veyndo-kernel', 'veyndo-core', 'veyndo-identity'},
    'veyndo-apps': {'veyndo-kernel', 'veyndo-app-runtime'},
    'veyndo-app-platform': {'veyndo-ui-catalog', 'veyndo-core', 'veyndo-kernel', 'veyndo-app-model', 'veyndo-app-storage', 'veyndo-apps', 'veyndo-runtime', 'veyndo-identity', 'veyndo-pricing', 'veyndo-catalog', 'veyndo-orders', 'veyndo-checkout', 'veyndo-inventory', 'veyndo-shop', 'veyndo-cognition', 'veyndo-marketing', 'veyndo-intelligence'},
    'veyndo-cognition': {'veyndo-runtime', 'veyndo-kernel', 'veyndo-app-authority', 'veyndo-core'},
    'veyndo-core': {'veyndo-kernel', 'veyndo-runtime', 'veyndo-app-model'},
    'veyndo-identity': {'veyndo-core', 'veyndo-kernel', 'veyndo-app-model', 'veyndo-cognition', 'veyndo-runtime'},
    'veyndo-catalog': {'veyndo-core', 'veyndo-identity', 'veyndo-pricing', 'veyndo-runtime'},
    'veyndo-inventory': {'veyndo-core', 'veyndo-catalog', 'veyndo-pricing'},
    'veyndo-shipping': {'veyndo-geography', 'veyndo-core', 'veyndo-identity', 'veyndo-pricing'},
    'veyndo-customers': {'veyndo-core', 'veyndo-pricing', 'veyndo-identity', 'veyndo-shop', 'veyndo-runtime', 'veyndo-marketing'},
    'veyndo-marketing': {'veyndo-core', 'veyndo-pricing', 'veyndo-catalog', 'veyndo-shop', 'veyndo-app-model', 'veyndo-automation', 'veyndo-cognition', 'veyndo-flow-graph', 'veyndo-identity', 'veyndo-kernel', 'veyndo-runtime'},
    'veyndo-orders': {'veyndo-core', 'veyndo-kernel', 'veyndo-catalog', 'veyndo-identity', 'veyndo-pricing', 'veyndo-shop', 'veyndo-app-model', 'veyndo-runtime'},
    'veyndo-payments': {'veyndo-core', 'veyndo-pricing', 'veyndo-shop', 'veyndo-orders', 'veyndo-kernel', 'veyndo-app-model', 'veyndo-identity', 'veyndo-automation'},
    'veyndo-b2b': {'veyndo-core', 'veyndo-pricing', 'veyndo-shop', 'veyndo-identity', 'veyndo-kernel', 'veyndo-app-model'},
    'veyndo-pos': {'veyndo-core', 'veyndo-pricing', 'veyndo-shop', 'veyndo-checkout', 'veyndo-customers', 'veyndo-identity', 'veyndo-marketing', 'veyndo-payments', 'veyndo-intelligence', 'veyndo-orders', 'veyndo-catalog', 'veyndo-app-model'},
    'veyndo-checkout': {'veyndo-core', 'veyndo-pricing', 'veyndo-shop', 'veyndo-catalog', 'veyndo-identity', 'veyndo-runtime', 'veyndo-orders'},
    'veyndo-intelligence': {'veyndo-core', 'veyndo-pricing', 'veyndo-runtime', 'veyndo-catalog', 'veyndo-kernel', 'veyndo-identity', 'veyndo-shop', 'veyndo-marketing', 'veyndo-checkout', 'veyndo-inventory', 'veyndo-cognition', 'veyndo-app-model', 'veyndo-customers', 'veyndo-catalog-import'},
    'veyndo-studio': {'veyndo-ui-catalog', 'veyndo-core', 'veyndo-customers', 'veyndo-cognition', 'veyndo-app-model', 'veyndo-identity', 'veyndo-app-platform', 'veyndo-orders', 'veyndo-pricing', 'veyndo-shop', 'veyndo-catalog', 'veyndo-intelligence', 'veyndo-marketing', 'veyndo-runtime', 'veyndo-checkout'},
    'veyndo-shop': {'veyndo-geography', 'veyndo-core', 'veyndo-pricing', 'veyndo-inventory', 'veyndo-app-model', 'veyndo-catalog', 'veyndo-identity', 'veyndo-kernel'},
}
# Reviewed direct external capabilities. Cargo reports actual package names even
# when a manifest renames sqlx as something innocuous. New dependencies need an
# explicit architecture decision, including build/dev/optional/target variants.
EXTERNAL = {
    'veyndo-modules': {'serde', 'serde_json'},
    'veyndo-geography': {'serde', 'serde_json'},
    'veyndo-host': {'serde', 'serde_json', 'semver', 'sha2', 'tokio', 'axum'},
    'veyndo-port-contracts': {'serde_json', 'reqwest', 'sqlx', 'tokio'},
    'veyndo-app-model': {'serde', 'serde_json', 'chrono', 'cron', 'sha2', 'semver', 'url'},
    'veyndo-ui-catalog': {'serde', 'serde_json', 'regex', 'url'},
    'veyndo-sdk': {'reqwest', 'serde', 'serde_json', 'tokio'},
    'veyndo-load': {'chrono', 'reqwest', 'serde', 'serde_json', 'tokio', 'uuid'},
    # Bulk COPY into the commerce schema, the operator HTTP API and one Argon2 hash for synthetic customers.
    'veyndo-dataset': {'argon2', 'reqwest', 'serde_json', 'sqlx', 'tokio'},
    'veyndo-app-runtime': {'wasmtime', 'wat', 'sha2', 'serde_json'},
    'veyndo-app-storage': {'sqlx', 'serde_json', 'sha2', 'tokio', 'chrono', 'base64', 'ring', 'zeroize'},
    'veyndo-paypal': {'axum', 'reqwest', 'serde_json', 'sqlx'},
    'veyndo-site-builder': {'axum', 'chrono', 'reqwest', 'serde', 'serde_json', 'sqlx'},
    'veyndo-site-forms': {'serde', 'serde_json', 'sqlx'},
    'veyndo-connectors': {'axum', 'hmac', 'regex', 'serde_json', 'sha2', 'sqlx', 'tokio'},
    'veyndo-catalog-import': {'reqwest', 'serde', 'serde_json'},
    'veyndo-connector-runtime': {'aes-gcm', 'axum', 'base64', 'chrono', 'regex', 'reqwest', 'serde_json', 'sha2', 'sqlx', 'uuid', 'serde'},
    'veyndo-provider-email': {'base64', 'lettre', 'regex', 'rustls-pemfile', 'serde', 'serde_json', 'tokio', 'tokio-rustls', 'webpki-roots'},
    'veyndo-provider-gmail': {'base64', 'regex', 'reqwest', 'scraper', 'serde_json'},
    'veyndo-provider-google-analytics': {'serde_json'},
    'veyndo-provider-slack': {'regex', 'serde_json'},
    'veyndo-provider-algolia': {'serde_json'},
    'veyndo-provider-contentful': {'regex', 'reqwest', 'serde_json'},
    'veyndo-provider-hubspot': {'serde_json'},
    'veyndo-provider-klaviyo': {'serde_json'},
    'veyndo-provider-vercel': {'regex', 'reqwest', 'serde_json'},
    # Stripe API client, webhook HMAC, signed buyer tokens and its PostgreSQL evidence tables.
    'veyndo-provider-google-merchant': {'base64', 'ring', 'serde_json'},
    'veyndo-provider-meta-catalog': {'serde_json'},
    'veyndo-provider-openai-feed': {'serde_json'},
    # HMAC-SHA256 signatures, event-kind patterns and the bounded delivery client.
    'veyndo-provider-webhooks': {'hmac', 'regex', 'reqwest', 'serde_json', 'sha2', 'tokio'},
    'veyndo-provider-stripe': {'axum', 'base64', 'chrono', 'hmac', 'reqwest', 'serde_json', 'sha2', 'sqlx', 'tokio'},
    'veyndo-app-authority': {'zeroize', 'hmac', 'sha2', 'uuid', 'sqlx', 'reqwest', 'serde', 'serde_json', 'aes-gcm', 'base64'},
    'veyndo-marketplaces': {'axum', 'tokio', 'serde', 'serde_json', 'sha2', 'hmac', 'ring', 'chrono', 'reqwest'},
    'veyndo-kernel': {'serde', 'serde_json', 'semver', 'sha2', 'uuid', 'tokio', 'async-trait', 'sqlx', 'wasmtime', 'wat', 'axum'},
    'veyndo-flow-graph': set(),
    'veyndo-automation': {'serde_json', 'chrono', 'chrono-tz'},
    'veyndo-pricing': {'serde', 'serde_json', 'chrono', 'regex', 'reqwest', 'tokio', 'axum', 'sqlx'},
    'veyndo-apps': set(),
    'veyndo-app-platform': {'semver', 'json-patch', 'regex', 'serde', 'serde_json', 'reqwest', 'base64', 'ring', 'sqlx', 'chrono', 'tokio', 'cron', 'axum', 'hmac', 'sha2', 'tracing', 'uuid', 'veyndo-marketing', 'veyndo-intelligence'},
    'veyndo-identity': {'serde', 'serde_json', 'axum', 'argon2', 'hmac', 'ring', 'sha2', 'tokio', 'uuid', 'sqlx', 'reqwest', 'base64', 'chrono'},
    'veyndo-catalog': {'hmac', 'serde', 'serde_json', 'sqlx', 'reqwest', 'axum', 'chrono', 'sha2', 'base64'},
    'veyndo-inventory': {'serde', 'serde_json', 'sqlx'},
    'veyndo-shipping': {'serde', 'serde_json', 'sqlx', 'axum'},
    'veyndo-customers': {'serde', 'serde_json', 'sqlx', 'axum', 'reqwest'},
    'veyndo-marketing': {'serde', 'serde_json', 'sqlx', 'axum', 'reqwest'},
    'veyndo-orders': {'serde', 'serde_json', 'sqlx', 'axum', 'chrono', 'reqwest', 'sha2', 'uuid', 'pdf-extract', 'image', 'base64', 'tokio'},
    'veyndo-payments': {'serde', 'serde_json', 'sqlx', 'chrono', 'reqwest', 'hmac', 'sha2', 'axum', 'base64', 'ring'},
    'veyndo-b2b': {'serde', 'serde_json', 'sqlx', 'chrono'},
    'veyndo-pos': {'serde', 'serde_json', 'sqlx'},
    'veyndo-checkout': {'serde', 'serde_json', 'chrono', 'sqlx', 'uuid', 'axum', 'base64', 'reqwest', 'ring', 'sha2'},
    'veyndo-intelligence': {'serde', 'serde_json', 'sqlx', 'reqwest', 'sha2', 'tokio', 'uuid', 'libc', 'pdf-extract', 'chrono', 'ring', 'base64', 'tracing', 'axum', 'image', 'scraper'},
    # futures-util: the bulk export download streams its stored chunks (R5).
    'veyndo-studio': {'axum', 'serde', 'serde_json', 'chrono', 'chrono-tz', 'sqlx', 'reqwest', 'uuid', 'tokio', 'base64', 'sha2', 'futures-util'},
    'veyndo-shop': {'serde', 'serde_json', 'chrono', 'reqwest', 'sqlx', 'axum', 'tokio', 'futures-util'},
    # chrono: custom-field date and date-time validation (R5).
    'veyndo-core': {'axum', 'chrono', 'serde', 'serde_json', 'sha2', 'sqlx', 'uuid', 'tokio', 'tracing', 'reqwest', 'http-body'},
    'veyndo-runtime': {'hmac', 'sha2', 'zeroize', 'sqlx', 'tokio', 'futures-util', 'serde',
                       'serde_json', 'reqwest', 'async-stream', 'uuid'},
    'veyndo-cognition': {'serde', 'serde_json', 'tokio', 'reqwest', 'aes-gcm',
                         'base64', 'sha2', 'sqlx', 'tracing', 'image'},
}

# Reviewed test-only crates: admitted as dev-dependencies only, never in a production build.
TEST_ONLY = {'proptest'}


def check(packages):
    names = {p['name'] for p in packages}
    assert names == set(OWNERS), ('Unclassified or missing workspace owner', names ^ set(OWNERS))
    for package in packages:
        name = package['name']
        owner = OWNERS[name].resolve()
        assert Path(package['manifest_path']).resolve() == owner / 'Cargo.toml', (name, 'Wrong owner directory')
        for target in package['targets']:
            assert Path(target['src_path']).resolve().is_relative_to(owner), (name, 'Target escapes its owner')
        if name not in ALLOWED:
            continue
        allowed = ALLOWED[name] | EXTERNAL[name]
        for dependency in package['dependencies']:
            dep = dependency['name']
            if dependency.get('kind') == 'dev' and dep in TEST_ONLY:
                continue
            assert dep in allowed, (name, 'Unreviewed dependency capability', dep)
            if name == 'veyndo-shop' and dep == 'veyndo-inventory':
                assert not dependency['uses_default_features'] and not dependency['features'], 'Shop imports supply settings only'
            if name == 'veyndo-modules' and dep in ('veyndo-pricing', 'veyndo-geography'):
                assert not dependency['uses_default_features'] and not dependency['features'], 'Calculations import the domain only'
            if dep == 'veyndo-app-authority':
                if name == 'veyndo-cognition':
                    assert not dependency.get('uses_default_features', True) and set(dependency.get('features', [])) == {'vault'}, 'Cognition imports vault only, without database/OAuth features'
                elif name == 'veyndo-runtime':
                    assert not set(dependency.get('features', [])) - {'database'}, 'Runtime imports the existing signed database protocol only'
            if name == 'veyndo-host' and dep == 'veyndo-kernel':
                assert dependency.get('optional', False) and not dependency.get('uses_default_features', True), (name, 'Host kernel link must stay optional and default-features-free', dep)
            if dependency.get('kind') != 'dev' and dep in {'tokio', 'async-trait', 'sqlx', 'wasmtime', 'wat', 'axum'} and name == 'veyndo-kernel':
                assert dependency.get('optional', False), (name, 'Runtime/DB/Wasm capability must stay optional on veyndo-kernel', dep)
            if dep == 'veyndo-kernel' and name not in ('veyndo', 'veyndo-host'):
                assert not dependency.get('features'), (name, 'Only kernel binary/host may enable kernel runtime features', dep)
            if dependency.get('path'):
                assert dep in ALLOWED[name] and Path(dependency['path']).resolve() == OWNERS[dep].resolve(), (name, 'Path dependency escapes its owner', dep)
            elif dep in ALLOWED[name]:
                raise AssertionError((name, 'Domain dependency must use its reviewed local owner', dep))
        assert not any('custom-build' in t['kind'] for t in package['targets']), (name, 'Unreviewed domain build script')


# The `veyndo` command-line client is its own Cargo workspace (its executable shares the server's
# name, so it must never share a target directory). It is an external client: the generated SDK
# is its only local dependency, and it never links a component, the server or a database driver.
CLI = ROOT / 'sdks/cli'
CLI_EXTERNAL = {'clap', 'clap_complete', 'serde', 'serde_json', 'tokio', 'sha2', 'rpassword'}


def check_cli(packages):
    assert [p['name'] for p in packages] == ['veyndo-cli'], 'The CLI workspace holds exactly the client crate'
    package = packages[0]
    assert Path(package['manifest_path']).resolve() == CLI / 'Cargo.toml', 'Wrong CLI owner directory'
    for target in package['targets']:
        assert Path(target['src_path']).resolve().is_relative_to(CLI), 'CLI target escapes its owner'
        assert 'custom-build' not in target['kind'], 'Unreviewed CLI build script'
    for dependency in package['dependencies']:
        name = dependency['name']
        if dependency.get('path'):
            assert name == 'veyndo-sdk' and Path(dependency['path']).resolve() == OWNERS['veyndo-sdk'].resolve(), \
                ('The CLI reaches the platform only through the generated SDK', name)
        else:
            assert name in CLI_EXTERNAL, ('Unreviewed CLI dependency capability', name)


def cli_negative_controls(packages):
    import copy
    count = 0
    for name, path in (('veyndo-core', str(ROOT / 'components/core')), ('sqlx', None)):
        forged = copy.deepcopy(packages)
        forged[0]['dependencies'].append({'name': name, 'path': path, 'kind': None})
        try:
            check_cli(forged)
        except AssertionError:
            count += 1
        else:
            raise AssertionError(('CLI boundary accepted', name))
    return count


def build_graph(package, *flags):
    """Combine features for every occurrence of a crate, including renamed dependencies."""
    tree = subprocess.check_output(['cargo', 'tree', '--locked', '--edges', 'normal', '--prefix', 'none',
                                    '--format', '{p}|{f}', '-p', package, *flags], cwd=ROOT, text=True)
    enabled = {}
    for line in tree.splitlines():
        if line.strip():
            owner, features = line.removesuffix(' (*)').rsplit('|', 1)
            enabled.setdefault(owner.split()[0], set()).update(filter(None, features.split(',')))
    return enabled


def check_ports(owner, graph, providers):
    for provider in providers:
        if provider not in graph:
            continue
        # The inventory package explicitly supports a settings-only build.
        if provider == 'veyndo-inventory' and not graph[provider]:
            continue
        raise AssertionError(f'{owner} links optional provider {provider} through its build graph')


def port_boundaries():
    """Each declared port excludes the implementation from the consumer's isolated build."""
    components = json.loads((ROOT / 'components.json').read_text())['components']
    packages = {path.resolve(): name for name, path in OWNERS.items()}
    names = {name: packages.get((ROOT / 'components' / name).resolve()) for name in components}
    pairs = 0
    for name, component in components.items():
        bindings = component['contract'].get('portBindings', {})
        if not bindings:
            continue
        owner = names[name]
        assert owner and all(names[p] for p in bindings), ('Unmapped port owner or provider', name, bindings)
        providers = {names[p] for p in bindings}
        graph = build_graph(owner)
        check_ports(owner, graph, providers)
        if name == 'checkout':
            assert 'veyndo-pos' not in graph, 'Register linked transitively to checkout'
        if name == 'payments':
            assert 'veyndo-customers' not in graph, 'Payments links the customer directory'
        for provider in providers:
            try:
                check_ports(owner, {**graph, provider: {'service'}}, providers)
            except AssertionError:
                pairs += 1
            else:
                raise AssertionError(('Accepted transitive provider', owner, provider))
    return pairs


def main():
    data = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1'], cwd=ROOT))
    check(data['packages'])
    assert 'veyndo-pos' in build_graph('veyndo'), 'Default server lost its register'
    empty = build_graph('veyndo', '--no-default-features')
    assert 'veyndo-pos' not in empty, 'Reduced server still links register'
    assert {'veyndo-kernel', 'veyndo-host'} <= set(empty), 'Empty kernel host missing kernel/host crates'
    forbidden_domain = {'veyndo-catalog', 'veyndo-checkout', 'veyndo-orders', 'veyndo-customers', 'veyndo-marketing', 'veyndo-shop', 'veyndo-pricing', 'veyndo-inventory', 'veyndo-payments', 'veyndo-shipping', 'veyndo-b2b', 'veyndo-pos'}
    assert forbidden_domain.isdisjoint(empty), sorted(forbidden_domain & set(empty))
    for enabled in (set(), {'pos'}, {'b2b'}, {'pos', 'b2b'}):
        flags = ['--no-default-features', '--features', ','.join(sorted(enabled | {'commerce'}))]
        graph = build_graph('veyndo', *flags)
        assert {m for m in ('pos', 'b2b') if 'veyndo-'+m in graph} == enabled, enabled
    pairs = port_boundaries()
    small = build_graph('veyndo-modules')
    assert {name for name in small if name.startswith('veyndo')} == {
        'veyndo-modules', 'veyndo-host', 'veyndo-pricing', 'veyndo-kernel', 'veyndo-geography'}
    assert not any(name.startswith('sqlx') for name in small), 'Database driver in standalone provider'
    from workspace_boundary_tests import negative_controls
    count = negative_controls(data['packages']) + pairs
    cli = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1', '--manifest-path',
         str(CLI / 'Cargo.toml')], cwd=ROOT))
    check_cli(cli['packages'])
    count += cli_negative_controls(cli['packages'])
    print(f'PASS Cargo owner/dependency boundaries and the CLI client boundary; {pairs} port bindings; {count} bypass negative controls')


if __name__ == '__main__':
    main()
