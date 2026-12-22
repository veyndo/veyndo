"""Check a finished image file by file: notices, linked crates, bundled packages and the notices of its base system."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tarfile

ROOT = Path(__file__).resolve().parents[2]
CRATE = re.compile(rb'/registry/src/[^/\0]+/([A-Za-z0-9_-]+?)-(\d+\.\d+\.\d+[A-Za-z0-9.+-]*)/')
#: What each image keeps where. The binary is None for an image that only runs scripts. `programs` are the notices of
#: programs that no package manager of the base system knows; their text belongs to the copied program, not to the repository.
LAYOUT = {
    'commerce': {'root': 'app', 'binary': 'app/veyndo', 'bundles': 'app/frontend/dist/licenses'},
    'connectors': {'root': 'app', 'binary': 'app/connectors', 'bundles': None},
    'migration': {'root': 'app', 'binary': 'usr/local/bin/migration-assistant', 'bundles': None},
    'verifier': {'root': 'app', 'binary': None, 'bundles': None,
                 'programs': {'Node.js': r'app/licenses/node\.txt', 'Chromium': r'ms-playwright/[^/]+/[^/]+/LICENSE\.headless_shell'}},
}
STANDARD_LIBRARY = 'licenses/rust-standard-library.html'


def repository_notices():
    """Every notice file of the repository and the path below the application folder where an image keeps it."""
    files = {'LICENSE': 'LICENSE', 'THIRD_PARTY.md': 'THIRD_PARTY.md',
             'licenses/THIRD_PARTY_NOTICES.txt': 'deploy/notices/THIRD_PARTY_NOTICES.txt'}
    for path in sorted((ROOT / 'fixtures/licenses').glob('*.txt')):
        files[f'licenses/{path.name}'] = f'fixtures/licenses/{path.name}'
    return {target: (ROOT / source).read_bytes() for target, source in files.items()}


def read(stream, layout):
    """One pass over the exported file system; keeps only the names and the few files the check needs."""
    programs = re.compile('|'.join(layout.get('programs', {}).values()) or r'(?!)')
    names, links, kept = set(), {}, {}
    wanted = (layout['root'] + '/', layout['binary'] or 'app/', 'var/lib/dpkg/status')
    with tarfile.open(fileobj=stream, mode='r|') as archive:
        for member in archive:
            name = member.name.removeprefix('./').rstrip('/')
            if member.issym():
                links[name] = member.linkname
                continue
            names.add(name)
            if member.isfile() and programs.fullmatch(name):
                kept[name] = archive.extractfile(member).read()
                continue
            if not member.isfile() or not name.startswith(wanted):
                continue
            below = name.removeprefix(layout['root'] + '/')
            if name == layout['binary'] or name.startswith('var/lib/dpkg/') or below in ('LICENSE', 'THIRD_PARTY.md') \
                    or below.startswith('licenses/') or (layout['bundles'] and name.startswith(layout['bundles'] + '/')):
                kept[name] = archive.extractfile(member).read()
    return names, links, kept


def base_packages(status):
    """Installed packages of the Debian base with their documentation folder."""
    for block in status.decode('utf-8', 'replace').split('\n\n'):
        name = re.search(r'^Package: (\S+)$', block, re.M)
        if name and re.search(r'^Status: install ok installed$', block, re.M):
            yield name[1]


def missing_base_notices(names, links, kept):
    missing = []
    for package in base_packages(kept.get('var/lib/dpkg/status', b'')):
        folder = f'usr/share/doc/{package}'
        target = links.get(folder)
        folder = f'usr/share/doc/{Path(target).name}' if target else folder
        if f'{folder}/copyright' not in names and f'{folder}/copyright' not in links:
            missing.append(package)
    return missing


def problems(kind, names, links, kept, record):
    """Every reason why this image must not be published."""
    layout = LAYOUT[kind]
    found = []
    for target, expected in repository_notices().items():
        actual = kept.get(f'{layout["root"]}/{target}')
        if actual is None:
            found.append(f'/{layout["root"]}/{target} is missing')
        elif hashlib.sha256(actual).digest() != hashlib.sha256(expected).digest():
            found.append(f'/{layout["root"]}/{target} differs from the repository')
    for program, path in layout.get('programs', {}).items():
        if not any(re.fullmatch(path, name) and b'opyright' in data for name, data in kept.items()):
            found.append(f'the notices of {program} are missing')
    known = {(row['ecosystem'], row['name'], row['version']) for row in record['packages'] if kind in row['images']}
    if layout['binary']:
        binary = kept.get(layout['binary'])
        library = kept.get(f'{layout["root"]}/{STANDARD_LIBRARY}', b'')
        if b'opyright' not in library:
            found.append(f'/{layout["root"]}/{STANDARD_LIBRARY} (notices of the Rust standard library) is missing')
        linked = {(match[1].decode(), match[2].decode()) for match in CRATE.finditer(binary or b'')}
        if len(linked) < 20:
            found.append(f'/{layout["binary"]} names only {len(linked)} crates; the comparison with the notices would prove nothing')
        found += [f'the binary contains {name} {version}, which the notices do not cover'
                  for name, version in sorted(linked) if ('cargo', name, version) not in known]
    if layout['bundles']:
        found += bundle_problems(layout['bundles'], kept, record)
    absent = missing_base_notices(names, links, kept)
    if 'var/lib/dpkg/status' not in kept:
        found.append('the package list of the base system is missing')
    elif absent:
        found.append('base system packages without a copyright file: ' + ', '.join(absent))
    if kind != 'verifier' and any(re.fullmatch(r'(?:usr/)?(?:local/)?bin/python[\d.]*', name) for name in names | set(links)):
        found.append('a production image must not contain a Python interpreter')
    return found


def bundle_problems(folder, kept, record):
    covered = {}
    for row in record['packages']:
        for bundle in row.get('bundles', []):
            covered.setdefault(bundle, set()).add(row['name'])
    found = []
    for bundle in ('main', 'mcp', 'gallery'):
        data = kept.get(f'{folder}/{bundle}.json')
        if data is None:
            found.append(f'the interface build {bundle} does not say which packages it contains')
            continue
        names = {location.split('node_modules/')[-1] for location in json.loads(data)['packages']}
        found += [f'the interface build {bundle} contains {name}, which the notices do not cover'
                  for name in sorted(names - covered.get(bundle, set()))]
    return found


def check(reference, kind, docker=('docker',)):
    record = json.loads((ROOT / 'deploy/notices/shipped.json').read_text())
    created = subprocess.run([*docker, 'create', '--pull', 'never', reference], capture_output=True, text=True)
    if created.returncode:
        raise ValueError(f'{reference} is not a local image: {created.stderr.strip()}')
    container = created.stdout.strip()
    try:
        with subprocess.Popen([*docker, 'export', container], stdout=subprocess.PIPE) as export:
            names, links, kept = read(export.stdout, LAYOUT[kind])
            export.stdout.read()
        if export.returncode:
            raise ValueError(f'{reference} could not be exported')
    finally:
        subprocess.run([*docker, 'rm', container], check=True, stdout=subprocess.DEVNULL)
    found = problems(kind, names, links, kept, record)
    if found:
        raise ValueError(f'{reference} must not be published:\n- ' + '\n- '.join(found))
    crates = {match[1] for match in CRATE.finditer(kept.get(LAYOUT[kind]['binary'] or '', b''))}
    return (f'PASS {reference} ({kind}): licence, attribution and notices match the repository; '
            f'{len(crates)} crate names read from the binary are covered; '
            f'{len(list(base_packages(kept["var/lib/dpkg/status"])))} base system packages keep their copyright file')
