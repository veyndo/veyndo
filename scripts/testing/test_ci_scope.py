"""CI routing regressions exercise real Git renames, missing history and sensitive mixed changes."""
import subprocess
import json
import os
import shlex
import sys
import tempfile
import unittest
from pathlib import Path, PurePosixPath
from ci_scope import (CONTRACT_SOURCES, can_promote_preview, changed_paths, classify, classify_images,
                      contract_plan, plan)

IMAGE_DOCS = ['README.md', 'AGENTS.md', 'CHANGELOG.md', 'docs/testing.md',
              'docs/evidence/release.json', 'site/style.css', 'site/requirements.txt',
              'scripts/build_site.py', 'scripts/check_site.py', 'scripts/site/pages.py']


class ScopeTests(unittest.TestCase):
    def test_docs_and_rendering_tools(self):
        self.assertEqual(classify(['README.md', 'docs/testing.md', 'site/pages/index.html',
                                   'scripts/build_site.py', 'docs/evidence/release.json']), 'docs')

    def test_ui_and_docs(self):
        self.assertEqual(classify(['components/intelligence/ui/admin/intelligence/KnowledgeView.tsx',
                                   'frontend/tests/unit/knowledge.test.tsx',
                                   'extensions/apps/site-builder/studio/ShopDesigner.tsx',
                                   'docs/testing.md']), 'frontend')

    def test_sensitive_and_unknown_changes(self):
        for path in ['src/auth.rs', 'components/core/migrations/0001-baseline.sql', 'Cargo.lock',
                     '.github/workflows/verify.yml', 'scripts/testing/ci_scope.py',
                     'frontend/package-lock.json', 'frontend/scripts/localization.mjs',
                     'frontend/tests/browser_sessions.mjs', 'prompts/merchant.md',
                     'crates/cognition/prompts/planner.md',
                     'extensions/apps/site-builder/manifest.json',
                     'extensions/apps/site-builder/renderer/Block.tsx',
                     'frontend/src/shared/api/request-json.ts',
                     'frontend/src/admin/shell/requests.ts',
                     'components/identity/ui/admin/team/UsersManager.tsx',
                     'components/pos/ui/admin/pos/RegisterCheckout.tsx',
                     'components/customers/ui/storefront/account/AccountDownloads.tsx',
                     'components/shop/ui/storefront/legal/CheckoutLegal.tsx',
                     'components/checkout/ui/storefront/checkout/Checkout.tsx']:
            with self.subTest(path=path):
                self.assertEqual(classify(['docs/testing.md', path]), 'full')
        self.assertEqual(classify([]), 'full')

    def test_missing_diff_and_manual_event(self):
        self.assertEqual(plan('.', 'push', {}, None)[0], 'full')
        self.assertEqual(plan('.', 'workflow_dispatch', {}, None)[0], 'full')
        self.assertEqual(plan('.', 'schedule', {}, None)[0], 'full')
        self.assertEqual(plan('.', 'pull_request', {}, None)[0], 'full')
        self.assertEqual(plan('.', 'push', {'before':'f'*40}, 'e'*40)[0], 'full')

    def test_contract_check_follows_only_the_sources_that_can_cause_drift(self):
        root = Path(__file__).resolve().parents[2]
        for source in CONTRACT_SOURCES:
            self.assertTrue((root / source).is_dir(), source)
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            def git(*args):
                return subprocess.check_output(['git', '-C', directory, *args],
                                               stderr=subprocess.DEVNULL, text=True).strip()
            def commit(name):
                target = repo / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(name + '\n')
                git('add', '-A'); git('commit', '-m', name)
                return git('rev-parse', 'HEAD')
            git('init'); git('config', 'user.name', 'Synthetic CI test')
            git('config', 'user.email', 'ci@example.test')
            base = commit('README.md')
            for name in ('src/orders.rs', 'src/capabilities.rs', 'crates/kernel/src/lib.rs',
                         'docs/contracts/orders.md', 'frontend/src/shared/glass/TrustedHostShell.tsx'):
                head = commit(name)
                with self.subTest(path=name):
                    self.assertFalse(contract_plan(repo, 'push', {'before': base}, head)[0])
                base = head
            for name in ('src/capabilities/apps.rs', 'src/project/catalog.json',
                         'crates/host/profiles/rental.json', 'contracts/http/apps.openapi.json'):
                head = commit(name)
                with self.subTest(path=name):
                    self.assertTrue(contract_plan(repo, 'push', {'before': base}, head)[0])
                    pull = {'pull_request': {'base': {'sha': base}}}
                    self.assertTrue(contract_plan(repo, 'pull_request', pull, head)[0])
                base = head
            # Deleting a contract source is a change of it; a later unrelated change is not.
            (repo / 'src/project/catalog.json').unlink()
            deleted = commit('docs/note.md')
            self.assertTrue(contract_plan(repo, 'push', {'before': base}, deleted)[0])
            self.assertFalse(contract_plan(repo, 'push', {'before': deleted}, commit('docs/next.md'))[0])
            # Without a usable diff the check runs; the full lane already contains it.
            for event in ({}, {'before': '0' * 40}, {'before': 'f' * 40}):
                self.assertTrue(contract_plan(repo, 'push', event, deleted)[0])
            for event in ('schedule', 'workflow_dispatch', None):
                self.assertFalse(contract_plan(repo, event, {}, deleted)[0])
            event, output, summary = repo / 'event.json', repo / 'output', repo / 'summary'
            event.write_text(json.dumps({'before': base}))
            subprocess.run([sys.executable, str(Path(__file__).with_name('ci_scope.py').resolve()), '--contracts'],
                cwd=repo, check=True, capture_output=True, env={**os.environ,
                'GITHUB_EVENT_NAME': 'push', 'GITHUB_SHA': deleted, 'GITHUB_EVENT_PATH': str(event),
                'GITHUB_OUTPUT': str(output), 'GITHUB_STEP_SUMMARY': str(summary)})
            self.assertEqual(output.read_text(), 'contracts=true\n')
            self.assertIn('Compiled contract check required', summary.read_text())

    def test_only_unpackaged_docs_skip_images(self):
        self.assertEqual(classify_images(IMAGE_DOCS), 'docs')
        for path in ['LICENSE', 'THIRD_PARTY.md', 'frontend/README.md',
                     'src/AGENTS.md', 'extensions/apps/migration/README.md',
                     'components/intelligence/ui/admin/intelligence/KnowledgeView.tsx',
                     'frontend/package-lock.json', 'Cargo.lock', 'fixtures/licenses/image.txt',
                     'crates/cognition/prompts/planner.md', 'reference/app-manifests/app.json',
                     'scripts/try.sh', 'compose.try.yaml', 'deploy/Dockerfile',
                     'extensions/apps/migration/Dockerfile', '.dockerignore',
                     '.github/workflows/preview-image.yml', 'new-owner/README.md']:
            with self.subTest(path=path):
                self.assertEqual(classify_images([*IMAGE_DOCS, path]), 'full')
        self.assertEqual(classify_images([]), 'full')

    def test_actual_image_copy_contract_keeps_skipped_paths_outside_images(self):
        root = Path(__file__).resolve().parents[2]
        for image in ['deploy/Dockerfile', 'extensions/apps/migration/Dockerfile']:
            for line in (root / image).read_text().splitlines():
                if not line.startswith('COPY ') or line.startswith('COPY --from='):
                    continue
                # These images deliberately use explicit, plain COPY sources.
                # New broad COPY inputs require reviewing the skip contract too.
                sources = shlex.split(line)[1:-1]
                self.assertTrue(sources)
                for source in sources:
                    self.assertFalse(source.startswith(('[', '--')))
                    for doc in IMAGE_DOCS:
                        with self.subTest(image=image, source=source, doc=doc):
                            self.assertFalse(PurePosixPath(doc).is_relative_to(source))
                            self.assertFalse(PurePosixPath(doc).match(source))

    def test_image_manual_or_missing_history_always_builds(self):
        for event in ['workflow_dispatch', 'schedule', 'unknown', 'pull_request', 'push']:
            self.assertEqual(plan('.', event, {}, None, images=True)[0], 'full')
        self.assertEqual(plan('.', 'push', {'before':'f'*40}, 'e'*40, images=True)[0], 'full')

    def test_preview_promotion_allows_only_same_source_or_docs_descendants(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            def git(*args):
                return subprocess.check_output(['git', '-C', directory, *args],
                                               stderr=subprocess.DEVNULL, text=True).strip()
            def commit(message):
                git('add', '-A'); git('commit', '-m', message)
                return git('rev-parse', 'HEAD')
            git('init'); git('config', 'user.name', 'Synthetic CI test')
            git('config', 'user.email', 'ci@example.test')
            (repo/'runtime.rs').write_text('runtime version 1\n')
            source = commit('tested image')
            self.assertTrue(can_promote_preview(repo, source, source))
            (repo/'README.md').write_text('new public documentation\n')
            docs = commit('docs finish during image build')
            self.assertTrue(can_promote_preview(repo, source, docs))
            command = [sys.executable, str(Path(__file__).with_name('ci_scope.py').resolve()), '--promote-preview', source]
            self.assertEqual(subprocess.run([*command, docs], cwd=repo, capture_output=True).returncode, 0)
            (repo/'runtime.rs').write_text('runtime version 2\n')
            newer = commit('new runtime must win')
            self.assertFalse(can_promote_preview(repo, source, newer))
            self.assertEqual(subprocess.run([*command, newer], cwd=repo, capture_output=True).returncode, 1)
            self.assertFalse(can_promote_preview(repo, newer, source))
            git('checkout', '--orphan', 'rewritten-main')
            rewritten = commit('same tree on unrelated history')
            self.assertFalse(can_promote_preview(repo, newer, rewritten))
            self.assertFalse(can_promote_preview(repo, 'f'*40, 'f'*40))
            self.assertFalse(can_promote_preview(repo, source, '--help'))

    def test_actual_git_deletion_and_rename_cannot_hide_backend(self):
        with tempfile.TemporaryDirectory() as directory:
            repo = Path(directory)
            def git(*args):
                return subprocess.check_output(['git', '-C', directory, *args],
                                               stderr=subprocess.DEVNULL, text=True).strip()
            git('init'); git('config', 'user.name', 'Synthetic CI test')
            git('config', 'user.email', 'ci@example.test')
            (repo/'src').mkdir(); (repo/'src/core.rs').write_text('original source\n')
            git('add', '.'); git('commit', '-m', 'base'); base = git('rev-parse', 'HEAD')
            (repo/'docs').mkdir(); (repo/'src/core.rs').rename(repo/'docs/README.md')
            git('add', '-A'); git('commit', '-m', 'rename'); head = git('rev-parse', 'HEAD')
            paths = changed_paths(repo, base, head)
            self.assertIn('src/core.rs', paths)
            self.assertEqual(plan(repo, 'push', {'before':base}, head)[0], 'full')
            self.assertEqual(plan(repo, 'push', {'before':base}, head, images=True)[0], 'full')
            (repo/'docs/README.md').write_text('docs only\n')
            git('add', '.'); git('commit', '-m', 'docs'); tip = git('rev-parse', 'HEAD')
            self.assertEqual(plan(repo, 'pull_request', {'pull_request':{'base':{'sha':head}}}, tip)[0], 'docs')
            self.assertEqual(plan(repo, 'push', {'before':base}, tip)[0], 'full')
            self.assertEqual(plan(repo, 'push', {'before':head}, tip, images=True)[0], 'docs')
            self.assertEqual(plan(repo, 'push', {'before':base}, tip, images=True)[0], 'full')
            event = repo/'event.json'
            event.write_text(json.dumps({'pull_request':{'base':{'sha':head}}}))
            output, summary = repo/'output', repo/'summary'
            subprocess.run([sys.executable, str(Path(__file__).with_name('ci_scope.py').resolve())],
                cwd=repo, check=True, capture_output=True, env={**os.environ,
                'GITHUB_EVENT_NAME':'pull_request', 'GITHUB_SHA':tip,
                'GITHUB_EVENT_PATH':str(event), 'GITHUB_OUTPUT':str(output),
                'GITHUB_STEP_SUMMARY':str(summary)})
            self.assertEqual(output.read_text(), 'lane=docs\n')
            self.assertIn('Verification scope: docs', summary.read_text())
            subprocess.run([sys.executable, str(Path(__file__).with_name('ci_scope.py').resolve()), '--images'],
                cwd=repo, check=True, capture_output=True, env={**os.environ,
                'GITHUB_EVENT_NAME':'push', 'GITHUB_SHA':tip,
                'GITHUB_EVENT_PATH':str(event), 'GITHUB_OUTPUT':str(output),
                'GITHUB_STEP_SUMMARY':str(summary)})
            # A PR event payload supplied to a push has no valid base: never skip.
            self.assertTrue(output.read_text().endswith('lane=full\n'))
            event.write_text(json.dumps({'before':head}))
            subprocess.run([sys.executable, str(Path(__file__).with_name('ci_scope.py').resolve()), '--images'],
                cwd=repo, check=True, capture_output=True, env={**os.environ,
                'GITHUB_EVENT_NAME':'push', 'GITHUB_SHA':tip,
                'GITHUB_EVENT_PATH':str(event), 'GITHUB_OUTPUT':str(output),
                'GITHUB_STEP_SUMMARY':str(summary)})
            self.assertTrue(output.read_text().endswith('lane=docs\n'))
            self.assertIn('No image build or publication', summary.read_text())


if __name__ == '__main__':
    unittest.main()
