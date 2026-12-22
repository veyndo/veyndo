#!/usr/bin/env python3
"""Choose prototype CI by the complete Git diff; unknown or sensitive changes retain full verification."""
import json
import argparse
import os
from pathlib import PurePosixPath, Path
import re
import subprocess
import sys

SENSITIVE_UI = (
    'frontend/src/shared/api/', 'frontend/src/shared/apps/',
    'frontend/src/shared/auth/', 'frontend/src/shared/customer/',
    'frontend/src/shared/geography/', 'frontend/src/admin/shell/',
    'components/identity/ui/admin/team/', 'components/studio/ui/admin/environments/',
    'components/orders/ui/admin/orders/', 'components/pos/ui/admin/pos/',
    'components/b2b/ui/admin/b2b/', 'components/shop/ui/admin/settings/',
    'components/checkout/ui/storefront/checkout/', 'frontend/src/storefront/accounts/',
    'components/customers/ui/storefront/account/', 'frontend/src/storefront/customer/',
    'frontend/src/storefront/cart/', 'frontend/src/storefront/shell/',
    'components/shop/ui/storefront/legal/',
)
# Sources whose change can make a committed contract differ from the compiled registry. Kept narrow:
# only these paths add a server build to the short push and pull request checks.
CONTRACT_SOURCES = ('src/capabilities/', 'src/project/', 'crates/host/', 'contracts/')
IMAGES = {'.png', '.jpg', '.jpeg', '.webp', '.gif', '.svg', '.ico', '.avif'}


def documentation(path):
    p = PurePosixPath(path)
    return (
        p.name in {'README.md', 'AGENTS.md', 'CHANGELOG.md', 'LICENSE'}
        or path.startswith('site/')
        or path in {'scripts/build_site.py', 'scripts/check_site.py'}
        or path.startswith('scripts/site/')
        or path.startswith('docs/') and (
            p.suffix in {'.md', '.txt', '.html', '.css', '.pdf'} | IMAGES
            or path.startswith('docs/evidence/') and p.suffix == '.json'
        )
    )


def presentation(path):
    p = PurePosixPath(path)
    if path.startswith('frontend/tests/unit/'):
        return p.suffix in {'.ts', '.tsx'}
    if path.startswith('frontend/src/'):
        if p.suffix == '.css':
            return True
        return p.suffix in {'.ts', '.tsx'} and not path.startswith(SENSITIVE_UI)
    if path.startswith('frontend/public/'):
        return p.suffix in IMAGES
    parts = p.parts
    # A component's UI folder (components/<name>/ui) is frontend source like frontend/src.
    if len(parts) >= 4 and parts[0] == 'components' and parts[2] == 'ui':
        if p.suffix == '.css':
            return True
        return p.suffix in {'.ts', '.tsx'} and not path.startswith(SENSITIVE_UI)
    return (len(parts) >= 5 and parts[:2] == ('extensions', 'apps')
            and parts[3] == 'studio' and p.suffix in {'.ts', '.tsx', '.css'})


def classify(paths):
    if not paths:
        return 'full'
    if all(documentation(p) for p in paths):
        return 'docs'
    if all(documentation(p) or presentation(p) for p in paths):
        return 'frontend'
    return 'full'


def classify_images(paths):
    # Deliberately narrower than verification: LICENSE and package-local Markdown
    # are copied into images even when they need no Rust integration verification.
    def outside_images(path):
        return path in {'README.md', 'AGENTS.md', 'CHANGELOG.md',
                        'scripts/build_site.py', 'scripts/check_site.py'} or (
            path.startswith(('docs/', 'site/', 'scripts/site/')) and documentation(path)
        )
    return 'docs' if paths and all(outside_images(p) for p in paths) else 'full'


def changed_paths(repo, base, head):
    # Renames retain both the deleted and added names, so moving Rust into docs
    # cannot conceal the original backend change. NUL handles unusual filenames.
    if not all(re.fullmatch(r'[0-9a-fA-F]{40,64}', sha or '') for sha in (base, head)):
        raise ValueError('Missing or invalid commit identity')
    output = subprocess.check_output([
        'git', '-C', str(repo), 'diff', '--no-ext-diff', '--no-textconv',
        '--no-renames', '--name-only', '-z', base, head, '--',
    ], stderr=subprocess.PIPE)
    return [p for p in output.decode('utf-8', errors='strict').split('\0') if p]


