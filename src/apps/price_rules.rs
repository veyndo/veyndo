//! Price rules of installed apps in the kernel registry of their shop. The active package decides what is
//! registered: the transaction that changes a package settles its rules as well, so a rule arrives with its app, is
//! retired when the app is switched off or no longer brings it, and never reaches another shop.
use super::Manifest;
use crate::modular_commerce::{host_kernel_registry, map_kernel_err};
use std::collections::BTreeMap;
use veyndo_app_model::price_rules::PriceRule;
use veyndo_app_platform::service::price_rules::{Compiled, PREFIX, registered_name};
use veyndo_app_platform::store::staging::active_manifests;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::eis::store_wasm_evaluator_in_conn;
use veyndo_kernel::store::PgKernelStore;

/// Refuses a package that changes a rule without a new version: open quotes and agreements name the version.
pub(crate) async fn admit(conn: &mut sqlx::PgConnection, t: &str, m: &Manifest) -> Result<()> {
    for rule in &m.price_rules {
        let name = registered_name(&m.id, rule);
        let known = PgKernelStore::evaluator_digest_in_conn(conn, t, &name, &rule.version)
            .await
            .map_err(map_kernel_err)?;
        if let Some(known) = known
            && known != Compiled::new(&m.id, rule)?.digest()
        {
            return Err(conflict(&format!(
                "Price rule {} {} is already known with other content; give the changed rule a new version",
                rule.name, rule.version
            )));
        }
    }
    Ok(())
}

/// Refuses a name of an installed app for a rule that somebody registers by hand: an app's rule prices only with
/// the examples and reviews of its package.
pub(crate) fn free_name(name: &str) -> Result<()> {
    if name.starts_with(PREFIX) {
        return Err(conflict(
            "Price rule names that begin with app. belong to installed apps; choose another name",
        ));
    }
    Ok(())
}

/// What the active package of an app wants registered, by name and version; nothing when the app is switched off.
fn wanted(
    manifests: Vec<serde_json::Value>,
    app: &str,
) -> Result<BTreeMap<(String, String), PriceRule>> {
    let mut rules = BTreeMap::new();
    for manifest in manifests {
        let m: Manifest =
            serde_json::from_value(manifest).map_err(|_| bad("Invalid installed package"))?;
        if m.id == app {
            for rule in m.price_rules {
                rules.insert((registered_name(&m.id, &rule), rule.version.clone()), rule);
            }
        }
    }
    Ok(rules)
}

/// Brings the registered rules of one app in line with its package inside the transaction that changes the
/// package: both become visible together or not at all. Repeating it changes nothing.
pub(crate) async fn settle(conn: &mut sqlx::PgConnection, t: &str, app: &str) -> Result<()> {
    let mut wanted = wanted(active_manifests(conn, t).await?, app)?;
    let of_app = format!("{PREFIX}{app}.");
    for known in PgKernelStore::list_evaluators_in_conn(conn, t)
        .await
        .map_err(map_kernel_err)?
    {
        if !known.port_id.starts_with(&of_app) {
            continue;
        }
        let key = (known.port_id, known.version);
        let active = known.status == "active";
        match wanted.remove(&key) {
            Some(rule) if !active => {
                // The registration checks the content again before the rule prices anything.
                register(conn, t, &key, rule).await?;
                PgKernelStore::reactivate_evaluator_in_conn(conn, t, &key.0, &key.1)
                    .await
                    .map_err(map_kernel_err)?;
            }
            None if active => PgKernelStore::retire_evaluator_in_conn(conn, t, &key.0, &key.1)
                .await
                .map_err(map_kernel_err)?,
            _ => {}
        }
    }
    for (key, rule) in wanted {
        register(conn, t, &key, rule).await?;
    }
    Ok(())
}

async fn register(
    conn: &mut sqlx::PgConnection,
    t: &str,
    (name, version): &(String, String),
    rule: PriceRule,
) -> Result<()> {
    store_wasm_evaluator_in_conn(
        conn,
        host_kernel_registry(),
        t,
        name,
        version,
        &rule.source,
        rule.unit_schema,
    )
    .await
    .map_err(map_kernel_err)
}

#[cfg(test)]
mod tests {
    use super::{free_name, wanted};
    use serde_json::{Value, json};

    fn package(id: &str, version: &str) -> Value {
        json!({"id":id,"version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":id},
            "permissions":["commerce.prices"],"priceRules":[{"name":"tiered","version":version,"label":{"en":"Tiered"},
                "source":"(component)","examples":[]}]})
    }

    #[test]
    fn two_apps_never_share_a_registered_rule() {
        let both = vec![package("one", "1.0.0"), package("two", "1.0.0")];
        for app in ["one", "two"] {
            let rules = wanted(both.clone(), app).unwrap();
            let names: Vec<_> = rules.keys().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, [format!("app.{app}.tiered")]);
        }
        assert!(wanted(both, "gone").unwrap().is_empty());
        assert!(wanted(vec![json!({"id": 1})], "one").is_err());
    }

    #[test]
    fn a_name_of_an_app_is_taken_for_rules_registered_by_hand() {
        assert!(free_name("app.one.tiered").is_err());
        assert!(free_name("application.tiered").is_ok());
        assert!(free_name("holdout.escrow.wasm").is_ok());
    }
}
