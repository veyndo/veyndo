#!/usr/bin/env python3
"""Negative controls for a release: an unallowed licence, a removed notice, an image behind a sign-in and a fixed address of ours each stop it."""
from fnmatch import fnmatchcase
from http.server import BaseHTTPRequestHandler, HTTPServer
import io
import json
import os
from pathlib import Path
import re
import sys
import tarfile
from tempfile import TemporaryDirectory
import threading
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from distribution import addresses, image, names, notices, policy, registry, shipped
import distribution_inventory as inventory

RULES = policy.load()


def package(licence, name='sample', ecosystem='cargo'):
    return {'ecosystem': ecosystem, 'name': name, 'version': '1.0.0', 'licence': licence, 'images': ['commerce'], 'checksum': '00'}


def used(licence, **changes):
    return policy.decide(package(licence, **changes), RULES)[0]


class LicencePolicy(unittest.TestCase):
    def test_a_choice_passes_through_its_allowed_branch(self):
        self.assertEqual(used('MIT OR GPL-3.0'), ['MIT'])
        self.assertEqual(used('GPL-3.0 OR (Apache-2.0 AND ISC)'), ['Apache-2.0', 'ISC'])
        self.assertEqual(used('MIT/Apache-2.0'), ['MIT'])
        self.assertEqual(used('Apache-2.0 WITH LLVM-exception'), ['Apache-2.0 WITH LLVM-exception'])

    def test_joined_terms_need_every_part(self):
        for expression in ('MIT AND GPL-3.0', '(MIT OR Apache-2.0) AND GPL-3.0', 'GPL-2.0 WITH Classpath-exception-2.0'):
            with self.assertRaisesRegex(policy.Refused, 'cargo package sample 1.0.0'):
                used(expression)

    def test_missing_unknown_and_unreadable_licences_name_the_package(self):
        for value in (None, '', '   ', 'Custom-1.0', 'SEE LICENSE IN LICENSE', 'MIT OR', '(MIT', 'MIT Apache-2.0', {'type': 'MIT'}):
            with self.assertRaisesRegex(policy.Refused, 'npm package nameless 1.0.0'):
                used(value, name='nameless', ecosystem='npm')

    def test_exceptions_hold_for_one_package_and_need_a_reason(self):
        self.assertEqual(policy.decide(package('MPL-2.0', name='cssparser'), RULES)[0], ['MPL-2.0'])
        with self.assertRaises(policy.Refused):
            used('MPL-2.0')
        with self.assertRaises(policy.Refused):
            used('MPL-2.0', name='cssparser', ecosystem='npm')
        with TemporaryDirectory() as folder:
            path = Path(folder) / 'policy.json'
            path.write_text(json.dumps({**RULES, 'exceptions': [{**RULES['exceptions'][0], 'reason': ''}]}))
            with self.assertRaisesRegex(ValueError, 'needs a reason'):
                policy.load(path)

    def test_a_gpl_package_among_the_shipped_ones_stops_the_run(self):
        record = json.loads(notices.RECORD.read_text())['packages']
        inventory.judge([dict(row) for row in record], RULES)
        with self.assertRaisesRegex(policy.Refused, r"cargo package copyleft 1\.0\.0 is offered under 'GPL-3\.0'"):
            inventory.judge([dict(row) for row in record] + [package('GPL-3.0', name='copyleft')], RULES)

    def test_an_exception_without_a_shipped_package_is_stale(self):
        record = [row for row in json.loads(notices.RECORD.read_text())['packages'] if row['name'] != 'selectors']
        with self.assertRaisesRegex(ValueError, 'cargo selectors'):
            inventory.judge([dict(row) for row in record], RULES)


