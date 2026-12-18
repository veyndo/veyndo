#!/usr/bin/env python3
"""Build a standalone project from the host's verified selection and publish it with its lock."""
import argparse
import fcntl
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target' / 'local-project'


def compile_modules(destination, selected=None):
    command = ['cargo', 'build', '--locked', '-p', 'veyndo-modules', '--target-dir', TARGET]
    if selected is not None:
        command.append('--no-default-features')
        if selected:
            command.extend(['--features', ','.join(selected)])
    # Cargo releases its build lock before we copy the shared executable.
    TARGET.mkdir(parents=True, exist_ok=True)
    with (TARGET / 'project-build.lock').open('a') as guard:
        fcntl.flock(guard, fcntl.LOCK_EX)
        subprocess.run(command, cwd=ROOT, check=True)
        shutil.copy2(TARGET / 'debug' / 'veyndo-modules', destination)


def trusted_adapters(paths):
    """Only operator-supplied crate paths are executable. Project specs never name code locations."""
    adapters = {}
    for path in paths:
        path = path.resolve(strict=True)
        with (path / 'Cargo.toml').open('rb') as source:
            package = tomllib.load(source)['package']
        provider = package['metadata']['veyndo']['provider']
        if not isinstance(provider, str) or not provider or provider in adapters:
            raise ValueError(f'Invalid or duplicate trusted provider {provider!r}')
        adapters[provider] = (package['name'], path)
    return adapters


def compile_adapters(destination, adapters, selected=None):
    """Link only selected native adapters into an ordinary host executable.

    A trusted crate exports register(&mut Catalog, &mut Registry) -> Check<()> and a single
    package.metadata.veyndo.provider key. Enforce the mapping on the resulting executable.
    """
    enabled = sorted(adapters if selected is None else set(selected) & adapters.keys())
    if not enabled:
        compile_modules(destination, selected)
        return
    features = ['default'] if selected is None else sorted(set(selected) - adapters.keys())
    manifest = ['[workspace]', '[package]', 'name = "veyndo-project"', 'version = "0.1.0"',
                'edition = "2024"', '[dependencies]']
    imports = [('veyndo-host', 'veyndo-host', ROOT / 'crates/host', []),
               ('veyndo-modules', 'veyndo-modules', ROOT / 'crates/modules', features)]
    program = ['//! Link explicitly trusted providers to the standard project host.',
               'fn main() -> veyndo_host::Check<()> {',
               'let mut catalog = veyndo_host::Catalog::new();',
               'let mut registry = veyndo_modules::register(&mut catalog)?;']
    for i, provider in enumerate(enabled):
        alias = f'adapter_{i}'
        package, path = adapters[provider]
        imports.append((alias, package, path, []))
        program.extend(['let before = catalog.len();', f'{alias}::register(&mut catalog, &mut registry)?;',
                        f'assert!(catalog.len()==before+1 && registry.contains({json.dumps(provider)}));'])
    program.extend(['let args = std::env::args().skip(1).collect::<Vec<_>>();',
                    'veyndo_host::process::enter_with(&catalog, &registry, &args);', 'Ok(())', '}'])
    for alias, package, path, flags in imports:
        manifest.append(f'{alias} = {{ package = {json.dumps(package)}, path = {json.dumps(str(path))}, '
                        f'default-features = false, features = {json.dumps(flags)} }}')
    TARGET.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp, (TARGET / 'project-build.lock').open('a') as guard:
        fcntl.flock(guard, fcntl.LOCK_EX)
        project = Path(tmp)
        (project / 'src').mkdir()
        (project / 'Cargo.toml').write_text('\n'.join(manifest))
        (project / 'src/main.rs').write_text('\n'.join(program))
        shutil.copyfile(ROOT / 'Cargo.lock', project / 'Cargo.lock')
        # Keep dependency versions from the workspace. Permit only already-available crates.
        subprocess.run(['cargo', 'metadata', '--offline', '--format-version', '1'],
                       cwd=project, stdout=subprocess.DEVNULL, check=True)
        subprocess.run(['cargo', 'build', '--frozen', '--target-dir', TARGET], cwd=project, check=True)
        shutil.copy2(TARGET / 'debug' / 'veyndo-project', destination)


