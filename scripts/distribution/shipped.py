"""List what the production images really ship: linked crates, bundled npm packages, guest runtimes and vendored files."""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[2]
BUNDLES = ROOT / 'frontend/dist/licenses'
#: Every production image, the Dockerfile that builds it and the platforms it is built for.
IMAGES = {'commerce': 'deploy/Dockerfile', 'connectors': 'extensions/services/connectors/Dockerfile',
          'migration': 'extensions/apps/migration/Dockerfile'}
TARGETS = ('x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu')
#: Vite builds whose module graph the build records; `npm run build` writes one list per build.
FRONTEND_BUNDLES = ('main', 'mcp', 'gallery')
GLASS_RUNTIME = ROOT / 'crates/host/assets/glass/build.json'
VERIFIER = ROOT / 'deploy/verifier/package-lock.json'


def cargo_build(dockerfile):
    """The package, the binary and the feature arguments of the image's own `cargo build` line."""
    commands = re.findall(r'cargo build ([^\n&|;]+)', dockerfile)
    if len(commands) != 1:
        raise ValueError('A production Dockerfile must contain exactly one cargo build command')
    words = commands[0].split()
    package, binary, features, position = 'veyndo', None, [], 0
    while position < len(words):
        word = words[position]
        if word == '--bin':
            position += 1
            binary = words[position]
        elif word == '--package':
            position += 1
            package = words[position]
        elif word == '--features':
            position += 1
            features += ['--features', words[position]]
        elif word in ('--no-default-features', '--all-features') or word.startswith('--features='):
            features.append(word)
        elif word not in ('--release', '--locked', '--offline'):
            raise ValueError(f'Review the cargo argument {word!r}: it can change which crates are linked')
        position += 1
    if not binary or '--locked' not in words:
        raise ValueError('A production image must build one named binary from the committed lock file')
    return package, binary, features


def cargo_tree(target, scope, edges):
    command = ['cargo', 'tree', '--locked', '--offline', '--target', target, *scope,
               '-e', edges, '--prefix', 'depth', '-f', '{p}|{l}']
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True, env={**os.environ, 'CARGO_TERM_COLOR': 'never'})
    if done.returncode:
        raise ValueError(f'cargo tree failed for {target}; run cargo fetch --locked first:\n{done.stderr.strip()[-2000:]}')
    return done.stdout


def cargo_graph(output):
    """Package rows and edges of one `cargo tree --prefix depth` listing."""
    rows, edges, path = {}, {}, []
    for line in filter(None, output.splitlines()):
        match = re.fullmatch(r'(\d+)(\S+) v(\S+)((?: \([^)]*\))*)\|(.*)', line.replace(' (*)', ''))
        if not match:
            raise ValueError(f'Unexpected cargo tree line {line!r}')
        depth, name, version, origin, licence = int(match[1]), match[2], match[3], match[4], match[5].strip()
        key = f'{name} {version}'
        rows[key] = {'ecosystem': 'cargo', 'name': name, 'version': version, 'licence': licence or None,
                     'local': next(iter(re.findall(r'\((/[^)]*)\)', origin)), None)}
        edges.setdefault(key, set())
        path[depth:] = [key]
        if depth:
            edges[path[depth - 1]].add(key)
    return rows, edges


def reachable(edges, starts):
    seen, pending = set(), list(starts)
    while pending:
        key = pending.pop()
        if key not in seen:
            seen.add(key)
            pending += edges[key]
    return seen


def binary_roots(package, binary, rows, edges):
    """A binary under src/bin links only the crates it names; every other binary links its whole package."""
    source = ROOT / 'src/bin' / f'{binary}.rs'
    top = next(key for key, row in rows.items() if row['name'] == package)
    if package != 'veyndo' or not source.is_file():
        return [top]
    named = set(re.findall(r'\b([a-z][a-z0-9_]*)::', source.read_text()))
    if 'veyndo' in named:
        return [top]
    roots = [key for key in edges[top] if rows[key]['name'].replace('-', '_') in named]
    if not roots:
        raise ValueError(f'{source.name} names no linked crate')
    return roots