class ShippedCrates(unittest.TestCase):
    def test_features_come_from_the_dockerfile(self):
        self.assertEqual(shipped.cargo_build('RUN cargo build --release --locked --bin veyndo\n'), ('veyndo', 'veyndo', []))
        self.assertEqual(shipped.cargo_build('RUN cargo build --locked --no-default-features --features b2b --bin veyndo'),
                         ('veyndo', 'veyndo', ['--no-default-features', '--features', 'b2b']))
        self.assertEqual(shipped.cargo_build('RUN cargo build --locked --release --package other --bin tool'), ('other', 'tool', []))
        for command in ('cargo build --release --bin veyndo', 'cargo build --locked --bin a --profile odd'):
            with self.assertRaises(ValueError):
                shipped.cargo_build(command)

    def test_only_reachable_crates_count_as_linked(self):
        rows, edges = shipped.cargo_graph('0veyndo v1.0.0 (/w)|\n1one v1.0.0|MIT\n2two v2.0.0|ISC\n1three v3.0.0|\n2two v2.0.0|ISC (*)\n')
        self.assertEqual(shipped.reachable(edges, ['one 1.0.0']), {'one 1.0.0', 'two 2.0.0'})
        self.assertIsNone(rows['three 3.0.0']['licence'])
        self.assertTrue(rows['veyndo 1.0.0']['local'])

    def test_a_folder_of_the_repository_under_another_licence_needs_a_vendored_entry(self):
        with TemporaryDirectory() as folder:
            path = Path(folder).resolve()
            row = {'name': 'copied', 'version': '1.0.0', 'local': str(path)}
            for licence, stated in (('license = "GPL-3.0"', 'GPL-3.0'), ('license-file = "COPYING"', 'COPYING'), ('', 'no licence')):
                (path / 'Cargo.toml').write_text(f'[package]\nname = "copied"\nversion = "1.0.0"\n{licence}\n')
                with self.assertRaisesRegex(ValueError, rf'cargo package copied 1\.0\.0 in \S+ \({stated}\)'):
                    shipped.own_crates([row], {}, RULES)
                listed = {'vendored': [{'paths': [os.path.relpath(path, shipped.ROOT)]}]}
                self.assertEqual(shipped.own_crates([row], {}, listed), ['copied'])
            (path / 'Cargo.toml').write_text('[package]\nname = "copied"\nversion = "1.0.0"\nlicense-file.workspace = true\n')
            self.assertEqual(shipped.own_crates([row], {}, RULES), ['copied'])

    def test_every_image_of_the_record_links_crates(self):
        summary = json.loads(notices.RECORD.read_text())['summary']
        self.assertTrue(all(count > 100 for count in summary['crates'].values()), summary)


class PullRequests(unittest.TestCase):
    def test_a_change_of_what_ships_is_measured_before_it_is_merged(self):
        workflow = (shipped.ROOT / '.github/workflows/preview-image.yml').read_text()
        listed = re.findall(r"^      - '([^']+)'$", workflow.split('pull_request:')[1].split('workflow_dispatch:')[0], re.M)
        deciding = [*shipped.IMAGES.values(), 'deploy/Dockerfile.verifier', 'Cargo.lock', 'Cargo.toml', 'components/core/Cargo.toml',
                    'frontend/package-lock.json', 'frontend/package.json', 'frontend/vite.config.ts', 'frontend/scripts/shipped-packages.ts',
                    'deploy/licenses/policy.json', 'deploy/verifier/package-lock.json']
        self.assertEqual([path for path in deciding if not any(fnmatchcase(path, pattern.replace('**/', '*')) for pattern in listed)], [])
        self.assertTrue(all((shipped.ROOT / path).is_file() for path in deciding))


class VerifierTools(unittest.TestCase):
    def test_the_packaged_verifier_uses_the_versions_of_the_frontend(self):
        """The image must type-check and measure pages exactly like the source runner, whose tools are the frontend's."""
        locks = [json.loads((shipped.ROOT / path).read_text())['packages'] for path in ('deploy/verifier/package-lock.json', 'frontend/package-lock.json')]
        ours, theirs = ({path: row['integrity'] for path, row in lock.items() if path and 'integrity' in row} for lock in locks)
        # The source runner is driven from Python, so only the image needs this driver.
        self.assertEqual({path for path in ours if ours[path] != theirs.get(path)}, {'node_modules/playwright-core'})