def sha256(path):
    with path.open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def bundle_files(root):
    """Enumerate regular files without following links or ignoring unreadable subdirectories."""
    if root.is_symlink() or not root.is_dir():
        raise ValueError('Expected a regular project directory')
    for entry in root.iterdir():
        if entry.is_symlink():
            raise ValueError('Project bundles cannot contain links')
        if entry.is_dir():
            yield from bundle_files(entry)
        elif entry.is_file():
            yield entry
        else:
            raise ValueError('Unexpected special file in project bundle')


def artifact_manifest(bundle, *, check_source=True):
    """Bind the physical files and logical lock. Offline verification never opens a path from the lock."""
    paths = {path.relative_to(bundle).as_posix() for path in bundle_files(bundle)}
    paths.discard('artifact.json')
    ui_files = {p.removeprefix('frontend/dist/') for p in paths if p.startswith('frontend/dist/')}
    required = {'project.lock.json', 'veyndo'}
    if 'ui.json' in paths:
        if not ui_files:
            raise ValueError('Missing web assets')
        required.add('ui.json')
        required.update('frontend/dist/' + name for name in ui_files)
    if paths != required:
        raise ValueError('Missing or unexpected project files')
    lock_file = bundle / 'project.lock.json'
    lock = json.loads(lock_file.read_bytes())
    selection = lock['lock']['selected']
    migrations = {name: digest for provider in lock['lock']['providers'].values()
                  for name, digest in provider.get('migrationDigests', {}).items()}
    if set(migrations) != set(selection['migrationFiles']):
        raise ValueError('Inconsistent compiled migration set')
    if check_source and migrations != {name: sha256(ROOT / name) for name in migrations}:
        raise ValueError('Compiled migration set differs from source')
    ui_digest = None
    if ui_files:
        raw = (bundle / 'ui.json').read_bytes()
        ui = json.loads(raw)
        if (ui['lockSha256'] != lock['lockSha256'] or ui['studio'] != selection['studio']
                or ui['files'] != {name: sha256(bundle / 'frontend/dist' / name) for name in ui_files}):
            raise ValueError('Web assets or Studio selection differ from the project')
        ui_digest = hashlib.sha256(raw).hexdigest()
    return {'format': 2, 'lockSha256': lock['lockSha256'], 'lockFileSha256': sha256(lock_file),
            'binarySha256': sha256(bundle / 'veyndo'), 'migrationDigests': migrations, 'uiSha256': ui_digest}


def verify_bundle(bundle, expected_sha256):
    """Compare an immutable copy with the builder's externally supplied pin without executing code."""
    manifest = bundle / 'artifact.json'
    if bundle.is_symlink() or manifest.is_symlink() or not manifest.is_file():
        raise ValueError('Expected a regular artifact manifest')
    raw = manifest.read_bytes()
    if hashlib.sha256(raw).hexdigest() != expected_sha256:
        raise ValueError('Unexpected artifact manifest digest')
    # Check the binary and lock bytes before interpreting any metadata inside the lock.
    expected = json.loads(raw)
    if expected.get('format') != 2:
        raise ValueError('Rebuild this project with a version 2 artifact manifest')
    for key, name in [('lockFileSha256', 'project.lock.json'), ('binarySha256', 'veyndo')]:
        path = bundle / name
        if path.is_symlink() or not path.is_file() or sha256(path) != expected[key]:
            raise ValueError(f'Unexpected or missing {name}')
    if expected != artifact_manifest(bundle, check_source=False):
        raise ValueError('Project bundle does not match the reviewed manifest')
    return expected['lockSha256']


def read(binary, *args):
    return subprocess.check_output([binary, *args], text=True)


def optional_modules():
    """Identify native features that directly enable their own component dependency."""
    with (ROOT / 'Cargo.toml').open('rb') as source:
        manifest = tomllib.load(source)
    return {name for name, entries in manifest['features'].items()
            if any('dep:' + dep in entries and spec.get('optional') and spec.get('path') == 'components/' + name
                   for dep, spec in manifest['dependencies'].items() if isinstance(spec, dict))}


