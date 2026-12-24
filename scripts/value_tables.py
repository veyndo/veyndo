#!/usr/bin/env python3
"""Every table that carries money, rights, stock or obligations, with the way its writes reach the kernel.

`value-tables.json` names every table of every migration once: `carries` lists the ones that carry something of value
with the function that writes the kernel in the same transaction, `counts` the ones that only show or prepare a value,
with the reason, and `plain` the rest by component. A new table without an entry fails, so does a file that writes a
table of value and is not listed as its writer. `--draft` prints the entries that are missing."""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LIST = 'value-tables.json'
HOLDS = {'money', 'rights', 'stock', 'obligations'}
# kernel: a table of the kernel itself. with: written in one transaction with the kernel. before: what is asked for or reserved
# until an agreement exists. without: carries value and has no kernel record; the entry says what is missing.
PATHS = {'kernel', 'with', 'before', 'without'}
# Column names that hold an amount or a quantity; a table with one is never plain.
VALUE = re.compile(r'(_minor$|^amount|price|^stock$|quantity|balance|^revenue$|^units$|_units$|capacity|_uses$|^used_count$'
                   r'|(?:^|_)(?:fees?|credits?|debits?|refund(?:s|ed)?|payouts?|deposits?|discounts?|owed|gross|net|points)(?:_|$))')
NAME = r'(?:"?public"?\.)?"?'
WRITE = r'(?i)\b(?:INSERT INTO|MERGE INTO|TRUNCATE(?:\s+TABLE)?|UPDATE(?:\s+ONLY)?|DELETE FROM(?:\s+ONLY)?)\s+' + NAME
CREATE = re.compile(r'(?i)CREATE (?:UNLOGGED )?TABLE(?: IF NOT EXISTS)?\s+' + NAME + r'(\w+)"?\s*\(')
ADD = re.compile(r'(?is)ALTER TABLE(?: IF EXISTS)?(?: ONLY)?\s+' + NAME + r'(\w+)"?\s+([^;]*?ADD COLUMN[^;]*);')
DROP = re.compile(r'(?i)DROP TABLE(?: IF EXISTS)?\s+' + NAME + r'(\w+)')
# The schema of a fresh installation as PostgreSQL writes it out; `schema_baseline` keeps it equal to the migrations. It names
# a table and a column whichever way a migration spells them.
REFERENCE = 'fixtures/schema/reference.sql'
# The migration ledger, which the server creates itself.
LEDGER = 'commerce_migrations'
WORDS = {'constraint', 'primary', 'unique', 'check', 'foreign', 'exclude', 'like'}


def created(text):
    """Name and column list of each CREATE TABLE; the list ends with its closing bracket."""
    for match in CREATE.finditer(text):
        depth, end = 1, match.end()
        while depth and end < len(text):
            depth += {'(': 1, ')': -1}.get(text[end], 0)
            end += 1
        parts, depth, start = [], 0, match.end()
        for at in range(match.end(), end):
            depth += {'(': 1, ')': -1}.get(text[at], 0)
            if text[at] == ',' and depth == 0 or at == end - 1:
                parts.append(text[start:at])
                start = at + 1
        yield match.group(1).lower(), {word.group(1).lower() for part in parts if (word := re.match(r'\s*"?(\w+)', part))} - WORDS


def tables(root):
    """Every table the migrations create and keep, with its columns."""
    found = {}
    for path in sorted([*root.glob('components/*/migrations/*.sql'), *root.glob('extensions/services/connectors/migrations/*.sql')],
                       key=lambda path: (path.name[:4], str(path))):
        text = re.sub(r'(?m)--.*$', '', path.read_text())
        for name, columns in created(text):
            found.setdefault(name, set()).update(columns)
        for name, body in ADD.findall(text):
            columns = found.setdefault(name.lower(), set())
            columns |= {word.lower() for word in re.findall(r'(?i)ADD COLUMN(?: IF NOT EXISTS)?\s+"?(\w+)', body)}
        for name in DROP.findall(text):
            found.pop(name.lower(), None)
    reference = root / REFERENCE
    for name, columns in created(reference.read_text() if reference.is_file() else ''):
        if name != LEDGER:
            found.setdefault(name, set()).update(columns)
    return found