class NoticeTexts(unittest.TestCase):
    def archive(self, folder, files):
        path = Path(folder) / 'sample-1.0.0.crate'
        with tarfile.open(path, 'w:gz') as archive:
            for name, data in files.items():
                entry = tarfile.TarInfo(f'sample-1.0.0/{name}')
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
        return path

    def test_texts_come_only_from_an_archive_with_the_locked_checksum(self):
        manifest = b'[package]\nname="sample"\nversion="1.0.0"\nlicense="MIT"\nauthors=["Ada"]\n'
        with TemporaryDirectory() as folder:
            path = self.archive(folder, {'Cargo.toml': manifest, 'LICENSE-MIT': b'Copyright (c) Ada', 'src/copying.rs': b'fn main() {}'})
            row = dict(package('MIT'), checksum=inventory.sha(path.read_bytes()))
            found = notices.read_archive(row, notices.verified_archive(row, [path]))
            self.assertEqual(found['texts'], [('LICENSE-MIT', 'Copyright (c) Ada')])
            path.write_bytes(path.read_bytes() + b'changed')
            with self.assertRaisesRegex(notices.Missing, 'sample 1.0.0'):
                notices.verified_archive(row, [path])

    def test_committed_notices_fit_the_record(self):
        record = inventory.check_record(RULES)
        text = notices.NOTICES.read_text()
        self.assertEqual(text.count('\n\n' + '=' * 78 + '\nText '), len({t for r in record['packages'] + record['vendored'] for t in r['texts']}
                         | {inventory.sha((inventory.ROOT / row['path'] / 'LICENSE').read_text().strip().encode())
                            for row in json.loads((inventory.ROOT / 'components.lock.json').read_text())['components'].values()}))


class FinishedImage(unittest.TestCase):
    record = json.loads(notices.RECORD.read_text())

    def contents(self, kind='commerce'):
        files = {f'app/{name}': data for name, data in image.repository_notices().items()}
        crates = [row for row in self.record['packages'] if row['ecosystem'] == 'cargo' and kind in row['images']]
        if kind == 'verifier':
            files.update({'app/licenses/node.txt': b'Copyright Node.js contributors',
                          'ms-playwright/chromium_headless_shell-1/linux/LICENSE.headless_shell': b'Copyright The Chromium Authors'})
        else:
            files[image.LAYOUT[kind]['binary']] = b'\0'.join(
                f'/usr/local/cargo/registry/src/index.crates.io-1/{row["name"]}-{row["version"]}/src/lib.rs'.encode() for row in crates)
            files[f'app/{image.STANDARD_LIBRARY}'] = b'Copyright notices for the Rust standard library'
        for bundle in ('main', 'mcp', 'gallery') if kind == 'commerce' else ():
            packages = ['node_modules/' + row['name'] for row in self.record['packages'] if bundle in row.get('bundles', [])]
            files[f'app/frontend/dist/licenses/{bundle}.json'] = json.dumps({'packages': packages}).encode()
        files['var/lib/dpkg/status'] = b'Package: curl\nStatus: install ok installed\n\nPackage: gone\nStatus: deinstall ok config-files\n'
        files['usr/share/doc/curl/copyright'] = b'notice'
        return files

    def problems(self, files, kind='commerce'):
        stream = io.BytesIO()
        with tarfile.open(fileobj=stream, mode='w') as archive:
            for name, data in files.items():
                entry = tarfile.TarInfo(name)
                entry.size = len(data)
                archive.addfile(entry, io.BytesIO(data))
        stream.seek(0)
        return image.problems(kind, *image.read(stream, image.LAYOUT[kind]), self.record)

    def test_complete_images_pass(self):
        self.assertEqual(self.problems(self.contents()), [])
        self.assertEqual(self.problems(self.contents('connectors'), 'connectors'), [])
        self.assertEqual(self.problems(self.contents('verifier'), 'verifier'), [])

    def test_a_program_without_its_notices_stops_the_run(self):
        for name, program in (('app/licenses/node.txt', 'Node.js'),
                              ('ms-playwright/chromium_headless_shell-1/linux/LICENSE.headless_shell', 'Chromium')):
            for change in (None, b''):
                files = self.contents('verifier')
                del files[name]
                if change is not None:
                    files[name] = change
                self.assertEqual(self.problems(files, 'verifier'), [f'the notices of {program} are missing'])

    def test_a_removed_or_changed_notice_stops_the_run(self):
        for name in ('app/licenses/THIRD_PARTY_NOTICES.txt', 'app/LICENSE', 'app/THIRD_PARTY.md',
                     'app/licenses/countries-list.txt', f'app/{image.STANDARD_LIBRARY}', 'usr/share/doc/curl/copyright'):
            files = self.contents()
            del files[name]
            found = self.problems(files)
            self.assertEqual(len(found), 1, name)
        files = self.contents()
        files['app/licenses/THIRD_PARTY_NOTICES.txt'] += b'x'
        self.assertIn('differs from the repository', self.problems(files)[0])

    def test_uncovered_code_in_the_image_stops_the_run(self):
        files = self.contents()
        files['app/veyndo'] += b'\0/usr/local/cargo/registry/src/index.crates.io-1/unlisted-9.9.9/src/lib.rs'
        self.assertIn('unlisted 9.9.9', self.problems(files)[0])
        files = self.contents()
        files['app/frontend/dist/licenses/main.json'] = json.dumps({'packages': ['node_modules/unlisted']}).encode()
        self.assertIn('unlisted', self.problems(files)[0])
        files = self.contents()
        files['app/veyndo'] = b'stripped'
        self.assertIn('would prove nothing', self.problems(files)[0])
        files = self.contents()
        files['usr/bin/python3.11'] = b''
        self.assertIn('Python', self.problems(files)[0])


