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


def artifact_manifest(bundle):
    """The build output binds exact executable bytes separately from the portable project lock."""
    lock = json.loads((bundle / 'project.lock.json').read_text())
    migrations = {name: digest for provider in lock['lock']['providers'].values()
                  for name, digest in provider.get('migrationDigests', {}).items()}
    if migrations != {name: sha256(ROOT / name) for name in lock['lock']['selected']['migrationFiles']}:
        raise ValueError('Compiled migration set differs from source')
    return {'lockSha256': lock['lockSha256'], 'binarySha256': sha256(bundle / 'veyndo'),
            'migrationDigests': migrations,
            'uiSha256': sha256(bundle / 'ui.json') if (bundle / 'ui.json').is_file() else None}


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
        bundle.rename(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--server', action='store_true', help='build the native server and web assets for the selected modules')
    parser.add_argument('--trusted-provider', type=Path, action='append', default=[],
                        help='link a trusted native provider crate (executes local code, repeatable)')
    parser.add_argument('source', type=Path, help='veyndo.json for the project')
    parser.add_argument('output', type=Path, help='new directory for the executable and verified lock')
    args = parser.parse_args()
    build(args.source, args.output, args.server, args.trusted_provider)
