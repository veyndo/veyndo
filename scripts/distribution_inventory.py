#!/usr/bin/env python3
"""Inventory release inputs from a Git tree and locked package metadata without making licensing decisions."""
import argparse
import base64
from collections import Counter
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
MEDIA = set('png webp jpg jpeg svg gif mp4 mp3 ogg webm wav glb gltf woff woff2 ttf otf vtt srt'.split())
TRANSITION = 'bd740330a0fdecd398a9e4f7b8a9f33fb5857329'


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read_tree(tree):
    for entry in git('ls-tree', '-rz', tree).split(b'\0'):
        if not entry:
            continue
        attributes, name = entry.split(b'\t', 1)
        mode, kind, oid = attributes.decode().split()
        if kind != 'blob' or mode not in ('100644', '100755'):
            raise ValueError(f'Inspect non-file release input {name!r} separately')
        yield name.decode(), oid


def capture(tree):
    # Read committed bytes even in a checkout with work in progress. Never follow filesystem links.
    with subprocess.Popen(['git', 'cat-file', '--batch'], cwd=ROOT, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as process:
        for path, oid in read_tree(tree):
            process.stdin.write(oid.encode() + b'\n')
            process.stdin.flush()
            actual, kind, length = process.stdout.readline().split()
            if actual.decode() != oid or kind != b'blob':
                raise ValueError('Missing source blob')
            data = process.stdout.read(int(length))
            if len(data) != int(length) or process.stdout.read(1) != b'\n':
                raise ValueError('Truncated source blob')
            yield path, oid, data
        process.stdin.close()
        if process.wait():
            raise ValueError('Git could not read the entire tree')


def archive_license(cache, package):
    # Treat a Cargo archive as evidence only when its raw checksum matches the lock.
    name, version, checksum = package['name'], package['version'], package.get('checksum')
    if cache is None or not checksum or not re.fullmatch(r'[a-zA-Z0-9._+-]+', name + version):
        return {}
    folder = f'{name}-{version}'
    for archive in sorted(cache.glob(f'*/{folder}.crate')):
        if archive.stat().st_size > 64 * 1024 * 1024:
            continue
        with archive.open('rb') as raw:
            if hashlib.file_digest(raw, 'sha256').hexdigest() != checksum:
                continue
            raw.seek(0)
            with tarfile.open(fileobj=raw, mode='r|gz') as package_data:
                for member in package_data:
                    if member.offset > 64 * 1024 * 1024:
                        break
                    if member.name != f'{folder}/Cargo.toml' or not member.isfile() or member.size > 1048576:
                        continue
                    manifest = tomllib.loads(package_data.extractfile(member).read().decode())['package']
                    if manifest['name'] != name or manifest['version'] != version:
                        raise ValueError('Cargo package identity mismatch')
                    return {'verifiedArchive': True, 'declaredLicense': manifest.get('license'),
                            'licenseFile': manifest.get('license-file')}
    return {}


def npm_archive(cache, package):
    # npm content storage is keyed by the raw Subresource Integrity digest.
    integrity = package.get('checksum') or ''
    if cache is None or not re.fullmatch(r'sha512-[A-Za-z0-9+/]{86}==', integrity):
        return {}
    key = base64.b64decode(integrity[7:], validate=True).hex()
    path = cache / 'sha512' / key[:2] / key[2:4] / key[4:]
    if not path.is_file() or path.stat().st_size > 64 * 1024 * 1024:
        return {}
    with path.open('rb') as raw:
        if hashlib.file_digest(raw, 'sha512').hexdigest() != key:
            return {}
        raw.seek(0)
        evidence = {}
        with tarfile.open(fileobj=raw, mode='r|gz') as package_data:
            for entry in package_data:
                if entry.offset > 64 * 1024 * 1024:
                    break
                if not entry.isfile() or entry.size > 1048576:
                    continue
                # npm strips the top directory. Type declarations often use the package name.
                parts = PurePosixPath(entry.name).parts
                if len(parts) != 2 or parts[0] in ('/', '..'):
                    continue
                if parts[1] == 'package.json':
                    if 'verifiedArchive' in evidence:
                        raise ValueError('More than one root package manifest')
                    manifest = json.load(package_data.extractfile(entry))
                    if manifest['name'] != package['name'] or manifest['version'] != package['version']:
                        raise ValueError('npm package identity mismatch')
                    evidence['verifiedArchive'] = True
                    evidence['archiveLicense'] = manifest.get('license')
                elif parts[1].lower() in ('license', 'license.md', 'license.txt'):
                    evidence['noticeSha256'] = sha(package_data.extractfile(entry).read())
        return evidence


def dependencies(path, data):
    filename = PurePosixPath(path).name
    if filename == 'Cargo.lock':
        for item in tomllib.loads(data.decode())['package']:
            if 'source' in item:
                yield {'ecosystem': 'cargo', **{k: item.get(k) for k in ('name', 'version', 'source', 'checksum')}}
    elif filename == 'package-lock.json':
        for location, item in json.loads(data)['packages'].items():
            if not location:
                continue
            name = item.get('name') or location.split('node_modules/')[-1]
            yield {'ecosystem': 'npm', 'name': name, 'version': item.get('version'),
                   'checksum': item.get('integrity'), 'declaredLicense': item.get('license'),
                   'localLink': bool(item.get('link'))}
    elif filename == 'requirements.txt':
        for raw in data.decode().splitlines():
            line = raw.split('#')[0].strip()
            if line:
                match = re.fullmatch(r'([\w.-]+)==([\w.+-]+)', line)
                if not match:
                    raise ValueError(f'Unsupported requirement in {path}. Review the new dependency syntax.')
                yield {'ecosystem': 'python', 'name': match[1], 'version': match[2]}


def inputs(path, data):
    name = PurePosixPath(path).name
    if name == 'Dockerfile':
        pattern = r'(?im)^\s*FROM\s+(?:--platform=\S+\s+)?(\S+)'
    elif name.startswith('compose') and name.endswith(('.yaml', '.yml')):
        pattern = r'(?m)^\s*image:\s*([^\n#]+)'
    else:
        return []
    return [{'path': path, 'reference': value.strip()} for value in re.findall(pattern, data.decode())]


def observe(path, oid, data):
    tags = []
    name = PurePosixPath(path)
    if name.suffix[1:].lower() in MEDIA:
        tags.append('media')
    if name.suffix == '.zip' or data.startswith(b'version https://git-lfs.github.com/spec/v1\n'):
        tags.append('inspectPayload')
    if path.startswith(('site/vendor/', 'fixtures/licenses/', 'fixtures/onx/')) or path == 'fixtures/geography.json':
        tags.append('vendorOrDataset')
    if name.name in ('LICENSE', 'COPYING', 'NOTICE', 'THIRD_PARTY.md', 'PROVENANCE.json') or 'LICENSE.' in name.name:
        tags.append('notice')
    if b'\0' not in data[:8192] and re.search(rb'(?mi)^.{0,30}(?:copyright\s+(?:\(c\)|[0-9])|SPDX-License-Identifier:)', data):
        tags.append('embeddedNotice')
    return {'path': path, 'blob': oid, 'sha256': sha(data), 'bytes': len(data), 'tags': tags}


def components(lock, files):
    result = []
    for name, row in sorted(lock['components'].items()):
        paths = []
        for relative, expected in row['files'].items():
            path = row['path'] + '/' + relative
            if path not in files or files[path]['sha256'] != expected:
                raise ValueError(f'Imported source diverged from its lock at {path}')
            files[path]['tags'].append('imported:' + name)
            paths.append(path)
        result.append({'component': name, 'commit': row['commit'], 'repository': row['repository'],
                       'files': len(paths), 'license': row['path'] + '/LICENSE'})
    return result


def inventory(cache=None, npm_cache=None):
    tree = git('rev-parse', '--verify', 'HEAD^{tree}').decode().strip()
    files, packages, images = {}, {}, []
    lock = None
    for path, oid, data in capture(tree):
        files[path] = observe(path, oid, data)
        if path == 'components.lock.json':
            lock = json.loads(data)
        for package in dependencies(path, data):
            key = json.dumps(package, sort_keys=True)
            record = packages.setdefault(key, dict(package, referencedBy=[]))
            record['referencedBy'].append(path)
        images.extend(inputs(path, data))
    if not lock:
        raise ValueError('Missing component lock')
    imported = components(lock, files)
    rows = [packages[k] for k in sorted(packages)]
    for row in rows:
        if row['ecosystem'] == 'cargo':
            row.update(archive_license(cache, row))
        elif row['ecosystem'] == 'npm':
            row.update(npm_archive(npm_cache, row))
    summary = {'files': len(files), 'media': sum('media' in f['tags'] for f in files.values()),
               'importedFiles': sum(c['files'] for c in imported), 'imageReferences': len(images),
               'locksAndRequirements': len({p for r in rows for p in r['referencedBy']}),
               'dependencyRecords': dict(Counter(r['ecosystem'] for r in rows)),
               'archivesVerified': dict(Counter(r['ecosystem'] for r in rows if r.get('verifiedArchive'))),
               'npmMetadataDifferences': sum('archiveLicense' in r and r['archiveLicense'] != r.get('declaredLicense') for r in rows),
               'missingLicenseExpression': dict(Counter(r['ecosystem'] for r in rows if not r.get('declaredLicense')))}
    return {'tree': tree, 'summary': summary, 'format': 'veyndo.distribution-inventory/1',
            'mitTransitionCommit': TRANSITION, 'declarationsOnly': True, 'consentAssessed': False,
            'scope': 'Tracked files, Cargo and npm locks, direct Python pins and static image declarations',
            'components': imported, 'packages': rows, 'images': images, 'files': list(files.values())}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cargo-cache', action='store_true', help='Read checksum verified local archives without downloading')
    parser.add_argument('--npm-cache', action='store_true', help='Check local npm archive integrity and license declarations')
    parser.add_argument('--output', type=Path, help='Write a full report to a new file, otherwise show counts only')
    args = parser.parse_args()
    cache = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo')) / 'registry/cache'
    npm_cache = Path(os.environ.get('npm_config_cache', Path.home() / '.npm')) / '_cacache/content-v2'
    report = inventory(cache if args.cargo_cache else None, npm_cache if args.npm_cache else None)
    if args.output:
        with args.output.open('x') as out:
            json.dump(report, out, sort_keys=True, indent=2)
            out.write('\n')
    print(json.dumps({'tree': report['tree'], **report['summary']}, indent=2))
