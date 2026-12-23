//! Separate optional DDL from immutable baseline files. A reduced installation gets its own
//! ledger entries. Only completing the missing statements earns the original checksums.
//! Later migrations of the component are whole files: they wait until their tables are there.
use super::locks::{Job, Standing, Stopped};
use super::{schema, store};
use std::{collections::BTreeMap, sync::LazyLock};
use veyndo_core::{Result, hash};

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

const APPS: &str = "apps/0001-baseline";
pub(super) const PROCUREMENT: &str = "b2b/0001-baseline";
pub(super) const LEGACY: &str = "b2b/0001-baseline/without-procurement-v1";
const APP_GUARD: &str = "ALTER TABLE ONLY public.app_record_references ADD CONSTRAINT app_no_procurement CHECK (company_id IS NULL AND unit_id IS NULL);";
const RELEASE_GUARD: &str =
    "ALTER TABLE ONLY public.app_record_references DROP CONSTRAINT app_no_procurement;";

/// Whether a migration waits as long as the tables of company buying are held back: every one its component made after
/// the baseline. A migration of another component must not name a held-back table, because it is applied without them.
pub(super) fn waits(version: &str) -> bool {
    version != PROCUREMENT && version.starts_with("b2b/")
}

pub(super) type Parts = BTreeMap<&'static str, Split>;

fn split(version: &str, source: &str, checksum: &str, legacy: bool) -> Split {
    assert_eq!(hash(source), checksum, "Unreviewed baseline {version}");
    let mut shared = String::new();
    let mut deferred = String::new();
    for block in source.split_inclusive("\n\n") {
        let optional = if legacy {
            TABLES
                .iter()
                .any(|name| block.contains(&format!("public.{name}")))
        } else {
            block.contains("public.b2b_")
        };
        if optional {
            assert!(block.trim_end().ends_with(';') && block.matches(';').count() == 1);
            deferred.push_str(block);
        } else {
            shared.push_str(block);
        }
    }
    assert!(!deferred.is_empty() && !shared.is_empty());
    if version == APPS {
        // App records still support every other reference type. Until the two
        // foreign keys can be installed the database must reject these values.
        shared.push_str(APP_GUARD);
        deferred.push_str(RELEASE_GUARD);
    }
    let generation = if legacy { 1 } else { 2 };
    Split {
        version: format!("{version}/without-procurement-v{generation}"),
        shared,
        deferred,
    }
}

fn parts(legacy: bool) -> Parts {
    let mut sources = SNAPSHOTS.to_vec();
    if !legacy {
        sources.push((
            APPS,
            "541710e2a49ce3b34cf3d6b05ae94d19f50a53400030c633b4bcf7a432545496",
        ));
    }
    sources
        .into_iter()
        .map(|(version, checksum)| {
            let source = schema::MIGRATIONS
                .iter()
                .find(|m| m.0 == version)
                .unwrap()
                .1;
            (version, split(version, source, checksum, legacy))
        })
        .collect()
}

static V1: LazyLock<Parts> = LazyLock::new(|| parts(true));
pub(super) static CURRENT: LazyLock<Parts> = LazyLock::new(|| parts(false));

pub(super) async fn installed<'a>(db: impl sqlx::PgExecutor<'a>) -> Result<&'static Parts> {
    Ok(if store::applied_checksum(db, LEGACY).await?.is_some() {
        &V1
    } else {
        &CURRENT
    })
}

/// Restore withheld DDL in global order, including all cross-component foreign keys.
/// A failed installation leaves the previously usable profile and ledger intact.
pub(super) async fn complete(
    job: &mut Job,
    parts: &'static Parts,
    missing: &[(&'static str, &'static str)],
) -> std::result::Result<(), Stopped> {
    if missing.is_empty() {
        return Ok(());
    }
    job.run(
        "The tables of procurement",
        Standing::InTheWay,
        async |db| {
            let mut tx = db.begin().await?;
            for (version, source) in missing {
                store::run_script(&mut tx, &parts[version].deferred).await?;
                store::record(&mut tx, version, &hash(source)).await?;
            }
            Ok(tx.commit().await?)
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_migration_that_names_a_held_back_table_waits_with_it() {
        let first = schema::MIGRATIONS
            .iter()
            .position(|(version, _)| {
                !version.ends_with("-baseline") && !version.starts_with("core/0000")
            })
            .unwrap();
        for (version, source) in &schema::MIGRATIONS[first..] {
            let named = source
                .lines()
                .any(|line| !line.trim_start().starts_with("--") && line.contains("b2b_"));
            assert_eq!(named, waits(version), "{version}");
        }
    }

    #[test]
    fn projections_retain_every_statement_and_only_defer_procurement() {
        for parts in [&*V1, &*CURRENT] {
            for &(name, source) in schema::MIGRATIONS {
                let Some(part) = parts.get(name) else {
                    continue;
                };
                let (shared, deferred) = if name == APPS {
                    (
                        part.shared.strip_suffix(APP_GUARD).unwrap(),
                        part.deferred.strip_suffix(RELEASE_GUARD).unwrap(),
                    )
                } else {
                    (part.shared.as_str(), part.deferred.as_str())
                };
                let mut merged = shared
                    .split_inclusive("\n\n")
                    .chain(deferred.split_inclusive("\n\n"))
                    .collect::<Vec<_>>();
                let mut original = source.split_inclusive("\n\n").collect::<Vec<_>>();
                merged.sort();
                original.sort();
                assert_eq!(merged, original);
                for table in TABLES {
                    assert!(!shared.contains(table));
                }
            }
        }
        assert_eq!(V1[PROCUREMENT].shared.matches("CREATE TABLE ").count(), 3);
        assert_eq!(V1[PROCUREMENT].version, LEGACY);
        let b2b = &CURRENT[PROCUREMENT];
        assert!(!b2b.shared.contains("CREATE TABLE"));
        assert_eq!(b2b.deferred.matches("CREATE TABLE ").count(), 8);
        assert_eq!(CURRENT[APPS].deferred.matches("FOREIGN KEY").count(), 2);
        for table in TABLES
            .iter()
            .chain(["b2b_units", "b2b_companies", "b2b_catalog"].iter())
        {
            assert!(b2b.deferred.contains(&format!(
                "ALTER TABLE public.{table} ENABLE ROW LEVEL SECURITY"
            )));
            assert!(b2b.deferred.contains(&format!(
                "ALTER TABLE ONLY public.{table} FORCE ROW LEVEL SECURITY"
            )));
        }
    }
}
