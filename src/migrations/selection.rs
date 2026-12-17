//! Separate optional DDL from immutable baseline files. A reduced installation gets its own
//! ledger entries. Only completing the missing statements earns the original checksums.
use super::{schema, store};
use sqlx::PgPool;
use std::{collections::BTreeMap, sync::LazyLock};
use veyndo_core::hash;

// Only these reviewed snapshots have whole statements separated by blank lines at each
// extraction site. Never apply this partition to new migrations or arbitrary SQL.
const SNAPSHOTS: &[(&str, &str)] = &[
    (
        "b2b/0001-baseline",
        "49f76cbb456f844b8b219d95d3a14f4c8d4cbe5b5a06f39d9a58467ec15e58fb",
    ),
    (
        "customers/0001-baseline",
        "4223bca9299cbb90099550bbe723648a678b48f822445d381bb915b6d9c02a03",
    ),
    (
        "orders/0001-baseline",
        "f0f013b9af34583ec9af7117bd9b6e60881a736037a9733dea6df9654fa0830a",
    ),
    (
        "checkout/0001-baseline",
        "2e379d1de9434ddcf03ec89a43a0b45ce8e0f5e59fc7a14fa1ffb32a4591ff16",
    ),
];

const TABLES: &[&str] = &[
    "b2b_approvals",
    "b2b_budget_allocations",
    "b2b_members",
    "b2b_lists",
    "b2b_quotes",
];

pub(super) struct Split {
    pub version: String,
    pub shared: String,
    deferred: String,
}

fn split(version: &str, source: &str, checksum: &str) -> Split {
    assert_eq!(hash(source), checksum, "Unreviewed baseline {version}");
    let mut shared = String::new();
    let mut deferred = String::new();
    for block in source.split_inclusive("\n\n") {
        let optional = TABLES
            .iter()
            .any(|name| block.contains(&format!("public.{name}")));
        if optional {
            assert!(block.trim_end().ends_with(';') && block.matches(';').count() == 1);
            deferred.push_str(block);
        } else {
            shared.push_str(block);
        }
    }
    assert!(!deferred.is_empty() && !shared.is_empty());
    Split {
        version: format!("{version}/without-procurement-v1"),
        shared,
        deferred,
    }
}

pub(super) static PARTS: LazyLock<BTreeMap<&str, Split>> = LazyLock::new(|| {
    SNAPSHOTS
        .iter()
        .map(|&(version, checksum)| {
            let source = schema::MIGRATIONS
                .iter()
                .find(|m| m.0 == version)
                .unwrap()
                .1;
            (version, split(version, source, checksum))
        })
        .collect()
});

/// Restore withheld DDL in global order, including all cross-component foreign keys.
/// A failed installation leaves the previously usable profile and ledger intact.
pub(super) async fn complete(pool: &PgPool, missing: Vec<(&'static str, &'static str)>) {
    if missing.is_empty() {
        return;
    }
    let mut tx = pool.begin().await.expect("begin procurement installation");
    for (version, source) in missing {
        store::run_script(&mut tx, &PARTS[version].deferred)
            .await
            .unwrap_or_else(|e| panic!("Completing {version}: {}", e.1));
        store::record(&mut tx, version, &hash(source))
            .await
            .expect("record complete baseline");
    }
    tx.commit().await.expect("commit procurement installation");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projections_retain_every_statement_and_only_defer_procurement() {
        for &(name, source) in schema::MIGRATIONS {
            let Some(part) = PARTS.get(name) else {
                continue;
            };
            let mut merged = part
                .shared
                .split_inclusive("\n\n")
                .chain(part.deferred.split_inclusive("\n\n"))
                .collect::<Vec<_>>();
            let mut original = source.split_inclusive("\n\n").collect::<Vec<_>>();
            merged.sort();
            original.sort();
            assert_eq!(merged, original);
            for table in TABLES {
                assert!(!part.shared.contains(table));
            }
        }
        let b2b = &PARTS["b2b/0001-baseline"];
        assert_eq!(b2b.deferred.matches("CREATE TABLE ").count(), TABLES.len());
        assert_eq!(b2b.shared.matches("CREATE TABLE ").count(), 3);
        for table in TABLES {
            assert!(b2b.deferred.contains(&format!(
                "ALTER TABLE public.{table} ENABLE ROW LEVEL SECURITY"
            )));
            assert!(b2b.deferred.contains(&format!(
                "ALTER TABLE ONLY public.{table} FORCE ROW LEVEL SECURITY"
            )));
        }
    }
}
