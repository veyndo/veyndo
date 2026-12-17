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


def build(source, output):
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        stage = Path(tmp)
        compiler = stage / 'compiler'
        compile_modules(compiler)
        bundle = stage / 'bundle'
        bundle.mkdir()
        lock = bundle / 'project.lock.json'
        lock.write_text(read(compiler, '--project-lock', source))
        selected = json.loads(lock.read_text())['lock']['selected']['modules']
        binary = bundle / 'veyndo'
        compile_modules(binary, selected)
        if sorted(json.loads(read(binary, '--project-catalog'))) != sorted(selected):
            raise ValueError('compiled providers do not match the project')
        read(binary, '--project-check', lock)
        bundle.rename(output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='veyndo.json for a local project')
    parser.add_argument('output', type=Path, help='new directory for the executable and verified lock')
    args = parser.parse_args()
    build(args.source, args.output)