def crates():
    """Linked crates per image over both platforms, and the workspace's other crates: build, macro, test and other tools."""
    linked, others, trees = {}, {}, {}
    for image, dockerfile in IMAGES.items():
        package, binary, features = cargo_build((ROOT / dockerfile).read_text())
        for target in TARGETS:
            key = (target, package, tuple(features))
            if key not in trees:
                trees[key] = cargo_graph(cargo_tree(target, ['-p', package, *features], 'normal,no-proc-macro'))
                others.update(cargo_graph(cargo_tree(target, ['--workspace'], 'normal,build,dev'))[0])
            rows, edges = trees[key]
            for name in reachable(edges, binary_roots(package, binary, rows, edges)):
                linked.setdefault(name, dict(rows[name], images=set()))['images'].add(image)
    shipped = [dict(row, images=sorted(row['images'])) for _, row in sorted(linked.items())]
    tools = [row for name, row in sorted(others.items()) if name not in linked and not row['local']]
    return shipped, tools


def own_crates(rows, components, policy):
    """Names of the linked crates that are built from folders of this repository and stand under its licence. The registry
    check does not see such a folder, so one that states another licence is the work of others and needs a vendored entry."""
    reviewed = [path.rstrip('/') for path in (*(row['path'] for row in components.values()),
                                              *(path for row in policy['vendored'] for path in row['paths']))]
    own, foreign = [], []
    for row in filter(lambda row: row['local'], rows):
        folder = os.path.relpath(row['local'], ROOT)
        stated = tomllib.loads((Path(row['local']) / 'Cargo.toml').read_text())['package']
        ours = 'license' not in stated and stated.get('license-file') == ('LICENSE' if folder == '.' else {'workspace': True})
        if ours or any(folder == path or folder.startswith(path + '/') for path in reviewed):
            own.append(row['name'])
        else:
            foreign.append(f'cargo package {row["name"]} {row["version"]} in {folder} ({stated.get("license") or stated.get("license-file") or "no licence"})')
    if foreign:
        raise ValueError('Folders of this repository that do not state its own licence are linked into an image without a vendored entry in '
                         'deploy/licenses/policy.json: ' + ', '.join(foreign))
    return own


def cargo_checksums():
    lock = tomllib.loads((ROOT / 'Cargo.lock').read_text())
    return {f'{row["name"]} {row["version"]}': row.get('checksum') for row in lock['package'] if 'source' in row}


def lock_digests():
    """One digest per lock file over its external packages: a new or changed one makes the measured record stale."""
    npm = {path: locked_npm(json.loads((ROOT / path).read_text())).values()
           for path in ('frontend/package-lock.json', str(VERIFIER.relative_to(ROOT)))}
    rows = {'Cargo.lock': [f'{name} {checksum}' for name, checksum in cargo_checksums().items()],
            **{path: [f'{row["name"]} {row["version"]} {row["checksum"]}' for row in entries] for path, entries in npm.items()}}
    return {path: hashlib.sha256('\n'.join(sorted(lines)).encode()).hexdigest() for path, lines in rows.items()}


def locked_npm(lock):
    return {location: {'ecosystem': 'npm', 'name': row.get('name') or location.split('node_modules/')[-1],
                       'version': row.get('version'), 'licence': row.get('license'), 'checksum': row.get('integrity')}
            for location, row in lock['packages'].items() if location}


def bundled_npm(directory=BUNDLES):
    """npm packages whose modules a finished frontend build contains, as recorded by the build itself."""
    lock = locked_npm(json.loads((ROOT / 'frontend/package-lock.json').read_text()))
    found = {}
    for bundle in FRONTEND_BUNDLES:
        record = Path(directory) / f'{bundle}.json'
        if not record.is_file():
            raise ValueError(f'Missing {record}; run npm run build in frontend first')
        for location in json.loads(record.read_text())['packages']:
            if location not in lock:
                raise ValueError(f'The frontend bundle {bundle} contains {location}, which the lock file does not pin')
            row = lock[location]
            entry = found.setdefault(f'{row["name"]} {row["version"]}', dict(row, images=['commerce'], bundles=set()))
            entry['bundles'].add(bundle)
    return found


