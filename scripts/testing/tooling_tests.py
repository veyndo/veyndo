#!/usr/bin/env python3
"""Verification helpers reject coverage gaps and emit literal CI environment values."""
import json
import tempfile
import copy
import importlib.util
import re
from pathlib import Path
from types import SimpleNamespace
import subprocess
import sys
import unittest
import socket
from unittest.mock import patch
import runtime

sys.path.insert(0, str(Path(__file__).resolve().parent))
from coverage_report import component_coverage, component_of, component_violations, ratchet, read_frontend, read_reports, violations
from source_inventory import responsibility


class OwnedRuntime(unittest.TestCase):
    def test_suites_refuse_a_server_binary_older_than_its_sources(self):
        import os
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / 'src').mkdir()
            source = root / 'src' / 'main.rs'
            source.write_text('fn main() {}')
            binary = root / 'veyndo'
            binary.write_text('built')
            with patch.object(runtime, 'ROOT', root):
                os.utime(source, (100, 100))
                os.utime(binary, (200, 200))
                self.assertIsNone(runtime.stale_binary(binary, ('src',)))
                os.utime(source, (300, 300))
                self.assertEqual(runtime.stale_binary(binary, ('src',)), source)
                self.assertEqual(runtime.stale_binary(root / 'missing', ('src',)), root / 'missing')

    def test_outbox_rehearsal_refuses_named_databases_before_sql(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        from testing.outbox_cases import tenant_schedules
        for database in ('commerce', 'veyndo_business_ui_20261016', 'restored_shop', 'production'):
            with self.subTest(database=database), patch.dict('os.environ', {'TEST_DATABASE': database}):
                with patch('testing.outbox_cases.subprocess.run') as execute:
                    with self.assertRaises(AssertionError):
                        tenant_schedules()
                    execute.assert_not_called()

    def test_ci_uses_owned_database_and_checks_migration_before_slow_provider_fleet(self):
        root = Path(__file__).resolve().parents[2]
        workflow = (root / '.github/workflows/verify.yml').read_text()
        invocation = next(line for line in workflow.splitlines() if 'python3 scripts/verify_integration.py ' in line)
        self.assertNotIn('--existing-database', invocation)
        suites = json.loads((root / 'scripts/testing/suites.json').read_text())
        self.assertEqual(suites['providers'][0], 'outbox_subscribers')
        self.assertEqual(suites['providers'].count('outbox_subscribers'), 1)

    def test_occupied_port_cannot_masquerade_as_the_child_under_test(self):
        with socket.socket() as listener:
            listener.bind(('127.0.0.1',0)); listener.listen()
            with patch.object(runtime.subprocess,'Popen') as spawn:
                with self.assertRaisesRegex(RuntimeError,'already occupied'):
                    runtime.serve({},f'http://127.0.0.1:{listener.getsockname()[1]}',None)
                spawn.assert_not_called()

    def test_a_started_server_gets_the_common_time_and_a_stopped_one_none(self):
        class Child:
            def __init__(self, *states):
                self.states = list(states)

            def poll(self):
                return self.states.pop(0) if len(self.states) > 1 else self.states[0]

        clock = [0.0]
        def wait(seconds):
            clock[0] += seconds
        def answers_after(seconds):
            def ask():
                if clock[0] < seconds:
                    raise ConnectionRefusedError
            return ask
        with patch.object(runtime.time, 'monotonic', lambda: clock[0]), patch.object(runtime.time, 'sleep', wait):
            slow = Child(None)
            self.assertIs(runtime.await_ready(slow, answers_after(runtime.READY_SECONDS - 1)), slow)
            clock[0] = 0.0
            with self.assertRaisesRegex(RuntimeError, 'stopped during startup; see its log'):
                runtime.await_ready(Child(1), answers_after(5), 'see its log')
            self.assertEqual(clock[0], 0.0)
            with self.assertRaisesRegex(RuntimeError, 'exited before readiness'):
                runtime.await_ready(Child(None, 1), answers_after(0))
            with self.assertRaisesRegex(RuntimeError, 'did not become ready within'):
                runtime.await_ready(Child(None), answers_after(10 * runtime.READY_SECONDS))

    def test_no_registered_suite_has_a_start_limit_of_its_own(self):
        root = Path(__file__).resolve().parents[2]
        # A loop that counts its attempts to reach a health or readiness address is a start limit.
        counted = re.compile(r'for \w+ in range\((?:(?!\n[ \t]*\n|await_ready)[^#]){0,400}?/(?:health|ready)[\'"]')
        self.assertTrue(counted.search("for _ in range(60):\n  try:call('/health');break"))
        self.assertFalse(counted.search("await_ready(process,lambda:call('/health'))"))
        shared = [*(root / 'scripts').rglob('*.py'), *(root / 'extensions/apps').glob('*/tests/*.py')]
        # Two local tools and a check of a built image start no server of a registered suite.
        tools = {'connectors.py', 'product_lab.py', 'hosting_container.py'}
        # The marketplaces app is a pinned copy of its own repository and changes there.
        pinned = root / 'extensions/apps/marketplaces'
        own = [path.name for path in shared if path.name not in tools and pinned not in path.parents and path != Path(__file__).resolve()
               and counted.search(path.read_text())]
        self.assertEqual(own, [])


class ComponentCoverageFloors(unittest.TestCase):
    """Per-component floors: files map to their component, floors only rise, and each gap is refused."""
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        (self.root / 'components.json').write_text(json.dumps({'components': {
            'pricing': {'sources': ['components/pricing']}, 'core': {'sources': ['crates/kernel', 'components/core']},
            'host': {'sources': ['src/main.rs', 'src/apps']}}}))
        rust = lambda name, covered, count: {'filename': str(self.root / name), 'summary': {'lines': {'covered': covered, 'count': count}}}
        self.rust = [rust('components/pricing/src/money.rs', 8, 10), rust('components/pricing/src/discount.rs', 2, 10),
                     rust('crates/kernel/src/lib.rs', 5, 5), rust('src/apps/data.rs', 0, 4), rust('vendor/other.rs', 1, 9)]
        self.frontend = {'total': {}, '/elsewhere/checkout/components/pricing/ui/admin/Prices.tsx': {'lines': {'covered': 3, 'total': 4}}}
        self.measured = component_coverage(self.root, self.rust, self.frontend)

    def tearDown(self):
        self.directory.cleanup()

    def test_files_are_attributed_to_their_component(self):
        pairs = [('components/pricing', 'pricing'), ('src/apps', 'host')]
        self.assertEqual(component_of('components/pricing/src/money.rs', pairs), 'pricing')
        self.assertEqual(component_of('components/checkout/ui/storefront/Cart.tsx', pairs), 'checkout')
        self.assertEqual(component_of('src/apps_extra.rs', pairs), None)
        self.assertEqual(self.measured, {'pricing': {'rust': 50.0, 'frontend': 75.0}, 'core': {'rust': 100.0}, 'host': {'rust': 0.0}})

    def test_measured_values_pass_and_each_regression_fails(self):
        policy = ratchet(self.measured, {}, ['rust', 'frontend'])
        self.assertEqual(component_violations(self.measured, policy, ['rust', 'frontend']), [])
        for component, scope in [('pricing', 'rust'), ('pricing', 'frontend'), ('core', 'rust')]:
            lower = copy.deepcopy(self.measured)
            lower[component][scope] -= 0.5
            self.assertTrue(component_violations(lower, policy, ['rust', 'frontend']), (component, scope))

    def test_a_missing_floor_or_measurement_fails(self):
        policy = ratchet(self.measured, {}, ['rust', 'frontend'])
        del policy['components']['core']
        self.assertTrue(any('no floor' in e for e in component_violations(self.measured, policy, ['rust'])))
        policy = ratchet(self.measured, {}, ['rust', 'frontend'])
        gone = {k: v for k, v in self.measured.items() if k != 'host'}
        self.assertTrue(any('nothing measured' in e for e in component_violations(gone, policy, ['rust'])))

    def test_the_ratchet_never_lowers_a_floor(self):
        policy = ratchet(self.measured, {'components': {'pricing': {'rust': 90.0}}}, ['rust'])
        self.assertEqual(policy['components']['pricing']['rust'], 90.0)
        self.assertEqual(policy['components']['core']['rust'], 100.0)
        self.assertNotIn('frontend', policy['components']['pricing'])
        self.assertTrue(component_violations(self.measured, policy, ['rust']))


class CoverageGates(unittest.TestCase):
    def setUp(self):
        self.metrics = {'frontend': {'lines': 80, 'branches': 70}}
        self.modules = {'transport.ts': {k: 100 for k in ('lines', 'branches', 'functions', 'statements')}}
        self.policy = {'minimums': {'frontend': {'lines': 80, 'branches': 70}}, 'full_modules': ['transport.ts']}

    def test_passes_exact_floor(self):
        self.assertEqual(violations(self.metrics, self.modules, self.policy), [])

    def test_rejects_each_coverage_regression(self):
        for metric in self.metrics['frontend']:
            changed = copy.deepcopy(self.metrics)
            changed['frontend'][metric] -= 1
            self.assertTrue(violations(changed, self.modules, self.policy))

    def test_rejects_missing_fully_covered_module(self):
        self.assertTrue(violations(self.metrics, {}, self.policy))

    def test_rejects_uncovered_branch_in_full_module(self):
        self.modules['transport.ts']['branches'] = 99
        self.assertTrue(violations(self.metrics, self.modules, self.policy))

    def test_full_claim_rejects_unmeasured_scopes_even_with_perfect_totals(self):
        self.metrics['frontend'] = {'lines': 100, 'branches': 100}
        errors = violations(self.metrics, self.modules, self.policy, True)
        self.assertTrue(any('Unmeasured scope' in e for e in errors))

    def test_reports_include_untouched_source_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / 'frontend/src/shared/api/fixture.ts'
            source.parent.mkdir(parents=True)
            source.write_text('export const fixture = 1;')
            python_source = root / 'scripts/fixture.py'
            python_source.parent.mkdir()
            python_source.write_text('fixture = 1')
            scores = {key: {'pct': 100} for key in ('lines', 'branches', 'functions', 'statements')}
            app_source = root / 'extensions/apps/example/studio/View.tsx'
            app_source.parent.mkdir(parents=True)
            app_source.write_text('export const View = () => null;')
            frontend = {'total': scores, str(source): scores, str(app_source): scores}
            rust = {'data': [{'totals': {key: {'percent': 100} for key in ('lines', 'functions', 'regions')}, 'files': []}]}
            python = {'totals': {'covered_lines': 1, 'num_statements': 1, 'covered_branches': 1, 'num_branches': 1},
                      'files': {'scripts/fixture.py': {'summary': {'covered_lines': 1}}}}
            files = {'frontend/coverage/coverage-summary.json': frontend, 'artifacts/coverage/rust.json': rust, 'artifacts/coverage/python.json': python}
            for path, value in files.items():
                target = root / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(json.dumps(value))
            metrics, modules, missing = read_reports(root)
            (root / 'artifacts/coverage/rust.json').unlink()
            ui_metrics, ui_modules, _ = read_frontend(root)
            self.assertEqual(set(ui_metrics), {'frontend'})
            self.assertEqual(ui_modules, modules)
            (root / 'artifacts/coverage/rust.json').write_text(json.dumps(rust))
            self.assertEqual(metrics['frontend']['lines'], 100)
            self.assertIn('frontend/src/shared/api/fixture.ts', modules)
            self.assertIn('extensions/apps/example/studio/View.tsx', modules)
            omitted_app = dict(frontend)
            del omitted_app[str(app_source)]
            (root / 'frontend/coverage/coverage-summary.json').write_text(json.dumps(omitted_app))
            with self.assertRaisesRegex(ValueError, 'extensions/apps/example/studio/View.tsx'):
                read_reports(root)
            (root / 'frontend/coverage/coverage-summary.json').write_text(json.dumps(frontend))
            self.assertEqual(missing['frontend'], [])
            (source.parent / 'untested.ts').write_text('export const untested = 2;')
            with self.assertRaisesRegex(ValueError, 'untested.ts'):
                read_reports(root)

    def test_reports_cannot_omit_a_python_service(self):
        # The manifest check in read_reports is exercised by the synthetic report above.
        # Check its independent Python source scope with a real temporary service file.
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'frontend/coverage').mkdir(parents=True)
            (root / 'artifacts/coverage').mkdir(parents=True)
            (root / 'extensions/services').mkdir(parents=True)
            (root / 'extensions/services/missing.py').write_text('value = 1')
            scores = {key: {'pct': 100} for key in ('lines', 'branches', 'functions', 'statements')}
            (root / 'frontend/coverage/coverage-summary.json').write_text(json.dumps({'total': scores}))
            (root / 'artifacts/coverage/rust.json').write_text(json.dumps({'data': [{'totals': {key: {'percent': 100} for key in ('lines', 'functions', 'regions')}, 'files': []}]}))
            (root / 'artifacts/coverage/python.json').write_text(json.dumps({'totals': {'covered_lines': 0, 'num_statements': 0, 'covered_branches': 0, 'num_branches': 0}, 'files': {}}))
            with self.assertRaisesRegex(ValueError, 'missing.py'):
                read_reports(root)

    def test_inventory_reads_the_actual_style_wasm_and_html_contracts(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'fixture'
            cases = [('/* Ordered Studio layout. */', 'Ordered Studio layout.'),
                     ('/** Scoped request transport. */', 'Scoped request transport.'),
                     (';; Quantity guard.\n(module)', 'Quantity guard.'),
                     ('<html><title>Product Lab</title></html>', 'Isolated app interface: Product Lab'),
                     ('<!doctype html>', 'Independent app entry; see extensions/README.md for its public contract.')]
            for source, expected in cases:
                path.write_text(source)
                self.assertEqual(responsibility(path), expected)

    def test_env_conversion_does_not_execute_shell_text(self):
        helper = Path(__file__).with_name('coverage_env.py')
        result = subprocess.run([sys.executable, str(helper)], input="RUSTFLAGS='-C instrument-coverage'\nLLVM_PROFILE_FILE='/tmp/a $(false).profraw'\n", text=True, capture_output=True, check=True)
        self.assertEqual(result.stdout, 'RUSTFLAGS=-C instrument-coverage\nLLVM_PROFILE_FILE=/tmp/a $(false).profraw\n')

    def test_env_conversion_rejects_multiline_and_invalid_assignments(self):
        helper = Path(__file__).with_name('coverage_env.py')
        for value in ["BAD-NAME='value'", "RUSTFLAGS='one\ntwo'", "RUSTFLAGS=one two"]:
            result = subprocess.run([sys.executable, str(helper)], input=value, text=True, capture_output=True)
            self.assertNotEqual(result.returncode, 0)


class PlaygroundSafety(unittest.TestCase):
    def test_setup_refuses_remote_origins_before_credentials_are_used(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        from playground import Client
        for origin in ('https://example.com', 'http://127.0.0.1.evil.test', 'http://user:secret@localhost', 'http://localhost/path', 'http://localhost?token=secret'):
            with self.subTest(origin=origin), self.assertRaises(ValueError):
                Client(origin)
        self.assertEqual(Client('http://127.0.0.1:8787/').base, 'http://127.0.0.1:8787')

    def test_private_state_permissions_and_symlink_refusal(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        from playground import private_write
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / 'state.json'
            target.write_text('old')
            target.chmod(0o644)
            private_write(target, {'workspace': 'playground-example'})
            self.assertEqual(target.stat().st_mode & 0o777, 0o600)
            link = Path(directory) / 'link.json'
            link.symlink_to(target)
            with self.assertRaises(OSError):
                private_write(link, {'workspace': 'wrong'})
            self.assertEqual(json.loads(target.read_text())['workspace'], 'playground-example')


class HostingChecks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

    def test_edge_denial_never_becomes_a_successful_application_gate(self):
        import io
        import contextlib
        from hosting_check import check
        calls = []
        def opener(request, timeout):
            calls.append(request)
            response = io.BytesIO(b'{"status":"ok"}' if len(calls) == 1 else
                                  b'{"error":"unauthorized"}' if len(calls) == 2 else b'Forbidden')
            response.status = [200, 401, 403][len(calls) - 1]
            response.headers = {"Content-Type": "text/plain" if len(calls) == 3 else "application/json"}
            return response
        output = io.StringIO()
        with contextlib.redirect_stdout(output), self.assertRaisesRegex(ValueError, "does not verify the API gate"):
            check("https://fixture.example", opener)
        self.assertNotIn("gates verified", output.getvalue())
        probe = json.loads(calls[-1].data)
        self.assertEqual(set(probe), {"email", "name", "password", "workspaceId"})
        self.assertNotIn('@', probe['email'])
        self.assertEqual(probe['password'], '')
        self.assertEqual(calls[-1].get_method(), "POST")

    def test_status_shape_and_size_failures_have_bounded_diagnostics(self):
        import io
        from hosting_check import reply
        for status, payload, message in [(422, b'{}', "expected HTTP 403"),
                                         (403, b'[]', "JSON object required"),
                                         (403, b'x' * 65537, "exceeds 64 KiB")]:
            with self.subTest(status=status, message=message):
                response = io.BytesIO(payload)
                response.status = status
                response.headers = {"Content-Type": "application/json"}
                with self.assertRaisesRegex(ValueError, message):
                    reply(response, "/api/auth/register", 403)

    def test_expected_json_health_and_denials_keep_the_original_success_contract(self):
        import io
        from hosting_check import reply
        for path, status, data in [("/health", 200, {"status": "ok"}),
                                   ("/api/platform/overview", 401, {"error": "unauthorized"}),
                                   ("/api/auth/register", 403, {"error": "forbidden"})]:
            with self.subTest(path=path):
                response = io.BytesIO(json.dumps(data).encode())
                response.status = status
                response.headers = {"Content-Type": "application/json"}
                self.assertEqual(reply(response, path, status), status)


class WorkspaceCoverage(unittest.TestCase):
    def test_unmeasured_extracted_library_and_app_remain_visible(self):
        from coverage_report import rust_gaps
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ('src/main.rs', 'components/pricing/src/domain/money.rs', 'extensions/apps/example/src/lib.rs'):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text('// fixture')
            emitted = [{'filename': str(root / 'src/main.rs')}]
            self.assertEqual(rust_gaps(root, emitted), [
                'components/pricing/src/domain/money.rs', 'extensions/apps/example/src/lib.rs'])


class BuildProjectServerFlags(unittest.TestCase):
    def test_compile_server_always_requests_commerce_feature_for_reduced_builds(self):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        import build_project
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'target' / 'debug').mkdir(parents=True)
            exe = root / 'target' / 'debug' / 'veyndo'
            exe.write_text('bin')
            lock = root / 'project.lock.json'
            calls = []
            def fake_run(cmd, cwd=None, check=False):
                calls.append(list(cmd))
            def fake_read(binary, *args):
                if args[0] == '--project-lock':
                    return json.dumps({'lock': {'selected': {'modules': ['core.a', 'pos']}}})
                return json.dumps(['core.a'])
            with patch.object(build_project, 'ROOT', root), \
                 patch.object(build_project, 'optional_modules', return_value={'pos', 'b2b'}), \
                 patch.object(build_project, 'read', side_effect=fake_read), \
                 patch.object(build_project.subprocess, 'run', side_effect=fake_run):
                selected = build_project.compile_server(root / 'veyndo.json', root / 'out', lock)
            self.assertEqual(selected, ['core.a', 'pos'])
            reduced = calls[1]
            self.assertIn('--no-default-features', reduced)
            features = reduced[reduced.index('--features') + 1].split(',')
            self.assertIn('commerce', features)
            self.assertIn('pos', features)
            self.assertNotIn('b2b', features)


class DerivedLists(unittest.TestCase):
    """A list of what the server or the connector offers is read from its source and never kept a second time."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

    def test_a_static_host_sends_every_path_of_the_server_to_it(self):
        import prepare_vercel
        origin = 'https://commerce.example.test'
        config = prepare_vercel.configuration(origin)

        def destination(path):
            for rule in config['rewrites']:
                source = rule['source']
                below = source.removesuffix('/:path*')
                if path == source or source != below and path.startswith(below + '/'):
                    return rule['destination'].split('/:path*')[0]
            return None

        for path in ('/v1/storefront/products', '/v1/openapi.json', '/graphql', '/onx/mcp', '/oauth/agent/token', '/feeds/shop/id/token',
                     '/app-ui/mcp-view', '/channel-preview/end', '/products/mug', '/products/mug/blue-mug', '/api', '/store-api/product',
                     '/mcp', '/ucp/checkout-sessions', '/.well-known/oauth-protected-resource/mcp', '/media/mug-front.svg', '/health'):
            with self.subTest(path=path):
                self.assertEqual(destination(path), origin + '/' + path.split('/')[1])
        for path in ('/', '/studio', '/apiary', '/collection/mugs'):
            with self.subTest(path=path):
                self.assertEqual(destination(path), '/index.html')
        for path in prepare_vercel.served():
            with self.subTest(path=path):
                self.assertTrue(destination(path).startswith(origin))

    def test_the_local_service_map_names_every_app_the_connector_hosts(self):
        import connectors
        apps = connectors.hosted()
        self.assertEqual(len(apps), len(set(apps)))
        self.assertTrue({'email', 'webhooks', 'slack'} <= set(apps))
        with tempfile.TemporaryDirectory() as directory:
            run = Path(directory)
            with patch.object(connectors, 'RUNTIME', run), patch.object(connectors, 'STATE', run / 'connector-env.json'):
                connectors.configuration()
            written = json.loads((run / 'connector-services.json').read_text())
        self.assertEqual(set(written), set(apps))
        self.assertTrue(all(row['url'].endswith('/' + app) and row['token'] for app, row in written.items()))


def loose_claims(sql):
    """Row-locking selections with a limit that stand beside the changed table. The planner may run such a selection once per
    row it compares, and each run locks rows of its own."""
    import re
    return re.findall(r'\b(?:FROM|USING|JOIN|,)\s*\(\s*SELECT\b(?:(?!\bSELECT\b)[^;"])*?\bLIMIT\b(?:(?!\bSELECT\b)[^;"])*?\bFOR\s+(?:NO\s+KEY\s+)?UPDATE\b', sql, re.S | re.I)


class OwnInstallations(unittest.TestCase):
    def test_an_installation_has_public_addresses_only_when_its_suite_names_them(self):
        import os
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        from testing.installation import Installation
        around = {'SHOP_DOMAIN_SUFFIX': 'shops.example.test', 'CANONICAL_DOMAIN': 'example.test', 'LEGACY_DOMAINS': 'old.example.test'}
        with patch.dict(os.environ, around):
            self.assertEqual(around.keys() & Installation('loopback', '11' * 32).env.keys(), set())
            asked = Installation('named', '11' * 32, SHOP_DOMAIN_SUFFIX='mine.example.test')
            self.assertEqual(asked.env['SHOP_DOMAIN_SUFFIX'], 'mine.example.test')


class QueueClaims(unittest.TestCase):
    def test_a_claim_locks_only_the_jobs_it_returns(self):
        loose = 'UPDATE q SET s=1 FROM (SELECT id FROM q WHERE s=0 ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED) n WHERE q.id=n.id'
        kept = 'WITH n AS MATERIALIZED (SELECT id FROM q WHERE s=0 ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED) UPDATE q SET s=1 FROM n WHERE q.id=n.id'
        self.assertEqual(len(loose_claims(loose)), 1)
        self.assertEqual(len(loose_claims(loose.replace('UPDATE q SET s=1 FROM', 'DELETE FROM q USING'))), 1)
        self.assertEqual(loose_claims(kept), [])
        root = Path(__file__).resolve().parents[2]
        files = [p for folder in ('src', 'components', 'crates', 'extensions') for kind in ('*.rs', '*.sql')
                 for p in (root / folder).rglob(kind) if not {'node_modules', 'target'} & set(p.parts)]
        self.assertGreater(len(files), 1000)
        found = [str(p.relative_to(root)) for p in files if loose_claims(p.read_text())]
        self.assertEqual(found, [], 'Write the selection as WITH next AS MATERIALIZED (...)')


class WorkerRoles(unittest.TestCase):
    def test_no_background_job_decides_by_itself_which_role_runs_it(self):
        root = Path(__file__).resolve().parents[2]
        readers = [str(p.relative_to(root)) for folder in ('src', 'components', 'crates') for p in (root / folder).rglob('*.rs')
                   if '"PROCESS_ROLE"' in p.read_text()]
        # The start of the process reads its role; an empty project asks whether one was set and then refuses to start.
        self.assertEqual(sorted(readers), ['crates/host/src/process.rs', 'src/bootstrap.rs'],
                         'src/workers/jobs.rs names the role of every background job')


class DatabaseClient(unittest.TestCase):
    def test_a_url_of_another_server_never_reaches_the_test_container(self):
        from database import client
        ours = {'TEST_DB_CONTAINER': 'pg', 'DATABASE_URL': 'postgres://u:p@127.0.0.1:15432/commerce'}
        with patch.dict('os.environ', ours, clear=True):
            command = client('postgres://u:p@127.0.0.1:15432/scratch', 'pg_dump')
            self.assertEqual(command[:4], ['docker', 'exec', '-i', 'pg'])
            self.assertIn('postgres://u:p@127.0.0.1:5432/scratch', command)
            for other in ('postgres://u:p@127.0.0.1:15433/scratch', 'postgres://u:p@db.example:15432/scratch'):
                with self.subTest(url=other), self.assertRaises(ValueError):
                    client(other)


class LoadNetworkVerdicts(unittest.TestCase):
    """The database side of scripts/load_network.py, without Docker."""

    @classmethod
    def setUpClass(cls):
        spec = importlib.util.spec_from_file_location('load_network', runtime.ROOT / 'scripts/load_network.py')
        cls.module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cls.module)

    def test_server_and_clients_get_distinct_fixed_addresses(self):
        plan = self.module.addresses('203.0.113.0/26', 8)
        fixed = [plan['server'], *plan['clients']]
        self.assertEqual((fixed[0], fixed[1], fixed[-1]), ('203.0.113.2', '203.0.113.3', '203.0.113.10'))
        self.assertEqual((len(set(fixed)), plan['dynamic']), (9, '203.0.113.32/27'))
        for subnet, clients in (('203.0.113.0/28', 8), ('203.0.113.0/26', 40)):
            with self.subTest(subnet=subnet), self.assertRaises(SystemExit):
                self.module.addresses(subnet, clients)

    def test_a_result_of_one_machine_says_that_it_is_no_acceptance_for_two_hosts(self):
        network = self.module.LoadNetwork.__new__(self.module.LoadNetwork)
        network.args = SimpleNamespace(subnet='203.0.113.0/26', server_image='server', server_env=[])
        network.plan = {'server': '203.0.113.2', 'clients': ['203.0.113.3']}
        network.container = lambda service: service
        with patch.object(self.module, 'docker', return_value='{}'):
            host = network.host({'plan': 'standard'}, {})
        self.assertIs(host['acceptance']['twoHosts'], False)
        self.assertIn('one Docker host', host['acceptance']['reason'])

    def test_the_database_must_hold_exactly_the_confirmed_orders_and_their_stock(self):
        findings = self.module.database_findings
        before = {'stock': 3, 'orders': ['old']}
        sold = {'stock': 0, 'orders': ['old', 'a', 'b', 'c']}
        self.assertEqual(findings(before, sold, ['a', 'b', 'c'], 3), [])
        for message, after, confirmed, units in (
                ('stock 3 -> 1', {**sold, 'stock': 1}, ['a', 'b', 'c'], 3),
                ('stock 3 -> -1', {**sold, 'stock': -1}, ['a', 'b', 'c'], 4),
                ('already named', sold, ['a', 'b', 'c', 'c'], 3),
                ('never confirmed', sold, ['a', 'b'], 3),
                ('not in the database', {**sold, 'orders': ['old', 'a', 'b']}, ['a', 'b', 'c'], 3)):
            with self.subTest(message):
                self.assertIn(message, ' '.join(findings(before, after, confirmed, units)))

    def test_the_result_says_how_long_the_docker_host_waited(self):
        reading = 'io:full avg10=1.00 avg60=2.00 avg300=3.00 total={}\ncpu:some avg10=9.00 avg60=8.00 avg300=7.00 total={}'
        stalled = self.module.stalled
        self.assertEqual(stalled(reading.format(1_000_000, 0), reading.format(31_000_000, 600_000), 60),
                         {'ioStalledPercent': 50.0, 'cpuStalledPercent': 1.0})
        self.assertEqual(stalled('', '', 60), {})  # a kernel without pressure accounting

    def test_one_cart_confirmed_by_every_client_is_one_order(self):
        findings = self.module.same_order_findings
        answers = [{'address': f'203.0.113.{n}', 'status': 200, 'orderId': 'a'} for n in (3, 4)]
        self.assertEqual(findings(answers, ['a'], True), [])
        refused = [answers[0], {**answers[1], 'status': 409, 'orderId': None}]
        self.assertEqual(findings(refused, ['a'], False), [])
        for message, changed, orders, one_key in (
                ('same key was refused', refused, ['a'], True),
                ('2 orders for one cart', [answers[0], {**answers[1], 'orderId': 'b'}], ['a', 'b'], True),
                ('told about 1 orders', answers, ['a', 'b'], False),
                ('server errors', [answers[0], {**answers[1], 'status': 500, 'orderId': None}], ['a'], False),
                ('shared an address', [answers[0], answers[0]], ['a'], True)):
            with self.subTest(message):
                self.assertIn(message, ' '.join(findings(changed, orders, one_key)))


if __name__ == '__main__':
    unittest.main()