class Registry(BaseHTTPRequestHandler):
    """A registry that hands anonymous tokens only for the public repository."""

    def log_message(self, *_):
        pass

    def answer(self, status, body, headers=None):
        data = json.dumps(body).encode()
        self.send_response(status)
        for name, value in (headers or {}).items():
            self.send_header(name, value)
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        host = f'http://127.0.0.1:{self.server.server_port}'
        if self.path.startswith('/token'):
            public = 'owner%2Fpublic' in self.path
            return self.answer(200 if public else 403, {'token': 'anonymous'} if public else {'errors': [{'code': 'DENIED'}]})
        if self.headers.get('Authorization') != 'Bearer anonymous':
            scope = 'repository:' + self.path.split('/v2/')[1].split('/manifests')[0].split('/blobs')[0] + ':pull'
            return self.answer(401, {}, {'WWW-Authenticate': f'Bearer realm="{host}/token",service="test",scope="{scope}"'})
        if '/blobs/' in self.path:
            return self.answer(200, {'os': 'linux', 'architecture': self.server.architecture})
        return self.answer(200, {'config': {'digest': 'sha256:' + 'a' * 64}, 'layers': []})


class AnonymousLoad(unittest.TestCase):
    def setUp(self):
        self.server = HTTPServer(('127.0.0.1', 0), Registry)
        self.server.architecture = 'amd64'
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.host = f'127.0.0.1:{self.server.server_port}'

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()

    def test_an_image_behind_a_sign_in_stops_the_run(self):
        self.assertEqual(list(registry.anonymous_image(f'{self.host}/owner/public:preview')), ['linux/amd64'])
        with self.assertRaisesRegex(registry.SignInRequired, 'only be loaded after signing in'):
            registry.check([f'{self.host}/owner/public:preview', f'{self.host}/owner/private:preview'])

    def test_another_platform_is_not_enough(self):
        self.server.architecture = 'arm64'
        with self.assertRaisesRegex(ValueError, 'no image for linux/amd64'):
            registry.anonymous_image(f'{self.host}/owner/public:preview')


