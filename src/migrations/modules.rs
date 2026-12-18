//! Independent owner installations and guarded activation of relationships on a fresh project.
//! Historic installations keep their original ledger. A project can add a provider later without
//! replaying unrelated migrations, or narrow its process without deleting existing data.
use super::{schema, store};
use crate::project::process_includes;
use serde::Deserialize;
use sqlx::PgPool;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use veyndo_core::hash;
use veyndo_runtime::scoped_pool::ScopedPool;

const PROFILE: &str = "project-installation-v1";
const PROFILE_SOURCE: &str = "owner-baselines-and-guarded-bindings-v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    owner: String,
    bindings: BTreeMap<String, String>,
}

static SNAPSHOTS: LazyLock<BTreeMap<&str, Snapshot>> = LazyLock::new(|| {
    macro_rules! snapshot {
        ($name:literal,$version:literal) => {
            (
                concat!($name, "/", $version),
                serde_json::from_str(include_str!(concat!(
                    "install/", $name, "-", $version, ".json"
                )))
                .expect("invalid installer snapshot"),
            )
        };
    }
    BTreeMap::from([
        snapshot!("identity", "0001-baseline"),
        snapshot!("catalog", "0001-baseline"),
        snapshot!("inventory", "0001-baseline"),
        snapshot!("shop", "0001-baseline"),
        snapshot!("b2b", "0001-baseline"),
        snapshot!("marketing", "0001-baseline"),
        snapshot!("customers", "0001-baseline"),
        snapshot!("orders", "0001-baseline"),
        snapshot!("payments", "0001-baseline"),
        snapshot!("payments", "0004-merchant-payments"),
        snapshot!("checkout", "0001-baseline"),
        snapshot!("intelligence", "0001-baseline"),
        snapshot!("apps", "0001-baseline"),
        snapshot!("studio", "0001-baseline"),
    ])
});

fn owner(version: &str) -> &str {
    version.split_once('/').expect("migration owner").0
}

fn selected() -> BTreeSet<&'static str> {
    schema::MIGRATIONS
        .iter()
        .map(|(version, _)| owner(version))
        .filter(|name| process_includes(name))
        .collect()
}

fn key(version: &str) -> String {
    if SNAPSHOTS.contains_key(version) {
        format!("{PROFILE}/{version}")
    } else {
        version.to_string()
    }
}

fn installation(profile: &BTreeSet<&str>) -> Vec<(String, &'static str)> {
    let mut scripts = Vec::new();
    let mut bindings = Vec::new();
    for &(version, source) in schema::MIGRATIONS {
        if !profile.contains(owner(version)) {
            continue;
        }
        // The trigger function belongs to intelligence/0007, its target to catalog.
        if version == "catalog/0010-product-embedding-intake" && !profile.contains("intelligence") {
            continue;
        }
        let name = key(version);
        if let Some(snapshot) = SNAPSHOTS.get(version) {
            scripts.push((name.clone(), snapshot.owner.as_str()));
            for (provider, binding) in &snapshot.bindings {
                if profile.contains(provider.as_str()) {
                    bindings.push((format!("{name}/{provider}"), binding.as_str()));
                }
            }
        } else {
            scripts.push((name, source));
        }
    }
    // Both sides must exist before a foreign key replaces its temporary check. The original
    // product trigger is superseded by catalog/0010, so activate bindings before that step.
    let index = scripts
        .iter()
        .position(|(version, _)| version == "catalog/0010-product-embedding-intake")
        .unwrap_or(scripts.len());
    scripts.splice(index..index, bindings);
    scripts
}

/// Outbox bits must reflect the *physical* installation when the event is written.
/// A reduced process serving a larger database may not acknowledge another worker's
/// obligations. Expansion only changes the default for new events, never old rows.
fn outbox(profile: &BTreeSet<&str>) -> (String, &'static str) {
    static DEFAULTS: LazyLock<[String; 8]> = LazyLock::new(|| {
        serde_json::from_str(include_str!("install/core-outbox.json")).expect("outbox defaults")
    });
    let mut mask = 0;
    for (index, subscriber) in veyndo_core::store::outbox::SUBSCRIBERS
        .into_iter()
        .enumerate()
    {
        let module = crate::workers::subscriber_owner(subscriber);
        if !profile.contains(module) {
            mask |= 1 << index;
        }
    }
    (format!("{PROFILE}/outbox/{mask}"), DEFAULTS[mask].as_str())
}

fn verified(recorded: Option<String>, version: &str, source: &str) -> bool {
    if let Some(checksum) = recorded {
        assert_eq!(
            checksum,
            hash(source),
            "Changed installed migration {version}"
        );
        true
    } else {
        false
    }
}

