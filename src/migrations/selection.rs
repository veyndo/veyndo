//! Compatibility with procurement-only partial deployments. Restore deferred DDL atomically
//! before recording the original checksums. New owner selections live in modules.rs.
#[cfg(test)]
use super::schema;
use super::store;
use sqlx::PgPool;
use std::{collections::BTreeMap, sync::LazyLock};
use veyndo_core::hash;

// These exact installations predate the general project installer. Preserve both the
// old ledger digests and the ordered DDL for completing an in-flight upgrade. The
// runtime never infers statement boundaries from historic SQL.
#[cfg(test)]
const TABLES: &[&str] = &[
    "b2b_approvals",
    "b2b_budget_allocations",
    "b2b_members",
    "b2b_lists",
    "b2b_quotes",
];

#[derive(serde::Deserialize)]
pub(super) struct Split {
    #[serde(skip)]
    pub version: String,
    pub shared: String,
    deferred: String,
}

const APPS: &str = "apps/0001-baseline";
pub(super) const PROCUREMENT: &str = "b2b/0001-baseline";
pub(super) const LEGACY: &str = "b2b/0001-baseline/without-procurement-v1";
#[cfg(test)]
const APP_GUARD: &str = "ALTER TABLE ONLY public.app_record_references ADD CONSTRAINT app_no_procurement CHECK (company_id IS NULL AND unit_id IS NULL);";
#[cfg(test)]
const RELEASE_GUARD: &str =
    "ALTER TABLE ONLY public.app_record_references DROP CONSTRAINT app_no_procurement;";

pub(super) type Parts = BTreeMap<&'static str, Split>;

fn parts(legacy: bool) -> Parts {
    let generation = if legacy { 1 } else { 2 };
    let mut parts = Parts::new();
    macro_rules! register {
        ($name:expr, $file:literal, $checksum:literal) => {{
            let mut item: Split =
                serde_json::from_str(include_str!(concat!("legacy/", $file, ".json")))
                    .expect("frozen installation");
            assert_eq!(
                hash(&format!("{}\0{}", item.shared, item.deferred)),
                $checksum,
                "Changed legacy installation"
            );
            item.version = format!("{}/without-procurement-v{generation}", $name);
            parts.insert($name, item);
        }};
    }
    if legacy {
        register!(
            PROCUREMENT,
            "b2b-v1",
            "3c064732b7f395d15ddf8d86e39c221ae3800baa2c0b4ece8c6f536991cd28b7"
        );
    }
    register!(
        "orders/0001-baseline",
        "orders",
        "4758bde3f5466304977d701a6faa21a42ac0f9c76e5a3796541f1b3c76e5ca5c"
    );
    register!(
        "checkout/0001-baseline",
        "checkout",
        "e88aa561c761f64c1b5faa484400eb4a5934deccfa0cb7cf16066a7f9e6eeb07"
    );
    register!(
        "customers/0001-baseline",
        "customers",
        "b2527d8e87b805b5f9c89dae914e5b8ebf843b3b5252602bdf17012ac1885895"
    );
    if !legacy {
        register!(
            PROCUREMENT,
            "b2b-v2",
            "6c87a54765c1e7c65ac9421ed202736f2dc5029f783ebfa1bfca488da5171e82"
        );
    }
    if !legacy {
        register!(
            APPS,
            "apps",
            "4ead3fce92e82fccd3f2fb248e2a549ab745e6aff5f2799203c286468b5e3d5d"
        );
    }
    parts
}

static V1: LazyLock<Parts> = LazyLock::new(|| parts(true));
pub(super) static CURRENT: LazyLock<Parts> = LazyLock::new(|| parts(false));

pub(super) async fn installed<'a>(db: impl sqlx::PgExecutor<'a>) -> &'static Parts {
    if store::applied_checksum(db, LEGACY)
        .await
        .expect("procurement installation")
        .is_some()
    {
        &V1
    } else {
        &CURRENT
    }
}

/// Restore withheld DDL in global order, including all cross-component foreign keys.
/// A failed installation leaves the previously usable profile and ledger intact.
pub(super) async fn complete(
    pool: &PgPool,
    parts: &'static Parts,
    missing: Vec<(&'static str, &'static str)>,
) {
    if missing.is_empty() {
        return;
    }
    let mut tx = pool.begin().await.expect("begin procurement installation");
    for (version, source) in missing {
        store::run_script(&mut tx, &parts[version].deferred)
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
