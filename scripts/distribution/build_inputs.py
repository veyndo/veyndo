"""Check without building that each production Dockerfile copies every file its Rust crates compile in, so a new embedded file cannot break an image unnoticed."""
import os
from pathlib import Path
import re
import subprocess
import tomllib

from distribution.addresses import compiled
from distribution.shipped import IMAGES, cargo_build

ROOT = Path(__file__).resolve().parents[2]
EMBEDDED = re.compile(r'\binclude(?:_str|_bytes|_dir)?!\(\s*"([^"]+)"')
MODULE = re.compile(r'^\s*#\[path = "([^"]+)"\]', re.M)
#: Targets and modules a release build of a binary does not compile.
NOT_COMPILED = re.compile(r'(?:^|/)(?:tests|examples|benches)/|(?:^|/)(?:\w+_)?tests\.rs$')


def copied(dockerfile):
    """Repository paths present in the stage that runs cargo build, in the order of its COPY lines."""
    stage = []
    for line in dockerfile.replace('\\\n', ' ').splitlines():
        if line.startswith('FROM '):
            stage = []
        elif line.startswith('COPY ') and '--from=' not in line:
            words = [word for word in line.split()[1:] if not word.startswith('--')]
            stage += [os.path.normpath(word) for word in words[:-1]]
        elif 'cargo build' in line:
            return stage
    raise ValueError('The Dockerfile has no cargo build command')


def covered(path, folders):
    return any(path == folder or path.startswith(folder + '/') for folder in folders)


def read_manifest(folder):
    return tomllib.loads((ROOT / folder / 'Cargo.toml').read_text())


def dependencies(folder, manifest, shared, kinds=('dependencies', 'build-dependencies')):
    """Folders of the local packages this manifest names."""
    tables = [manifest, *manifest.get('target', {}).values()]
    for name, row in ((name, row) for table in tables for kind in kinds for name, row in table.get(kind, {}).items()):
        if isinstance(row, dict) and row.get('workspace') and isinstance(shared.get(name), dict) and 'path' in shared[name]:
            yield os.path.normpath(shared[name]['path'])
        elif isinstance(row, dict) and 'path' in row:
            yield os.path.normpath(os.path.join(folder, row['path']))


def workspace():
    """Folder and manifest of every workspace package, read without cargo so that the check runs where nothing is installed.

    Cargo also counts a package as a member that another member names by its path."""
    root = read_manifest('.')['workspace']
    shared, manifests = root.get('dependencies', {}), {}
    pending = ['.', *(path.parent.relative_to(ROOT).as_posix() for member in root['members'] for path in ROOT.glob(f'{member}/Cargo.toml'))]
    while pending:
        folder = pending.pop()
        if folder not in manifests:
            manifests[folder] = read_manifest(folder)
            pending += dependencies(folder, manifests[folder], shared, ('dependencies', 'build-dependencies', 'dev-dependencies'))
    return shared, manifests


def compiled_packages(package, shared, manifests):
    """Folders of the local packages a build of this package compiles; what only its tests need is not among them."""
    pending, seen = [folder for folder, manifest in manifests.items() if manifest['package']['name'] == package], set()
    while pending:
        folder = pending.pop()
        if folder not in seen:
            seen.add(folder)
            pending += dependencies(folder, manifests[folder], shared)
    return seen


def sources(folder):
    """Rust sources of one package; the root package owns only src and its build script."""
    listed = subprocess.check_output(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', folder], cwd=ROOT).decode()
    for path in filter(None, listed.split('\0')):
        inner = path if folder == '.' else path[len(folder) + 1:]
        if path.endswith('.rs') and not NOT_COMPILED.search(inner) and (folder != '.' or path.startswith('src/') or path == 'build.rs'):
            yield path


def embedded(path, text):
    """Repository paths a source compiles in, with their line."""
    text = compiled(path, text)
    for pattern in (EMBEDDED, MODULE):
        for match in pattern.finditer(text):
            target = os.path.normpath(os.path.join(os.path.dirname(path), match[1]))
            if not NOT_COMPILED.search(target):
                yield target, text.count('\n', 0, match.start(1)) + 1


def missing(dockerfile, packages, files):
    """What the image build would not find: manifests of the workspace and files that its crates embed."""
    folders = copied(dockerfile)
    found = [f'{folder}/Cargo.toml (a workspace package)' for folder in packages if folder != '.' and not covered(f'{folder}/Cargo.toml', folders)]
    for path, text in files:
        if not covered(path, folders):
            found.append(path)
        found += [f'{target} (embedded by {path}:{line})' for target, line in embedded(path, text) if not covered(target, folders)]
    return sorted(set(found))


def check():
    (shared, manifests), counts = workspace(), []
    for image, name in IMAGES.items():
        dockerfile = (ROOT / name).read_text()
        used = compiled_packages(cargo_build(dockerfile)[0], shared, manifests)
        files = [(path, (ROOT / path).read_text()) for folder in sorted(used) for path in sources(folder)]
        absent = missing(dockerfile, manifests, files)
        if absent:
            raise ValueError(f'{name} does not copy files that its build of the {image} image needs:\n- ' + '\n- '.join(absent))
        counts.append(f'{len(files)} sources for {image}')
    return f'PASS every file compiled into the production images is copied by its Dockerfile ({", ".join(counts)})'