def plan(repo, event_name, event, head, images=False):
    if event_name not in {'pull_request', 'push'}:
        return 'full', 'Scheduled, manual or unknown event: full verification'
    base = (event.get('pull_request', {}).get('base', {}).get('sha')
            if event_name == 'pull_request' else event.get('before'))
    try:
        paths = changed_paths(repo, base, head)
    except (ValueError, UnicodeError, subprocess.CalledProcessError, OSError):
        return 'full', 'Diff unavailable: full verification'
    classifier = classify_images if images else classify
    return classifier(paths), f'{len(paths)} changed paths; backend/unknown paths always select full'


def contract_plan(repo, event_name, event, head):
    """Whether this run needs the separate compiled contract check, and why."""
    if event_name not in {'pull_request', 'push'}:
        return False, 'full verification compares the compiled contracts in every native partition'
    base = (event.get('pull_request', {}).get('base', {}).get('sha')
            if event_name == 'pull_request' else event.get('before'))
    try:
        paths = changed_paths(repo, base, head)
    except (ValueError, UnicodeError, subprocess.CalledProcessError, OSError):
        return True, 'diff unavailable'
    touched = [path for path in paths if path.startswith(CONTRACT_SOURCES)]
    return bool(touched), f'{len(touched)} of {len(paths)} changed paths can cause contract drift'


def can_promote_preview(repo, source, tip):
    # A docs push can finish while an earlier image is building. It must not
    # strand the preview tag, but newer runtime work or rewritten history wins.
    try:
        paths = changed_paths(repo, source, tip)
        subprocess.run(['git', '-C', str(repo), 'merge-base', '--is-ancestor', source, tip],
                       check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    except (ValueError, UnicodeError, subprocess.CalledProcessError, OSError):
        return False
    return source == tip or classify_images(paths) == 'docs'


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--images', action='store_true',
                        help='Skip image builds only for documentation outside packaged inputs')
    parser.add_argument('--contracts', action='store_true',
                        help='Decide only whether the compiled contract check runs')
    parser.add_argument('--promote-preview', nargs=2, metavar=('SOURCE', 'MAIN'),
                        help='Permit the tested source or a main descendant with only unpackaged documentation changes')
    args = parser.parse_args()
    if args.promote_preview:
        allowed = can_promote_preview(Path.cwd(), *args.promote_preview)
        print('Preview promotion allowed' if allowed else 'Preview promotion withheld: newer runtime or unverified history')
        sys.exit(0 if allowed else 1)
    event = json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_text())
    if args.contracts:
        needed, reason = contract_plan(Path.cwd(), os.environ.get('GITHUB_EVENT_NAME'), event,
                                       os.environ.get('GITHUB_SHA'))
        print(f'Compiled contract check: {"required" if needed else "not required"}. {reason}')
        with open(os.environ['GITHUB_OUTPUT'], 'a') as output:
            output.write(f'contracts={str(needed).lower()}\n')
        with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as summary:
            summary.write(f'Compiled contract check {"required" if needed else "not required"}: {reason}.\n')
        return
    lane, reason = plan(Path.cwd(), os.environ.get('GITHUB_EVENT_NAME'), event,
                        os.environ.get('GITHUB_SHA'), images=args.images)
    subject = 'Image build' if args.images else 'Verification'
    detail = ('No image build or publication: only unpackaged documentation changed.'
              if lane == 'docs' else 'Build and smoke-test the actual packaged runtime.') if args.images else (
                  'Fast docs/UI checks are not a new full-system coverage measurement.')
    print(f'{subject} lane: {lane}. {reason}')
    with open(os.environ['GITHUB_OUTPUT'], 'a') as output:
        output.write(f'lane={lane}\n')
    with open(os.environ['GITHUB_STEP_SUMMARY'], 'a') as summary:
        summary.write(f'## {subject} scope: {lane}\n\n{reason}.\n\n{detail}\n')


if __name__ == '__main__':
    main()
