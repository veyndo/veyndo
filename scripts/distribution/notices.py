"""Write the notices of all shipped packages from locked archives whose checksum was verified first."""
import base64
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
FOLDER = ROOT / 'deploy/notices'
NOTICES = FOLDER / 'THIRD_PARTY_NOTICES.txt'
RECORD = FOLDER / 'shipped.json'
TEXTS = ROOT / 'deploy/licenses/texts'
LIMIT = 64 * 1024 * 1024
NOTICE = re.compile(r'^(?:un)?(?:licen[cs]es?|copying|copyright|notices?|authors|patents|third[-_ ]?party[-_ ]?\w*)(?:[-._ ].*)?$', re.I)
CODE = re.compile(r'\.(?:rs|[cm]?[jt]sx?|c|h|cc|cpp|py|json|map|html|toml|d\.ts)$', re.I)


class Missing(ValueError):
    """A shipped package without a verified archive or without any notice."""


def cargo_archives(package):
    home = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    return sorted((home / 'registry/cache').glob(f'*/{package["name"]}-{package["version"]}.crate'))


def npm_archives(package):
    home = Path(os.environ.get('npm_config_cache', Path.home() / '.npm'))
    algorithm, _, value = (package.get('checksum') or '').split(' ')[0].partition('-')
    if algorithm not in ('sha512', 'sha256') or not value:
        return []
    key = base64.b64decode(value).hex()
    path = home / '_cacache/content-v2' / algorithm / key[:2] / key[2:4] / key[4:]
    return [path] if path.is_file() else []


def matches(package, path):
    checksum = package.get('checksum') or ''
    with path.open('rb') as raw:
        if package['ecosystem'] == 'cargo':
            return hashlib.file_digest(raw, 'sha256').hexdigest() == checksum
        algorithm, _, value = checksum.split(' ')[0].partition('-')
        return hashlib.file_digest(raw, algorithm).digest() == base64.b64decode(value)


def verified_archive(package, archives=None):
    """The local archive whose bytes match the lock file; nothing is read from any other file."""
    label = f'{package["ecosystem"]} package {package["name"]} {package["version"]}'
    if not package.get('checksum'):
        raise Missing(f'{label} has no checksum in the lock file')
    candidates = archives if archives is not None else (cargo_archives if package['ecosystem'] == 'cargo' else npm_archives)(package)
    for path in candidates:
        if path.stat().st_size <= LIMIT and matches(package, path):
            return path
    raise Missing(f'{label}: no local archive matches the checksum in the lock file; run cargo fetch --locked and npm ci')


def read_archive(package, path):
    """Manifest facts and every licence, copyright and notice text of one verified archive."""
    texts, manifest, total = [], None, 0
    with tarfile.open(path, mode='r:gz') as archive:
        for member in archive:
            total += member.size
            if total > 4 * LIMIT:
                raise Missing(f'{package["name"]} {package["version"]}: the archive is too large to read')
            parts = PurePosixPath(member.name).parts
            if not member.isfile() or len(parts) < 2 or '..' in parts:
                continue
            inner, name = '/'.join(parts[1:]), parts[-1]
            if inner in ('Cargo.toml', 'package.json') and manifest is None:
                manifest = (tomllib.loads if inner == 'Cargo.toml' else json.loads)(archive.extractfile(member).read().decode())
            elif NOTICE.match(name) and not CODE.search(name) and member.size <= 1024 * 1024:
                text = archive.extractfile(member).read().decode('utf-8', 'replace').replace('\r\n', '\n').strip()
                if text:
                    texts.append((inner, text))
    facts = (manifest or {}).get('package', {}) if package['ecosystem'] == 'cargo' else (manifest or {})
    if (facts.get('name'), facts.get('version')) != (package['name'], package['version']):
        raise Missing(f'{package["name"]} {package["version"]}: the archive names another package')
    repository = facts.get('repository')
    authors = facts.get('authors') or facts.get('author') or []
    names = [authors] if isinstance(authors, (str, dict)) else authors
    return {
        'licence': facts.get('license') if isinstance(facts.get('license'), str) else None,
        'repository': (repository.get('url') if isinstance(repository, dict) else repository) or facts.get('homepage') or '',
        'authors': [name if isinstance(name, str) else name.get('name', '') for name in names],
        'texts': sorted(texts),
    }


def project(repository):
    """The source repository without a path into it, so crates of one workspace recognise each other."""
    match = re.match(r'(?:git\+)?(?:https?|git|ssh)://(?:git@)?([^/]+/[^/]+/[^/#?]+)', repository or '')
    return match[1].removesuffix('.git').lower() if match else None


def standard_text(licence):
    parts = [TEXTS / f'{part}.txt' for part in licence.split(' WITH ')]
    if not all(path.is_file() for path in parts):
        return None
    return '\n\n'.join(path.read_text().strip() for path in parts)


