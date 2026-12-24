//! Stored package contracts: written with the package on the installation transaction, immutable per published version, trusted only when they name the row's version, and compared with their successor before it takes over.
use crate::domain::package_contract::{self, Contract};
use crate::domain::package_swap::{self, Break, Change, Offer};
use crate::domain::port_wiring::{self, Installed};
use crate::ports::CommerceInstall;
use crate::store::packages;
use serde_json::Value;
use sqlx::PgConnection;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::store::environments::live_parent;
use veyndo_core::{Result, bad, conflict};

/// A stored contract, if it still describes the stored version.
fn current(contract: Option<Value>, version: &str) -> Option<Contract> {
    contract
        .and_then(|c| serde_json::from_value::<Contract>(c).ok())
        .filter(|c| c.version == version)
}
/// The contracts of every active package of a shop, by app ID.
pub async fn active<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    t: &str,
) -> Result<Vec<(String, Contract)>> {
    Ok(sqlx::query!(
        "SELECT id,version,contract FROM app_packages WHERE tenant=$1 AND active AND contract IS NOT NULL ORDER BY id",
        t
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .filter_map(|r| current(r.contract, &r.version).map(|c| (r.id, c)))
    .collect())
}
/// The current contracts of every installed package of a shop, active or not, by app ID.
pub async fn installed<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    t: &str,
) -> Result<Vec<(String, Contract)>> {
    Ok(sqlx::query!(
        "SELECT id,version,contract FROM app_packages WHERE tenant=$1 AND contract IS NOT NULL ORDER BY id",
        t
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .filter_map(|r| current(r.contract, &r.version).map(|c| (r.id, c)))
    .collect())
}
/// The current contract of one installed package.
pub async fn of_app<'e>(
    db: impl sqlx::Executor<'e, Database = sqlx::Postgres>,
    t: &str,
    app: &str,
) -> Result<Option<Contract>> {
    let row = sqlx::query!(
        "SELECT version,contract FROM app_packages WHERE tenant=$1 AND id=$2",
        t,
        app
    )
    .fetch_optional(db)
    .await?;
    Ok(row.and_then(|r| current(r.contract, &r.version)))
}
/// One published version of a package with its contract.
pub struct Version {
    pub version: String,
    pub digest: String,
    pub manifest: Value,
    pub contract: Option<Contract>,
    pub installed_at: String,
}
/// The published versions of a package, newest installation first.
pub async fn versions(conn: &mut PgConnection, t: &str, app: &str) -> Result<Vec<Version>> {
    Ok(sqlx::query!(
        r#"SELECT version,digest,manifest,contract,installed_at::text AS "installed_at!" FROM app_versions WHERE tenant=$1 AND app=$2 ORDER BY installed_at DESC, version DESC LIMIT 50"#,
        t,
        app
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| Version {
        contract: current(r.contract, &r.version),
        version: r.version,
        digest: r.digest,
        manifest: r.manifest,
        installed_at: r.installed_at,
    })
    .collect())
}
/// When the ports of an installed package are checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wiring {
    /// With the package.
    Now,
    /// By [`admit_together`], once every package that changes with it is written.
    Together,
}
/// Admits and stores the contract of the package the caller just installed, on the same transaction
/// and under its tenant installation lock: ports must stay wired for every active app, and a
/// published version keeps the contract it was first published with. `before` are the active
/// contracts from before the installation, unless the ports are checked later.
pub async fn install(
    tx: &mut PgConnection,
    t: &str,
    m: &Manifest,
    contract: Option<&Contract>,
    publishers: &Value,
    versions: bool,
    before: Option<&[(String, Contract)]>,
) -> Result<()> {
    // A package without a contract keeps the conservative tool defaults and declares no ports.
    if let Some(c) = contract {
        package_contract::validate(m, c, publishers)?;
    }
    if let Some(before) = before {
        let empty = Contract::default();
        port_wiring::admit(&m.id, contract.unwrap_or(&empty), &wired(before))?;
    }
    let value = contract.map(|c| serde_json::to_value(c).expect("Serializable contract"));
    if versions {
        let stored = sqlx::query_scalar!(
            "SELECT contract FROM app_versions WHERE tenant=$1 AND app=$2 AND version=$3",
            t,
            &m.id,
            &m.version
        )
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        if let Some(stored) = stored
            && Some(&stored) != value.as_ref()
        {
            return Err(conflict("Published app version is immutable"));
        }
        sqlx::query!(
            "UPDATE app_versions SET contract=$4 WHERE tenant=$1 AND app=$2 AND version=$3 AND contract IS NULL",
            t,
            &m.id,
            &m.version,
            value.clone() as Option<Value>
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!(
        "UPDATE app_packages SET contract=$3 WHERE tenant=$1 AND id=$2",
        t,
        &m.id,
        value as Option<Value>
    )
    .execute(&mut *tx)
    .await?;
    Ok(())
}
/// Refuses deactivating a package that another active app still consumes a port from, unless a
/// compatible provider takes over.
pub async fn admit_deactivation(
    tx: &mut PgConnection,
    commerce: &dyn CommerceInstall,
    t: &str,
    app: &str,
) -> Result<()> {
    let mut all = active(&mut *tx, t).await?;
    // A release switches the app off before it asks.
    if !all.iter().any(|(id, _)| id == app)
        && let Some(own) = of_app(&mut *tx, t, app).await?
    {
        all.push((app.to_owned(), own));
    }
    port_wiring::admit_removal(app, &wired(&all))?;
    package_swap::admit(&swap_breaks(tx, commerce, t, app, None).await?)
}
/// Refuses activating a package whose consumed ports no active app provides, or that would take a
/// port over with an incompatible interface.
pub async fn admit_activation(
    tx: &mut PgConnection,
    commerce: &dyn CommerceInstall,
    t: &str,
    m: &Manifest,
) -> Result<()> {
    let Some(contract) = of_app(&mut *tx, t, &m.id).await? else {
        return Ok(());
    };
    let all = active(&mut *tx, t).await?;
    port_wiring::admit(&m.id, &contract, &wired(&all))?;
    package_swap::admit(&swap_breaks(tx, commerce, t, &m.id, Some((m, Some(&contract)))).await?)
}
/// Refuses packages that changed together and leave a consumed port without a provider, naming the app it is about.
/// `before` are the contracts that were active until then.
pub async fn admit_together(
    tx: &mut PgConnection,
    t: &str,
    changed: &[&str],
    before: &[(String, Contract)],
) -> Result<()> {
    let after = active(&mut *tx, t).await?;
    let (before, after) = (wired(before), wired(&after));
    port_wiring::admit_together(changed, &before, &after)
}
fn wired(contracts: &[(String, Contract)]) -> Vec<Installed<'_>> {
    contracts
        .iter()
        .map(|(app, contract)| Installed { app, contract })
        .collect()
}
/// What callers lose when `next` becomes the active package of `app`, or when the app goes without
/// one. Reads the state before that change; the caller holds the tenant installation lock.
pub async fn swap_breaks(
    tx: &mut PgConnection,
    commerce: &dyn CommerceInstall,
    t: &str,
    app: &str,
    next: Option<(&Manifest, Option<&Contract>)>,
) -> Result<Vec<Break>> {
    // What the later version adds is no loss, so the earlier one is always the measure.
    let compare = |current: Offer<'_>, next: Offer<'_>, back: bool| -> Vec<Change> {
        if back {
            commerce.swap_changes(&next, &current)
        } else {
            commerce.swap_changes(&current, &next)
        }
    };
    let mut breaks = Vec::new();
    if let Some((manifest, contract)) = next {
        // A stage is built for its live shop: that shop's callers count, not the drafts in between.
        let live = live_parent(&mut *tx, t).await?;
        let home = live.as_deref().unwrap_or(t);
        if let Some(previous) = stored(tx, home, app).await?
            && previous.version != manifest.version
        {
            let own = of_app(&mut *tx, home, app).await?;
            breaks.extend(package_swap::between(
                (&previous.version, &manifest.version),
                None,
                |back| {
                    let current = Offer {
                        manifest: &previous,
                        contract: own.as_ref(),
                        port: None,
                    };
                    let next = Offer {
                        manifest,
                        contract,
                        port: None,
                    };
                    compare(current, next, back)
                },
            ));
        }
    }
    let before = active(&mut *tx, t).await?;
    let mut after: Vec<(String, Contract)> =
        before.iter().filter(|(id, _)| id != app).cloned().collect();
    if let Some((_, Some(contract))) = next {
        after.push((app.into(), contract.clone()));
    }
    let (was, is) = (wired(&before), wired(&after));
    for swap in port_wiring::rewired(app, &was, &is) {
        let ((old_app, old_port), (new_app, new_port)) = (swap.before, swap.after);
        let old = stored(tx, t, old_app).await?;
        let new = match next {
            Some((manifest, _)) if new_app == app => Some(manifest.clone()),
            _ => stored(tx, t, new_app).await?,
        };
        let (Some(old), Some(new)) = (old, new) else {
            return Err(conflict("A port provider is no longer installed"));
        };
        breaks.extend(package_swap::between(
            (&old_port.version, &new_port.version),
            Some(swap.consumer),
            |back| {
                let current = Offer {
                    manifest: &old,
                    contract: contract_of(&before, old_app),
                    port: Some(old_port),
                };
                let next = Offer {
                    manifest: &new,
                    contract: contract_of(&after, new_app),
                    port: Some(new_port),
                };
                compare(current, next, back)
            },
        ));
    }
    Ok(breaks)
}
fn contract_of<'a>(contracts: &'a [(String, Contract)], app: &str) -> Option<&'a Contract> {
    contracts.iter().find(|(id, _)| id == app).map(|(_, c)| c)
}
/// The stored manifest of a package, active or not.
async fn stored(tx: &mut PgConnection, t: &str, app: &str) -> Result<Option<Manifest>> {
    packages::manifest_value(tx, t, app)
        .await?
        .map(serde_json::from_value)
        .transpose()
        .map_err(|_| bad("Invalid installed manifest"))
}
/// The contract one published version was installed with, as it is stored.
pub async fn published(
    conn: &mut PgConnection,
    t: &str,
    app: &str,
    version: &str,
) -> Result<Option<Value>> {
    let stored = sqlx::query_scalar!(
        "SELECT contract FROM app_versions WHERE tenant=$1 AND app=$2 AND version=$3 AND contract->>'version'=version",
        t,
        app,
        version
    )
    .fetch_optional(conn)
    .await?;
    Ok(stored.flatten())
}
/// The contract a shop published exactly this definition with, as it is stored.
pub async fn published_with(
    conn: &mut PgConnection,
    t: &str,
    manifest: &Value,
) -> Result<Option<Value>> {
    let stored = sqlx::query_scalar!(
        "SELECT contract FROM app_versions WHERE tenant=$1 AND app=$2::jsonb->>'id' AND version=$2::jsonb->>'version' AND manifest=$2 AND contract->>'version'=version",
        t,
        manifest
    )
    .fetch_optional(conn)
    .await?;
    Ok(stored.flatten())
}
/// The stored manifest and contract of one published version, for an explicit rollback.
pub async fn version(
    conn: &mut PgConnection,
    t: &str,
    app: &str,
    version: &str,
) -> Result<(Manifest, Option<Contract>)> {
    let row = sqlx::query!(
        "SELECT manifest,contract FROM app_versions WHERE tenant=$1 AND app=$2 AND version=$3",
        t,
        app,
        version
    )
    .fetch_optional(conn)
    .await?
    .ok_or(bad("This version was never installed in this shop"))?;
    let manifest: Manifest =
        serde_json::from_value(row.manifest).map_err(|_| bad("Invalid stored package version"))?;
    Ok((manifest, current(row.contract, version)))
}
