"""Find addresses of the project's own services in shipped sources. Each needs a reviewed entry in deploy/addresses.json that says why an installation does not depend on it."""
import json
from pathlib import Path, PurePosixPath
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
REVIEWED = ROOT / 'deploy/addresses.json'
#: The list itself, and the one source of image names, which scripts/distribution/names.py compares.
LISTS = ('deploy/addresses.json', 'deploy/images.conf')
#: Hosts, repositories and registries run by the project. Neutral examples end in .example or .test.
OURS = re.compile(
    r'(?<![\w-])(?:(?:[a-z0-9-]+\.)*(?:veyndo\.ai|vendune\.[a-z]{2,})'
    r'|sthamann\.github\.io|[a-z0-9.-]+\.code\.run'
    r'|(?:github\.com|raw\.githubusercontent\.com|api\.github\.com/repos)/(?:veyndo|vendune|sthamann)(?:/[\w.-]+)?'
    r'|ghcr\.io(?:/[\w.-]+)*)(?![\w-])', re.I)
#: Everything a server, a browser, a command line tool or an installation script is made of. Migrations, profiles, reviewed
#: app manifests and the demo shop below fixtures/ are compiled into the server.
SHIPPED = ('src/', 'components/', 'crates/', 'extensions/', 'contracts/', 'sdks/', 'templates/', 'deploy/', 'frontend/',
           'migrations/', 'profiles/', 'fixtures/', 'reference/app-manifests/', 'tools/',
           'compose.yaml', 'compose.try.yaml', 'scripts/try.sh', 'scripts/prepare_host.py', 'scripts/glass/')
#: Documents and tests describe or exercise addresses; they do not run in an installation.
OUTSIDE = re.compile(r'\.md$|(?:^|/)(?:tests?|\.github)/|/fixtures/|(?:^|/)tests?\.rs$|\.test\.tsx?$|^deploy/(?:notices|licenses)/')
#: A formatted Rust test module: it ends at the closing brace with the indentation of its attribute.
TEST_MODULE = re.compile(r'^( *)#\[cfg\(test\)\]\n(?: *#\[[^\n]*\]\n)*\1(?:pub(?:\([^)]*\))? )?mod \w+ \{\n.*?^\1\}$', re.M | re.S)
KINDS = {
    'identifier': 'a name that programs compare; the installation never opens it',
    'link': 'a page a person may open; nothing loads it',
    'package': 'where a locked build dependency comes from',
    'provenance': 'a record of where a file came from',
    'refusal': 'a host a tool refuses to touch',
    'setting': 'the one place where an operator changes it',
}


def shipped(path):
    return path.startswith(SHIPPED) and not OUTSIDE.search(path) and path not in LISTS


def compiled(path, text):
    """The text without Rust test modules, which no release build contains; line numbers stay the same."""
    if not path.endswith('.rs'):
        return text
    return TEST_MODULE.sub(lambda match: '\n' * match[0].count('\n'), text)


def mentions(files):
    """Every (path, address) with its first line."""
    found = {}
    for path, text in files:
        text = compiled(path, text)
        for match in OURS.finditer(text):
            found.setdefault((path, match[0].lower().rstrip('.')), text.count('\n', 0, match.start()) + 1)
    return found


def tracked():
    names = subprocess.check_output(['git', 'ls-files', '-z', '--cached', '--others', '--exclude-standard'], cwd=ROOT)
    for path in names.decode().split('\0'):
        if path and shipped(path) and (ROOT / path).is_file():
            data = (ROOT / path).read_bytes()
            if b'\0' not in data[:8192]:
                yield path, data.decode('utf-8', 'replace')


def reviewed(rows=None):
    rows = json.loads(REVIEWED.read_text())['addresses'] if rows is None else rows
    entries = {}
    for row in rows:
        if row.get('kind') not in KINDS or len(row.get('reason', '').split()) < 6:
            raise ValueError(f'The reviewed address {row.get("address")} needs a known kind and a reason')
        for path in row['paths']:
            entries[(path, row['address'])] = row
    return entries


def problems(found, entries):
    fresh = [f'{path}:{line} contains {address}' for (path, address), line in sorted(found.items()) if (path, address) not in entries]
    stale = [f'{path} no longer contains {address}' for path, address in sorted(set(entries) - set(found))]
    return fresh, stale


def check(files=None, rows=None):
    found, entries = mentions(tracked() if files is None else files), reviewed(rows)
    fresh, stale = problems(found, entries)
    if fresh:
        raise ValueError('Shipped sources contain an address of ours that nobody reviewed:\n- ' + '\n- '.join(fresh)
                         + '\nRead it from the configuration of the installation, or review why nothing depends on it in deploy/addresses.json')
    if stale:
        raise ValueError('Remove these entries from deploy/addresses.json:\n- ' + '\n- '.join(stale))
    kinds = sorted({row['kind'] for row in entries.values()})
    return f'PASS {len(found)} reviewed addresses of ours in shipped sources ({", ".join(kinds)}); none is a default an installation depends on'
