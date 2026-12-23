#!/usr/bin/env python3
"""What becomes of every table when a shop moves to another installation.

`move-tables.json` names every table of every migration once: `moves` lists the ones whose rows leave with the shop,
`stays` the ones that belong to this installation (queues, sessions, caches, secrets) with the reason, `global` the ones
that belong to no shop. The server reads the same file: it fences the moving tables and refuses to start a move while a
table of its database has no class. This check also holds that the server can see every row of a moving table, and that a
worker that picks work across shops leaves out a shop on the move. `--draft` prints the tables without a class."""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from value_tables import LEDGER, REFERENCE, tables  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
LIST = 'move-tables.json'
OPTIONS = {'why', 'numbers', 'origin', 'here', 'after', 'first', 'last', 'counted', 'through', 'rebuilt'}
POLICY = re.compile(r'(?is)CREATE POLICY (\w+) ON (?:ONLY )?public\.(\w+)\s+(.*?);\n')
# Text of a statement in Rust: raw and ordinary strings, past comments and characters.
STRING = re.compile(r'''//[^\n]*|'(?:\\.|[^'\\])'|r(#*)"(.*?)"\1|"((?:\\.|[^"\\])*)"''', re.S)
# One shop, a list of admitted shops, or the parent row that was admitted before.
ADMITTED = re.compile(r"veyndo_shop_open\(|tenant\s*=\s*(?:ANY\()?\$\d|attempt_id\s*=\s*\$\d|id\s*=\s*ANY\(\$\d|\bstatus\s*=\s*'active'")
TARGET = re.compile(r'(?i)\b(?:FROM|UPDATE(?: ONLY)?|JOIN)\s+(?:public\.)?(\w+)')


def statements(root):
    """Every SQL text outside migrations and tests that claims rows other workers skip."""
    for folder in ('src', 'components', 'crates', 'extensions'):
        for path in sorted((root / folder).rglob('*')):
            if path.suffix not in ('.rs', '.sql') or {'target', 'migrations', 'tests', 'node_modules'} & set(path.relative_to(root).parts) \
                    or path.name.endswith(('_tests.rs', '_test.rs')):
                continue
            text = path.read_text()
            if 'SKIP LOCKED' not in text:
                continue
            found = [text] if path.suffix == '.sql' else [match.group(2) or match.group(3) or '' for match in STRING.finditer(text)]
            for sql in found:
                if 'SKIP LOCKED' in sql and 'SELECT' in sql:
                    yield str(path.relative_to(root)), re.sub(r'(?m)--.*$', '', sql)


def problems(root, listed):
    """What the list says and the sources do not, or the other way round."""
    wrong = []
    known = {**tables(root), LEDGER: {'version', 'checksum', 'applied_at'}}
    moves = listed['moves']
    entries = [*moves, *listed['stays'], *listed['global']]
    for table in sorted({name for name in entries if entries.count(name) > 1}):
        wrong.append(f'{table} has two classes')
    for table in sorted(set(known) - set(entries)):
        wrong.append(f'{table} has no class: say in {LIST} whether its rows move with a shop, stay here, or belong to no shop')
    for table in sorted(set(entries) - set(known)):
        wrong.append(f'{table} has a class but no migration creates it')
    for kind in ('stays', 'global'):
        for table, reason in listed[kind].items():
            if len(reason.split()) < 4:
                wrong.append(f'{table}: say why its rows do not move')
    reference = root / REFERENCE
    policies = POLICY.findall(reference.read_text()) if reference.is_file() else []
    for table, rule in moves.items():
        columns = known.get(table, set())
        if set(rule) - OPTIONS:
            wrong.append(f'{table}: unknown options {sorted(set(rule) - OPTIONS)}')
        if set(rule) - {'why'} and len(rule.get('why', '').split()) < 4:
            wrong.append(f'{table}: say why it does not simply arrive as it left')
        through = rule.get('through')
        if table != 'tenants' and 'tenant' not in columns and not through:
            wrong.append(f'{table} names no shop: say through which table its rows belong to one')
        if through and (through['column'] not in columns or through['key'] not in known.get(through['table'], set())
                        or through['table'] not in moves):
            wrong.append(f'{table}: "through" names no column of a table that moves')
        named = [*rule.get('numbers', {}), *rule.get('here', {}), *rule.get('first', {}), *([rule['counted']] if 'counted' in rule else []), *([rule['origin']] if 'origin' in rule else [])]
        for column in sorted(set(named) - columns):
            wrong.append(f'{table} has no column {column}')
        for other in [*rule.get('numbers', {}).values(), *rule.get('after', [])]:
            if other not in moves:
                wrong.append(f'{table} needs {other}, which does not move')
        for name, on, body in policies:
            if on == table and re.search(r'(?i)actor', body):
                wrong.append(f'{table}: the policy {name} hides rows of other people from the export')
    for file, sql in statements(root):
        names = {name.lower() for name in TARGET.findall(sql)} & set(moves)
        if names and not ADMITTED.search(sql):
            wrong.append(f'{file} picks work of any shop in {", ".join(sorted(names))}; ask veyndo_shop_open(tenant) so that a shop on the move is left out')
    return wrong


def main():
    listed = json.loads((ROOT / LIST).read_text())
    if '--draft' in sys.argv:
        for table, columns in sorted(tables(ROOT).items()):
            if not any(table in listed[kind] for kind in ('moves', 'stays', 'global')):
                print(table, sorted(columns))
        return
    wrong = problems(ROOT, listed)
    if wrong:
        raise SystemExit('\n'.join(wrong))
    print(f'PASS move tables: {len(listed["moves"])} leave with a shop, {len(listed["stays"])} stay, {len(listed["global"])} belong to no shop')


if __name__ == '__main__':
    main()