pub(super) async fn apply(pool: &PgPool) -> bool {
    let marker = store::applied_checksum(pool, PROFILE)
        .await
        .expect("installation status");
    if !verified(marker, PROFILE, PROFILE_SOURCE) {
        // Existing full or procurement-only histories use the original release path.
        if schema::MIGRATIONS
            .iter()
            .all(|(version, _)| owner(version) == "b2b" || process_includes(owner(version)))
            || store::applied_checksum(pool, "core/0000-foundation")
                .await
                .expect("foundation status")
                .is_some()
        {
            return false;
        }
        let mut tx = pool.begin().await.expect("begin installation");
        store::record(&mut tx, PROFILE, &hash(PROFILE_SOURCE))
            .await
            .expect("record installation");
        tx.commit().await.expect("commit installation");
    }
    let mut profile = selected();
    for &(version, _) in schema::MIGRATIONS {
        if version.ends_with("/0001-baseline")
            && store::applied_checksum(pool, &key(version))
                .await
                .expect("provider status")
                .is_some()
        {
            profile.insert(owner(version));
        }
    }
    let mut pending = Vec::new();
    let mut gaps = BTreeMap::new();
    for (name, source) in installation(&profile).into_iter().chain([outbox(&profile)]) {
        let recorded = store::applied_checksum(pool, &name)
            .await
            .expect("project migration status");
        let version = name.strip_prefix(&format!("{PROFILE}/")).unwrap_or(&name);
        // Bindings and the embedding intake are independently activated. Each owner's
        // main migration history must remain contiguous, even after profile expansion.
        let ordered = !version.ends_with("0010-product-embedding-intake")
            && version.matches('/').count() == 1;
        if !verified(recorded, &name, source) {
            if ordered {
                gaps.insert(owner(version).to_owned(), name.clone());
            }
            pending.push((name, source));
        } else if ordered && let Some(gap) = gaps.get(owner(version)) {
            panic!("Migration {gap} sorts before the applied {name}");
        }
    }
    for (name, source) in pending {
        super::run_migration(pool, &name, source).await;
    }
    true
}

pub(super) async fn ready(db: &ScopedPool) -> bool {
    if !verified(
        store::applied_checksum(db, PROFILE)
            .await
            .expect("installation status"),
        PROFILE,
        PROFILE_SOURCE,
    ) {
        return false;
    }
    let mut profile = selected();
    // An older replica can serve against a larger schema, but a newly activated
    // subscriber may not start until the corresponding write default is live.
    for &(version, _) in schema::MIGRATIONS {
        if version.ends_with("/0001-baseline")
            && store::applied_checksum(db, &key(version))
                .await
                .expect("installed provider status")
                .is_some()
        {
            profile.insert(owner(version));
        }
    }
    for (name, source) in installation(&selected())
        .into_iter()
        .chain([outbox(&profile)])
    {
        assert!(
            verified(
                store::applied_checksum(db, &name)
                    .await
                    .expect("installation status"),
                &name,
                source
            ),
            "Schema not ready: {name}; run BOOTSTRAP_MODE=migrate"
        );
    }
    true
}

/// Do not treat a disabled provider as empty on a database with historical obligations.
pub(super) async fn absent(
    conn: &mut sqlx::PgConnection,
    version: &str,
) -> veyndo_core::Result<bool> {
    if !verified(
        store::applied_checksum(&mut *conn, PROFILE).await?,
        PROFILE,
        PROFILE_SOURCE,
    ) {
        return Ok(false);
    }
    Ok(store::applied_checksum(conn, &key(version))
        .await?
        .is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outbox_only_waits_for_selected_subscribers() {
        for mask in 0..8 {
            let mut owners = BTreeSet::from(["core"]);
            for (index, name) in ["intelligence", "apps", "marketing"]
                .into_iter()
                .enumerate()
            {
                if mask & (1 << index) == 0 {
                    owners.insert(name);
                }
            }
            assert!(outbox(&owners).1.ends_with(&format!("DEFAULT {mask};")));
        }
    }
    #[test]
    fn module_not_installed_no_schema_or_worker() {
        let profile = BTreeSet::from(["core", "identity", "shop", "pricing", "orders", "checkout"]);
        let scripts = installation(&profile);
        let sql = scripts
            .iter()
            .map(|(_, source)| *source)
            .collect::<String>();
        assert!(sql.contains("CREATE TABLE public.sales_channels"));
        assert!(sql.contains("CREATE TABLE public.carts"));
        assert!(sql.contains("ADD CONSTRAINT carts_sales_channel_tenant_fk"));
        for table in [
            "customers",
            "commerce_promotions",
            "products",
            "payment_attempts",
            "embedding_jobs",
            "app_packages",
        ] {
            assert!(
                !sql.contains(&format!("CREATE TABLE public.{table} (")),
                "{table}"
            );
        }
        assert!(!sql.contains("CREATE TRIGGER history_before"));
        assert!(!sql.contains("DROP CONSTRAINT off_integration_app_scope"));
    }

    #[test]
    fn full_activation_replaces_every_guard_after_both_owners_exist() {
        let all = schema::MIGRATIONS
            .iter()
            .map(|(name, _)| owner(name))
            .collect();
        let scripts = installation(&all);
        let sql = scripts
            .iter()
            .map(|(_, source)| *source)
            .collect::<String>();
        let guards = sql.matches("ADD CONSTRAINT off_").count();
        assert!(guards > 20);
        assert_eq!(guards, sql.matches("DROP CONSTRAINT off_").count());
        assert_eq!(
            SNAPSHOTS.len(),
            scripts
                .iter()
                .filter(|(k, _)| k.starts_with(PROFILE) && k.matches('/').count() == 2)
                .count()
        );
    }
}
