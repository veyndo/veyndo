"""Keep one source for the published image names: every other mention must agree with deploy/images.conf."""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SOURCE = 'deploy/images.conf'
MENTION = re.compile(r'ghcr\.io/[\w.-]+/[\w.-]+')
#: Dated records name what was published then; tests name invented images.
HISTORY = ('docs/evidence/', 'docs/plans/', 'scripts/testing/')


def published(text=None):
    rows = {}
    for line in (text if text is not None else (ROOT / SOURCE).read_text()).splitlines():
        if not line.strip() or line.startswith('#'):
            continue
        match = re.fullmatch(r'([A-Z][A-Z0-9_]*)=([a-z0-9.-]+(?:/[a-z0-9._-]+)+):([\w.-]+)', line)
        if not match:
            raise ValueError(f'{SOURCE}: write NAME=registry/owner/image:tag, not {line!r}')
        rows[match[1]] = (match[2], match[3])
    return rows


def loaded_by_try():
    """The references scripts/try.sh loads on a new machine."""
    return [':'.join(published()[name]) for name in ('VEYNDO_IMAGE', 'VEYNDO_CONNECTORS_IMAGE', 'VEYNDO_VERIFIER_IMAGE')]


def disagreements(files, names):
    """Mentions of a registry name that the source does not define, and names written into code instead of read."""
    allowed = {repository for repository, _ in names.values()}
    found = []
    for path, text in files:
        if path == SOURCE or path.startswith(HISTORY):
            continue
        for match in MENTION.finditer(text):
            name = match[0].rstrip('.')
            line = text.count('\n', 0, match.start()) + 1
            if name not in allowed:
                found.append(f'{path}:{line} names {name}, which {SOURCE} does not define')
            elif not path.endswith('.md'):
                found.append(f'{path}:{line} repeats {name}; read it from {SOURCE}')
    return found


def tracked():
    for path in subprocess.check_output(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard'], cwd=ROOT).decode().split('\0'):
        if path and (ROOT / path).is_file():
            data = (ROOT / path).read_bytes()
            if b'ghcr.io/' in data:
                yield path, data.decode('utf-8', 'replace')


def check():
    names = published()
    found = disagreements(tracked(), names)
    if found:
        raise ValueError('\n'.join(found))
    return f'PASS {len(names)} image names from {SOURCE}; compose, scripts, workflows and documents agree'