def guest_runtimes(found):
    """Libraries the Glass build links into generated pages; the standard runtime ships inside the server."""
    lock = locked_npm(json.loads((ROOT / 'frontend/package-lock.json').read_text()))
    for library in json.loads(GLASS_RUNTIME.read_text())['libraries']:
        if library['integrity'].startswith('sha256-'):
            continue  # First-party source from sdks/, identified by the hash of its files.
        row = lock.get(f'node_modules/{library["name"]}')
        if not row or (row['version'], row['checksum']) != (library['version'], library['integrity']):
            raise ValueError(f'The Glass runtime records {library["name"]} {library["version"]}, which the lock file does not pin')
        found.setdefault(f'{row["name"]} {row["version"]}', dict(row, images=['commerce'], bundles=set()))['bundles'].add('glass-runtime')
    return found


def verifier_npm(found):
    """Everything the lock file of the page verifier installs is in its image."""
    if VERIFIER.is_file():
        for row in locked_npm(json.loads(VERIFIER.read_text())).values():
            entry = found.setdefault(f'{row["name"]} {row["version"]}', dict(row, images=[], bundles=set()))
            if entry['checksum'] != row['checksum']:
                raise ValueError(f'{row["name"]} {row["version"]} has two different archives in the lock files')
            entry['images'] = sorted({*entry['images'], 'verifier'})
    return found


def npm_packages(directory=BUNDLES):
    found = verifier_npm(guest_runtimes(bundled_npm(directory)))
    return [dict(row, bundles=sorted(row['bundles'])) for _, row in sorted(found.items())]


FOREIGN = re.compile(rb'(?mi)^.{0,30}(?:copyright\s+(?:\(c\)|[0-9])|SPDX-License-Identifier:)|@license\b|@preserve\b')


def build_inputs():
    """Tracked files that a production Dockerfile copies into a build or into the image."""
    copied = set()
    for dockerfile in IMAGES.values():
        for line in (ROOT / dockerfile).read_text().splitlines():
            words = line.split()
            if words[:1] == ['COPY'] and not any(word.startswith('--from') for word in words):
                copied |= {word.rstrip('/').replace('*', '') for word in words[1:-1] if not word.startswith('--')}
    tracked = subprocess.check_output(['git', 'ls-files', '-z'], cwd=ROOT).decode().split('\0')
    return sorted(path for path in tracked if path and any(
        path == item or path.startswith(item + '/') or (not (ROOT / item).exists() and path.startswith(item)) for item in copied))


def vendored(policy, components):
    """Reviewed third-party files, and files with a foreign notice that nobody reviewed."""
    reviewed = policy['vendored']
    unreviewed = []
    for row in reviewed:
        for path in (*row['paths'], row['notice']):
            if not (ROOT / path).exists():
                raise ValueError(f'The reviewed vendored path {path} no longer exists')
        if len(row['reason'].split()) < 6:
            raise ValueError(f'The vendored entry {row["name"]} needs a reason')
    known = [path.rstrip('/') for row in reviewed for path in (*row['paths'], row['notice'])]
    # The generated notices are the answer to this question, not a file that needs one.
    known += [row['path'] for row in components.values()] + ['deploy/notices']
    for path in build_inputs():
        if any(path == item or path.startswith(item + '/') for item in known) or PurePosixPath(path).name in ('LICENSE', 'THIRD_PARTY.md'):
            continue
        data = (ROOT / path).read_bytes() if (ROOT / path).is_file() else b''
        if b'\0' not in data[:8192] and FOREIGN.search(data):
            unreviewed.append(path)
    if unreviewed:
        raise ValueError('Files with a copyright or licence marker are copied into an image without a vendored entry in '
                         'deploy/licenses/policy.json: ' + ', '.join(unreviewed))
    return reviewed