def writers(root, names):
    """The files outside migrations and tests that change rows of each table."""
    if not names:
        return {}
    pattern = re.compile(WRITE + '(' + '|'.join(sorted(map(re.escape, names), key=len, reverse=True)) + r')\b')
    found = {name: set() for name in names}
    for folder in ('src', 'components', 'crates', 'extensions'):
        for path in sorted((root / folder).rglob('*')):
            if path.suffix not in ('.rs', '.sql') or {'target', 'migrations', 'tests', 'node_modules'} & set(path.relative_to(root).parts) \
                    or path.name.endswith(('_tests.rs', '_test.rs')):
                continue
            for table in pattern.findall(path.read_text()):
                found[table.lower()].add(str(path.relative_to(root)))
    return found


def function_exists(root, path):
    file, _, name = path.partition('::')
    source = root / file
    return bool(name) and source.is_file() and re.search(rf'\bfn {re.escape(name)}\b', source.read_text()) is not None


def problems(root, listed):
    """What the list says and the sources do not, or the other way round."""
    wrong = []
    known = tables(root)
    carries, counts = listed['carries'], listed['counts']
    plain = [table for names in listed['plain'].values() for table in names]
    entries = [*carries, *counts, *plain]
    for table in sorted({name for name in entries if entries.count(name) > 1}):
        wrong.append(f'{table} is listed twice')
    for table in sorted(set(known) - set(entries)):
        wrong.append(f'{table} has no entry: say in {LIST} whether it carries money, rights, stock or obligations and how its writes reach the kernel')
    for table in sorted(set(entries) - set(known)):
        wrong.append(f'{table} is listed but no migration creates it')
    for table in sorted(set(plain) & set(known)):
        named = sorted(column for column in known[table] if VALUE.search(column))
        if named:
            wrong.append(f'{table} is listed as plain but has {", ".join(named)}; move it to "carries" or give the reason under "counts"')
    for table, reason in counts.items():
        if len(reason.split()) < 4:
            wrong.append(f'{table}: say why it only shows or prepares a value')
    written = writers(root, carries)
    for table, entry in carries.items():
        if entry.get('holds') not in HOLDS or entry.get('kernel') not in PATHS:
            wrong.append(f'{table}: holds is one of {sorted(HOLDS)}, kernel one of {sorted(PATHS)}')
            continue
        if table.startswith('kernel_') != (entry['kernel'] == 'kernel'):
            wrong.append(f'{table}: only a table of the kernel is its own authority')
        if entry['kernel'] in ('with', 'before') and not function_exists(root, entry.get('path', '')):
            wrong.append(f'{table}: path names no function: {entry.get("path")}')
        if entry['kernel'] in ('before', 'without') and len(entry.get('note', '').split()) < 4:
            wrong.append(f'{table}: the note says what is missing or when the agreement comes')
        for file in sorted(written[table] - set(entry.get('writers', []))):
            wrong.append(f'{file} writes {table} and is not listed as its writer; check that the kernel learns of it')
        for file in sorted(set(entry.get('writers', [])) - written[table]):
            wrong.append(f'{table}: {file} does not write it any more')
    return wrong


def main():
    listed = json.loads((ROOT / LIST).read_text())
    if '--draft' in sys.argv:
        entries = {*listed['carries'], *listed['counts'], *(table for names in listed['plain'].values() for table in names)}
        for table, columns in sorted(tables(ROOT).items()):
            if table not in entries:
                print(table, sorted(writers(ROOT, [table])[table]), sorted(columns))
        return
    wrong = problems(ROOT, listed)
    if wrong:
        raise SystemExit('\n'.join(wrong))
    kinds = [entry['kernel'] for entry in listed['carries'].values()]
    print('PASS value tables:', ', '.join(f'{kinds.count(kind)} {kind}' for kind in sorted(PATHS)), 'the kernel;',
          len(listed['counts']), 'count or prepare a value;', sum(map(len, listed['plain'].values())), 'plain')


if __name__ == '__main__':
    main()
