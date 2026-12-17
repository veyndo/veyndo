#!/usr/bin/env python3
"""Build a standalone project from the host's verified selection and publish it with its lock."""
import argparse
import fcntl
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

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


def read(binary, *args):
    return subprocess.check_output([binary, *args], text=True)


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
        optional = {'pos', 'b2b'}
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


def build(source, output, server=False):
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
            compile_modules(compiler)
            lock.write_text(read(compiler, '--project-lock', source))
            selected = json.loads(lock.read_text())['lock']['selected']['modules']
            compile_modules(binary, selected)
        if sorted(json.loads(read(binary, '--project-catalog'))) != sorted(selected):
            raise ValueError('compiled providers do not match the project')
        read(binary, '--project-check', lock)
        bundle.rename(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--server', action='store_true', help='build the native server for the selected modules')
    parser.add_argument('source', type=Path, help='veyndo.json for the project')
    parser.add_argument('output', type=Path, help='new directory for the executable and verified lock')
    args = parser.parse_args()
    build(args.source, args.output, args.server)
