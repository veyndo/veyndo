#!/usr/bin/env python3
"""The check of economic time refuses a direct clock call wherever one could hide: Rust, SQL in Rust, a SQL file, a column default, a database function."""
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from economic_time import CLOCK, problems  # noqa: E402

SCHEMA = """CREATE FUNCTION public.stamp() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 -- now() in words does not count
 NEW.at := %s;
 RETURN NEW;
END $$;

CREATE TABLE public.holds (
    tenant text NOT NULL,
    created_at timestamp with time zone DEFAULT %s NOT NULL,
    ends_at timestamp with time zone DEFAULT (%s + '24:00:00'::interval) NOT NULL
);

CREATE TABLE public.notes (
    written_at timestamp with time zone DEFAULT now() NOT NULL
);
"""
ONE = 'public.economic_now()'
GOOD = """//! Holds of a shop.
// Utc::now() in words does not count.
async fn held() { query("SELECT id FROM holds WHERE ends_at > (SELECT economic_now())"); economic_time::now(db, tenant).await }
#[cfg(test)]
mod tests { fn day() { Utc::now() } }
"""

for direct in ('now()', 'NOW()', 'pg_catalog.now()', 'clock_timestamp()', 'current_date', 'CURRENT_TIMESTAMP', 'chrono::Utc::now()',
               'SystemTime::now()', "'today'::date"):
    assert CLOCK.search(direct), direct
for fine in ('economic_now()', 'public.economic_now()', 'economic_time::now(db, tenant)', 'Instant::now()', 'known()', 'current_dates'):
    assert not CLOCK.search(fine), fine

with tempfile.TemporaryDirectory() as folder:
    root = Path(folder)
    for place in ('fixtures/schema', 'components/inventory/src/store/lists'):
        (root / place).mkdir(parents=True)
    (root / 'value-tables.json').write_text(json.dumps({'carries': {'holds': {}}}))
    source = root / 'components/inventory/src/store/holds.rs'
    listed = root / 'components/inventory/src/store/lists/open.sql'

    def state(rust=GOOD, sql='-- now()\nSELECT economic_now()\n', schema=(ONE, ONE, ONE)):
        source.write_text(rust)
        listed.write_text(sql)
        (root / 'fixtures/schema/reference.sql').write_text(SCHEMA % schema)

    def refused(words, **lists):
        found = problems(root, **{'real': {}, 'columns': {}, 'known': {}, **lists})
        assert len(found) == 1 and words in found[0], (words, found)

    state()
    assert problems(root, {}, {}, {}) == []
    state(rust=GOOD.replace('economic_now()', 'now()'))
    refused('holds.rs asks the system clock 1 times and 0 are listed')
    assert problems(root, {'components/inventory/src/store/holds.rs': (1, 'a lease')}, {}, {}) == []
    refused('correct the list', real={'components/inventory/src/store/holds.rs': (2, 'a lease')})
    state(rust=GOOD.replace('economic_time::now(db, tenant).await', 'chrono::Utc::now()'))
    refused('holds.rs asks the system clock 1 times')
    state(sql='SELECT current_date')
    refused('open.sql asks the system clock 1 times')
    state(schema=(ONE, 'now()', ONE))
    refused('holds.created_at defaults to the system clock')
    state(schema=(ONE, ONE, 'now()'))
    refused('holds.ends_at defaults to the system clock')
    state(schema=('clock_timestamp()', ONE, ONE))
    refused('function stamp reads the system clock')
    state()
    refused('holds does not read the system clock any more', columns={'holds': 'a lease'})
print('PASS economic time refuses a direct clock call in Rust, SQL, a default and a function, and an entry nobody needs')