def collect(packages):
    """Attach the texts to every package. A package whose archive has none uses its own project's text or the standard one."""
    facts = {}
    for package in packages:
        path = verified_archive(package)
        found = read_archive(package, path)
        if found['licence'] and package['licence'] != found['licence']:
            raise Missing(f'{package["name"]} {package["version"]}: the lock says {package["licence"]!r}, the archive {found["licence"]!r}')
        facts[key(package)] = found
    by_project = {}
    for found in facts.values():
        if found['texts'] and project(found['repository']):
            by_project.setdefault(project(found['repository']), found['texts'])
    for package in packages:
        found = facts[key(package)]
        source = 'archive'
        if not found['texts'] and project(found['repository']) in by_project:
            found['texts'], source = by_project[project(found['repository'])], 'project'
        if not found['texts']:
            texts = [(f'{licence}.txt', standard_text(licence)) for licence in package['used']]
            if not all(text for _, text in texts):
                raise Missing(f'{package["name"]} {package["version"]}: the archive has no licence text and deploy/licenses/texts has none for {package["used"]}')
            found['texts'], source = texts, 'standard'
        found['source'] = source
    return facts


def key(package):
    return f'{package["ecosystem"]}:{package["name"]}@{package["version"]}'


def render(packages, facts, vendored, components):
    """One file: the package list first, then every distinct text once, with the packages it belongs to."""
    texts, owners = {}, {}
    for package in packages:
        numbers = []
        for name, text in facts[key(package)]['texts']:
            digest = hashlib.sha256(text.encode()).hexdigest()
            texts.setdefault(digest, text)
            owners.setdefault(digest, []).append(f'{package["name"]} {package["version"]} ({name})')
            numbers.append(digest)
        package['texts'] = sorted(set(numbers))
        package['textSource'] = facts[key(package)]['source']
    for row in vendored:
        text = (ROOT / row['notice']).read_text().strip()
        digest = hashlib.sha256(text.encode()).hexdigest()
        texts.setdefault(digest, text)
        owners.setdefault(digest, []).append(f'{row["name"]} ({row["notice"]})')
        row['texts'] = [digest]
    for name, row in sorted(components.items()):
        text = (ROOT / row['path'] / 'LICENSE').read_text().strip()
        digest = hashlib.sha256(text.encode()).hexdigest()
        texts.setdefault(digest, text)
        owners.setdefault(digest, []).append(f'{row["repository"]} ({row["path"]}/LICENSE)')
    order = {digest: number for number, digest in enumerate(texts, 1)}
    lines = ['THIRD-PARTY NOTICES', '',
             'Generated by scripts/distribution_inventory.py from the locked package archives. Do not edit.',
             'Each package is listed with the licence it declares, the licences it is used under where it offers a choice,',
             'and the numbers of the texts below. The base image keeps the notices of its own packages in /usr/share/doc.', '']
    for ecosystem, title in (('cargo', 'Rust crates linked into the binaries'), ('npm', 'npm packages in the built interface, in generated pages and in the page verifier')):
        lines += [title, '-' * len(title), '']
        for package in packages:
            if package['ecosystem'] != ecosystem:
                continue
            used = ' AND '.join(package['used'])
            lines.append(f'{package["name"]} {package["version"]}')
            lines.append(f'  Licence: {package["licence"]}' + (f'; used under {used}' if used != package['licence'] else ''))
            found = facts[key(package)]
            if found['repository']:
                lines.append(f'  Source: {found["repository"]}')
            if package['textSource'] != 'archive':
                lines.append('  The package archive contains no licence file; the text is '
                             + ('the one of its own project.' if package['textSource'] == 'project' else 'the standard text of the licence.'))
                if found['authors']:
                    lines.append(f'  Copyright: the authors named by the package ({", ".join(found["authors"])})')
            if package.get('exception'):
                lines.append(f'  Reviewed exception: {package["exception"]}')
            lines += [f'  Texts: {", ".join(str(order[digest]) for digest in package["texts"])}', '']
    lines += ['Vendored files and imported components', '--------------------------------------', '']
    for row in vendored:
        lines += [f'{row["name"]}', f'  Licence: {row["licence"]}', f'  Files: {", ".join(row["paths"])}', f'  Texts: {order[row["texts"][0]]}', '']
    for name, row in sorted(components.items()):
        lines += [f'{row["repository"]} at {row["commit"]}', f'  Files: {row["path"]}', '']
    for digest, text in texts.items():
        title = f'Text {order[digest]}'
        lines += ['=' * 78, title, 'Applies to: ' + ', '.join(owners[digest]), '=' * 78, '', text, '']
    return '\n'.join(line.rstrip() for line in '\n'.join(lines).split('\n')) + '\n'
