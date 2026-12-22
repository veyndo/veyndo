//! Price rules of installed apps in the kernel registry of their shop. The active packages decide what is
//! registered: after every change of packages the registry is settled again, so a rule arrives with its app, is
//! retired when the app is switched off or no longer brings it, and never reaches another shop.
use super::Manifest;
use crate::modular_commerce::{host_kernel_registry, kernel_store, map_kernel_err};
use std::collections::BTreeMap;
use veyndo_app_model::price_rules::PriceRule;
use veyndo_app_platform::service::price_rules::{Compiled, PREFIX, registered_name};
use veyndo_app_platform::store::staging::active_manifests;
use veyndo_core::{Result, bad, conflict};
use veyndo_kernel::eis::register_wasm_evaluator_persistent;
use veyndo_kernel::store::PgKernelStore;
use veyndo_runtime::scoped_pool::ScopedPool;
use veyndo_runtime::tenant_scope::{Scope, scoped};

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

/// What the active packages of a shop want registered, by name and version.
fn wanted(manifests: Vec<serde_json::Value>) -> Result<BTreeMap<(String, String), PriceRule>> {
    let mut rules = BTreeMap::new();
    for manifest in manifests {
        let m: Manifest =
            serde_json::from_value(manifest).map_err(|_| bad("Invalid installed package"))?;
        for rule in m.price_rules {
            rules.insert((registered_name(&m.id, &rule), rule.version.clone()), rule);
        }
    }
    Ok(rules)
}

/// Brings the registry of a shop in line with its active packages. Repeating it changes nothing.
pub(crate) async fn settle(db: &ScopedPool, t: &str) -> Result<()> {
    scoped(Scope::Tenant(t.to_owned()), async {
        let mut tx = db.begin().await?;
        let mut wanted = wanted(active_manifests(&mut tx, t).await?)?;
        tx.commit().await?;
        let store = kernel_store(db);
        for known in store.list_evaluators(t).await.map_err(map_kernel_err)? {
            if !known.port_id.starts_with(PREFIX) {
                continue;
            }
            let key = (known.port_id, known.version);
            let active = known.status == "active";
            match wanted.remove(&key) {
                Some(rule) if !active => {
                    // The registration checks the content again before the rule prices anything.
                    register(&store, t, &key, rule).await?;
                    store
                        .reactivate_evaluator(t, &key.0, &key.1)
                        .await
                        .map_err(map_kernel_err)?;
                }
                None if active => store
                    .retire_evaluator(t, &key.0, &key.1)
                    .await
                    .map_err(map_kernel_err)?,
                _ => {}
            }
        }
        for (key, rule) in wanted {
            register(&store, t, &key, rule).await?;
        }
        Ok(())
    })
    .await
}

async fn register(
    store: &PgKernelStore,
    t: &str,
    (name, version): &(String, String),
    rule: PriceRule,
) -> Result<()> {
    register_wasm_evaluator_persistent(
        store,
        host_kernel_registry(),
        t,
        name,
        version,
        &rule.source,
        rule.unit_schema,
    )
    .await
    .map_err(map_kernel_err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::wanted;
    use serde_json::{Value, json};

    fn package(id: &str, version: &str) -> Value {
        json!({"id":id,"version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":id},
            "permissions":["commerce.prices"],"priceRules":[{"name":"tiered","version":version,"label":{"en":"Tiered"},
                "source":"(component)","examples":[]}]})
    }

    #[test]
    fn two_apps_never_share_a_registered_rule() {
        let rules = wanted(vec![package("one", "1.0.0"), package("two", "1.0.0")]).unwrap();
        let names: Vec<_> = rules.keys().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["app.one.tiered", "app.two.tiered"]);
        assert!(wanted(vec![json!({"id": 1})]).is_err());
    }
}
