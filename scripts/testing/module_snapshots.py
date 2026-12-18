#!/usr/bin/env python3
"""Verify frozen installer snapshots using PostgreSQL's AST (developer tool, pglast 8.9).

The original files and their ledger entries are immutable. Reconstruct only the historic
cross-component baseline and the two inline customer FKs from payments/0004. Future
migrations run verbatim. Each relationship is installed by the referencing owner after
both providers exist, with a CHECK rejecting dangling references until then.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re

import pglast
from pglast import ast, enums
from pglast.stream import RawStream

ROOT = Path(__file__).resolve().parents[2]
TARGET = ROOT / 'src/migrations/install'
BASELINES = ('identity', 'catalog', 'inventory', 'shop', 'b2b', 'marketing', 'customers',
             'orders', 'payments', 'checkout', 'intelligence', 'apps', 'studio')


def build():
    rows = json.loads((ROOT / 'components.json').read_text())['components']
    tables = {t: name for name, row in rows.items() for t in row['tables']}
    tables.update(sales_channels='shop', channel_previews='shop')
    files = defaultdict(list)
    edges = defaultdict(list)
    guards = defaultdict(list)

    def foreign_key(version, table, constraint, ddl):
        owner = tables[table]
        provider = tables[constraint.pktable.relname]
        if owner == 'core':
            assert table == 'shop_environments' and provider == 'identity'
            files['identity/0001-baseline'].append(ddl)
            return True
        if owner == provider or provider == 'core':
            if not version.startswith(owner + '/'):
                files[owner + '/0001-baseline'].append(ddl)
                return True
            return False
        key = constraint.conname
        columns = [c.sval for c in constraint.fk_attrs]
        assert all(re.fullmatch('[a-z_]+', c) for c in columns)
        assert re.fullmatch('[a-z_0-9]+', key) and len(key) < 60
        # MATCH SIMPLE admits an optional relation if any column of its FK is NULL.
        predicate = ' OR '.join(f'{name} IS NULL' for name in columns)
        version = owner + '/' + version.split('/')[1]
        guards[version].append(f'ALTER TABLE ONLY public.{table} ADD CONSTRAINT off_{key} CHECK ({predicate})')
        edges[version, provider].extend([ddl, f'ALTER TABLE ONLY public.{table} DROP CONSTRAINT off_{key}'])
        return True

    for version in [f'{o}/0001-baseline' for o in BASELINES] + ['payments/0004-merchant-payments']:
        owner, stem = version.split('/')
        source = (ROOT / 'components' / owner / 'migrations' / f'{stem}.sql').read_text()
        # libpg_query parses complete statements, including function bodies and quoted strings.
        for statement, raw in zip(pglast.parse_sql(source), pglast.split(source), strict=True):
            node = statement.stmt
            if isinstance(node, ast.AlterTableStmt) and len(node.cmds) == 1:
                con = node.cmds[0].def_
                if isinstance(con, ast.Constraint) and con.contype == enums.ConstrType.CONSTR_FOREIGN:
                    if foreign_key(version, node.relation.relname, con, raw):
                        continue
            if isinstance(node, ast.CreateStmt) and stem.startswith('0004'):
                keep = []
                for item in node.tableElts:
                    if isinstance(item, ast.Constraint) and item.contype == enums.ConstrType.CONSTR_FOREIGN:
                        table = node.relation.relname
                        if foreign_key(version, table, item, f'ALTER TABLE ONLY public.{table} ADD {RawStream()(item)}'):
                            continue
                    keep.append(item)
                if len(keep) != len(node.tableElts):
                    node.tableElts = tuple(keep)
                    raw = RawStream()(node)
            if owner == 'marketing' and re.search(r'public\.(sales_channels|channel_previews)\b', raw):
                destination = 'shop/0001-baseline'
            else:
                destination = version
            if isinstance(node, ast.CreateTrigStmt):
                if node.funcname[-1].sval == 'capture_entity_history':
                    edges[destination, 'studio'].append(raw)
                    continue
                if node.trigname in ('cognitive_product_intake', 'knowledge_product_words_changed'):
                    edges[destination, 'intelligence'].append(raw)
                    continue
            files[destination].append(raw)

    # The core tenant trigger can run before identity is installed. Serialize
    # expansion with tenant creation and seed only the newly installed table.
    files['identity/0001-baseline'].extend([
        'LOCK TABLE public.tenants IN SHARE ROW EXCLUSIVE MODE',
        'SELECT public.seed_workspace_roles(id) FROM public.tenants ORDER BY id',
    ])

    def script(statements):
        return ';\n\n'.join(statements) + ';\n'

    snapshots = {}
    for version, statements in files.items():
        snapshots[version] = {'owner': script(statements + guards[version]),
                              'bindings': {dep: script(values) for (key, dep), values in sorted(edges.items())
                                           if key == version}}
    assert not set(guards) - files.keys(), set(guards) - files.keys()
    assert not {k for k, _ in edges} - files.keys()
    return snapshots


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--write', action='store_true')
    args = parser.parse_args()
    TARGET.mkdir(exist_ok=True)
    for version, snapshot in build().items():
        file = TARGET / (version.replace('/', '-') + '.json')
        text = json.dumps(snapshot, ensure_ascii=False, indent=2) + '\n'
        if args.write:
            file.write_text(text)
        assert text == file.read_text(), f'Unexpected installer snapshot: {file}'


if __name__ == '__main__':
    main()
