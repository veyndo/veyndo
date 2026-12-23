#!/usr/bin/env python3
"""The list of tables of value refuses what it does not know: a new table, a hidden amount, an unknown writer, a missing kernel path."""
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from value_tables import problems, tables  # noqa: E402

SCHEMA = """-- CREATE TABLE public.comment (amount_minor bigint);
CREATE TABLE public.vouchers (
    tenant text NOT NULL,
    left_minor numeric(20,2) DEFAULT 0 NOT NULL,
    CONSTRAINT vouchers_check CHECK ((left_minor >= 0))
);
CREATE TABLE IF NOT EXISTS public.notes (tenant text, words text);
CREATE TABLE public.gone (tenant text);
ALTER TABLE public.notes ADD COLUMN seen boolean, ADD COLUMN page integer;
DROP TABLE public.gone;
"""
WRITER = 'fn spend() { query("UPDATE vouchers SET left_minor=0"); }\n'
GOOD = {
    'carries': {'vouchers': {'holds': 'money', 'kernel': 'with', 'path': 'components/shop/src/spend.rs::spend',
                             'writers': ['components/shop/src/spend.rs']}},
    'counts': {}, 'plain': {'shop': ['notes']},
}


def refused(root, words, **changes):
    found = problems(root, {**GOOD, **changes})
    assert any(words in line for line in found), (words, found)


with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    migrations = root / 'components/shop/migrations'
    migrations.mkdir(parents=True)
    (migrations / '0001-baseline.sql').write_text(SCHEMA)
    source = root / 'components/shop/src'
    source.mkdir()
    (source / 'spend.rs').write_text(WRITER)
    assert tables(root) == {'vouchers': {'tenant', 'left_minor'}, 'notes': {'tenant', 'words', 'seen', 'page'}}
    assert problems(root, GOOD) == []
    refused(root, 'notes has no entry', plain={})
    refused(root, 'vouchers is listed as plain but has left_minor', carries={}, plain={'shop': ['notes', 'vouchers']})
    refused(root, 'vouchers is listed twice', counts={'vouchers': 'only shows what is left'})
    refused(root, 'say why it only shows', carries={}, counts={'vouchers': 'a cache'})
    refused(root, 'no migration creates it', plain={'shop': ['notes', 'other']})
    entry = GOOD['carries']['vouchers']
    refused(root, 'path names no function', carries={'vouchers': {**entry, 'path': 'components/shop/src/spend.rs::kernel'}})
    refused(root, 'the note says what is missing', carries={'vouchers': {**entry, 'kernel': 'without'}})
    refused(root, 'its own authority', carries={'vouchers': {**entry, 'kernel': 'kernel'}})
    refused(root, 'does not write it any more', carries={'vouchers': {**entry, 'writers': [*entry['writers'], 'src/old.rs']}})
    (source / 'second.rs').write_text(WRITER)
    refused(root, 'second.rs writes vouchers and is not listed')
    (source / 'second.rs').unlink()
    (migrations / '0033-credit.sql').write_text('CREATE TABLE public.credit (tenant text, balance_minor bigint);\n')
    refused(root, 'credit has no entry')
    for spelled in ('CREATE UNLOGGED TABLE public.credit (tenant text);', 'CREATE TABLE "public"."credit" (tenant text);'):
        (migrations / '0033-credit.sql').write_text(spelled + '\n')
        refused(root, 'credit has no entry')
    # What a migration writes in a way of its own is found in the schema PostgreSQL writes out.
    (migrations / '0033-credit.sql').write_text('CREATE TABLE public.credit AS SELECT 1 AS x;\nALTER TABLE public.notes ADD fee numeric;\n')
    assert problems(root, GOOD) == []
    (root / 'fixtures/schema').mkdir(parents=True)
    (root / 'fixtures/schema/reference.sql').write_text(
        'CREATE TABLE public.commerce_migrations (\n    version text\n);\n\nCREATE TABLE public.credit (\n    x integer\n);\n\n'
        'CREATE TABLE public.notes (\n    tenant text,\n    fee numeric\n);\n')
    refused(root, 'credit has no entry')
    refused(root, 'notes is listed as plain but has fee')
    assert not any('commerce_migrations' in line for line in problems(root, GOOD))
print('PASS value tables: a new table, a hidden amount, an unknown writer and a missing kernel path are refused')