def compile_server(source, binary, lock):
    """Use the full compiler to resolve the project, then verify the exact reduced executable."""
    target = ROOT / 'target'
    executable = target / 'debug' / 'veyndo'
    command = ['cargo', 'build', '--locked', '-p', 'veyndo', '--bin', 'veyndo', '--target-dir', target]
    target.mkdir(parents=True, exist_ok=True)
    with (target / 'server-build.lock').open('a') as guard:
        fcntl.flock(guard, fcntl.LOCK_EX)
        subprocess.run(command, cwd=ROOT, check=True)
        lock.write_text(read(executable, '--project-lock', source))
        selected = set(json.loads(lock.read_text())['lock']['selected']['modules'])
        native = set(json.loads(read(executable, '--module-contracts')))
        optional = optional_modules()
        unsupported = native - selected - optional
        if unsupported:
            raise ValueError(f'Server cannot yet omit {sorted(unsupported)}')
        features = ['veyndo-modules/' + name for name in sorted(selected - native)]
        features.extend(sorted(selected & optional))
        flags = ['--no-default-features']
        if features:
            flags.extend(['--features', ','.join(features)])
        try:
            subprocess.run(command + flags, cwd=ROOT, check=True)
            shutil.copy2(executable, binary)
        finally:
            # Leave the standard development executable usable by the other suites.
            subprocess.run(command, cwd=ROOT, check=True)
    return sorted(selected)


def build(source, output, server=False, trusted=()):
    if server and trusted:
        raise ValueError('Trusted native adapters are only supported by the standalone pure host')
    adapters = trusted_adapters(trusted)
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        stage = Path(tmp)
        compiler = stage / 'compiler'
        bundle = stage / 'bundle'
        bundle.mkdir()
        lock = bundle / 'project.lock.json'
        binary = bundle / 'veyndo'
        if server:
            selected = compile_server(source, binary, lock)
        else:
            compile_adapters(compiler, adapters)
            lock.write_text(read(compiler, '--project-lock', source))
            selected = json.loads(lock.read_text())['lock']['selected']['modules']
            compile_adapters(binary, adapters, selected)
        if sorted(json.loads(read(binary, '--project-catalog'))) != sorted(selected):
            raise ValueError('compiled providers do not match the project')
        read(binary, '--project-check', lock)
        if server:
            frontend = ROOT / 'frontend'
            subprocess.run(['node', 'scripts/project-build.mjs', bundle.resolve(), *sorted(optional_modules())],
                           cwd=frontend, check=True)
            subprocess.run(['node', 'scripts/precompress.mjs', bundle.resolve() / 'frontend/dist'],
                           cwd=frontend, check=True)
            dist = bundle / 'frontend/dist'
            manifest = bundle / 'ui.json'
            ui = json.loads(manifest.read_text())
            ui['files'] = {path.relative_to(dist).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
                           for path in sorted(dist.rglob('*')) if path.is_file()}
            manifest.write_text(json.dumps(ui, indent=2)+'\n')
        (bundle / 'artifact.json').write_text(json.dumps(artifact_manifest(bundle), indent=2, sort_keys=True)+'\n')
        pin = sha256(bundle / 'artifact.json')
        verify_bundle(bundle, pin)
        bundle.rename(output)
        return pin


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--server', action='store_true', help='build the native server and web assets for the selected modules')
    parser.add_argument('--trusted-provider', type=Path, action='append', default=[],
                        help='link a trusted native provider crate (executes local code, repeatable)')
    parser.add_argument('--verify-sha256', help='verify an existing bundle against an external manifest digest')
    parser.add_argument('source', type=Path, help='veyndo.json to build or a bundle directory to verify')
    parser.add_argument('output', type=Path, nargs='?', help='new directory for the executable and verified lock')
    args = parser.parse_args()
    if args.verify_sha256 is not None:
        if args.output or args.server or args.trusted_provider:
            parser.error('Verification takes a bundle and a trusted digest only')
        try:
            digest = verify_bundle(args.source, args.verify_sha256)
        except (ValueError, KeyError, TypeError, OSError, AttributeError) as error:
            parser.error(str(error))
        print(json.dumps({'verified': True, 'lockSha256': digest, 'artifactSha256': args.verify_sha256}))
    else:
        if args.output is None:
            parser.error('Build requires an output directory')
        print(json.dumps({'artifactSha256': build(args.source, args.output, args.server, args.trusted_provider)}))