class FixedAddresses(unittest.TestCase):
    rows = [{'address': 'www.veyndo.ai', 'kind': 'identifier', 'paths': ['src/a.rs'], 'reason': 'A name that programs compare and never open.'}]

    def test_a_new_address_in_a_shipped_source_stops_the_run(self):
        known = ('src/a.rs', 'const SPEC: &str = "https://www.veyndo.ai/docs";\n')
        self.assertIn('PASS 1 reviewed', addresses.check([known], self.rows))
        for path, text in (('src/b.rs', '\nlet server = "https://api.veyndo.ai";'), ('frontend/src/x.ts', '\nhost.endsWith(".veyndo.ai")'),
                           ('src/b.rs', '\n"shop.p01.code.run"'), ('compose.try.yaml', '\nimage: ghcr.io/elsewhere/server:preview'),
                           ('src/b.rs', '\n// raw.githubusercontent.com/veyndo/packages/main/index.json'),
                           ('fixtures/demo/products.json', '\n"https://www.veyndo.ai/media/coat.jpg"')):
            with self.assertRaisesRegex(ValueError, f'{path}:2 contains '):
                addresses.check([known, (path, text)], self.rows)

    def test_a_review_holds_for_one_file_needs_a_reason_and_must_be_needed(self):
        text = '"https://www.veyndo.ai/docs"'
        with self.assertRaisesRegex(ValueError, r'src/b\.rs:1'):
            addresses.check([('src/a.rs', text), ('src/b.rs', text)], self.rows)
        with self.assertRaisesRegex(ValueError, 'no longer contains'):
            addresses.check([('src/a.rs', 'neutral')], self.rows)
        for change in ({'reason': 'because'}, {'kind': 'default'}):
            with self.assertRaisesRegex(ValueError, 'needs a known kind and a reason'):
                addresses.check([('src/a.rs', text)], [{**self.rows[0], **change}])

    def test_only_test_modules_and_documents_are_left_out(self):
        module = '#[cfg(test)]\nmod tests {\n    const HOST: &str = "a.veyndo.ai";\n}\n'
        self.assertEqual(addresses.mentions([('src/a.rs', module)]), {})
        after = addresses.mentions([('src/a.rs', module + 'const HOST: &str = "b.veyndo.ai";\n')])
        self.assertEqual(after, {('src/a.rs', 'b.veyndo.ai'): 5})
        self.assertFalse(addresses.shipped('src/README.md') or addresses.shipped('extensions/x/tests/a.rs'))
        self.assertTrue(addresses.shipped('scripts/try.sh') and addresses.shipped('sdks/cli/src/main.rs'))

    def test_every_folder_an_image_is_built_from_is_searched(self):
        """Configuration of the build tools and saved query metadata hold no text that a server shows or opens."""
        copied = {path for path in shipped.build_inputs() if not path.startswith(('.cargo/', '.sqlx/')) and not addresses.OUTSIDE.search(path)}
        self.assertEqual([path for path in sorted(copied) if '/' in path and not addresses.shipped(path) and path not in addresses.LISTS], [])

    def test_the_repository_names_none(self):
        self.assertIn('PASS', addresses.check())


class ImageNames(unittest.TestCase):
    def test_other_names_and_repeated_names_are_found(self):
        known = names.published('A=ghcr.io/veyndo/veyndo:preview\n')
        self.assertEqual(names.disagreements([('docs/a.md', 'Load ghcr.io/veyndo/veyndo.')], known), [])
        self.assertIn('does not define', names.disagreements([('docs/a.md', 'ghcr.io/someone/veyndo:preview')], known)[0])
        self.assertIn('read it from', names.disagreements([('compose.yaml', 'image: ghcr.io/veyndo/veyndo:preview')], known)[0])
        with self.assertRaises(ValueError):
            names.published('A=$(whoami)\n')

    def test_repository_agrees(self):
        self.assertIn('PASS', names.check())


if __name__ == '__main__':
    unittest.main()
