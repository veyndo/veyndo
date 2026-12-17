//! A reviewed business is created in one private environment transaction with the native install and product owners.
use crate::{apps, auth, foundation::App};
use serde_json::{Value, json};
use veyndo_app_platform::{
    domain::{consent, package_contract},
    store::{managed_data, package_install, packages},
};
use veyndo_commerce_ir::digest;
use veyndo_core::{
    RequestContext, Result, bad, conflict,
    store::{environments, history_context},
};

pub(super) const LAUNCH: &str = "merchant.operations.launch";
pub(super) const SCOPES: &[&str] = &["team.manage", "apps.manage", "catalog.write"];
pub(super) fn allowed(h: &RequestContext) -> bool {
    h.principal.personal_session
        && h.principal.agent_key.is_none()
        && h.principal.app.is_none()
        && SCOPES.iter().all(|p| auth::allowed(h, p))
        && auth::allowed(h, "environments.manage")
}
pub(super) fn schema() -> Value {
    json!({"type":"object","properties":{"source":{"type":"object"},"digest":{"type":"string","minLength":64,"maxLength":64},
        "permissions":{"type":"array","items":{"type":"string"},"maxItems":32},"approve":{"type":"boolean","enum":[true]}},
        "required":["source","digest","permissions","approve"],"additionalProperties":false})
}
pub(super) fn review(lock: &Value, target: &Value) -> String {
    digest(&json!({"version":1,"lock":lock,"target":target}))
}

#[derive(serde::Deserialize)]
struct Approval {
    approve: bool,
    digest: String,
    permissions: Vec<String>,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Target {
    scope: String,
    locale: String,
    language_key: String,
    settings_revision: i64,
    compatible: bool,
}

fn admission(package: &Value, request: &Value) -> Result<Approval> {
    let approval: Approval =
        serde_json::from_value(request.clone()).map_err(|_| bad("Invalid approval"))?;
    let token = review(
        package.get("lock").ok_or(bad("Missing lock"))?,
        package.get("target").ok_or(bad("Missing target"))?,
    );
    if !approval.approve
        || approval.digest != token
        || package
            .pointer("/target/compatible")
            .and_then(Value::as_bool)
            != Some(true)
        || !package
            .pointer("/business/gaps")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        || package.pointer("/manifest/permissions") != Some(&json!(approval.permissions))
    {
        return Err(conflict(
            "Resolve gaps and review the exact package, permissions and sandbox again",
        ));
    }
    Ok(approval)
}
pub(super) async fn execute(
    a: &App,
    h: &RequestContext,
    t: &str,
    request: &Value,
    package: Value,
) -> Result<Value> {
    if !allowed(h) {
        return Err(bad("A personal installation session is required"));
    }
    let approval = admission(&package, request)?;
    let parent = environments::parent(a, t)
        .await?
        .filter(|p| p != t)
        .ok_or(bad("Private environment required"))?;
    let (manifest, contract) = apps::decode_business(&package)?;
    let contract = contract.ok_or(bad("Missing package contract"))?;
    package_contract::validate(
        &manifest,
        &contract,
        &crate::runtime_config::get().publishers,
    )?;
    consent::approved(
        h,
        &manifest,
        &json!({"approve":approval.approve,"digest":package.pointer("/lock/manifestDigest"),"permissions":approval.permissions}),
    )?;
    let entity = manifest
        .entities
        .iter()
        .find(|e| e.name == "entries")
        .ok_or(bad("Missing product guides"))?;
    let target: Target = serde_json::from_value(
        package
            .get("target")
            .cloned()
            .ok_or(bad("Missing target"))?,
    )
    .map_err(|_| bad("Invalid target"))?;
    let business: veyndo_commerce_ir::business::Release = serde_json::from_value(
        package
            .get("business")
            .cloned()
            .ok_or(bad("Missing business"))?,
    )
    .map_err(|_| bad("Invalid business"))?;
    if !target.compatible || target.scope != t || target.locale != business.locale {
        return Err(conflict("Business target changed"));
    }
    veyndo_app_platform::domain::core_extensions::access(entity, h, true)?;
    let platform = apps::service_limits::platform(a);
    let mut tx = a.db.begin().await?;
    environments::owned_stage(&mut *tx, &parent, t).await?;
    history_context::context(&mut tx, h, "business").await?;
    // Every batch has a separate source and approval digest. Never upgrade or
    // replace an app during continuation. Hold the read lock through both writes.
    let installed = if business.append_offers {
        let current = packages::active_manifest_for_share(&mut tx, t, &manifest.id)
            .await?
            .ok_or(conflict(
                "Install the initial business before adding offers",
            ))?;
        if current != json!(manifest) {
            return Err(conflict(
                "Installed business changed. Review the catalogue again",
            ));
        }
        json!({"existing":true,"id":manifest.id})
    } else {
        package_install::install_new_tx(&platform, &mut tx, t, &manifest, &contract).await?
    };
    let mut ids = Vec::new();
    for offer in business.offers {
        let mut product = offer.product;
        let id = product
            .get("id")
            .and_then(Value::as_str)
            .ok_or(bad("Missing product ID"))?
            .to_owned();
        let translation = product
            .get("translations")
            .and_then(|v| v.get(&target.locale))
            .cloned()
            .ok_or(bad("Missing translation"))?;
        veyndo_core::document::merge(
            &mut product,
            json!({"settingsRevision":target.settings_revision,"translations":{(&target.language_key):translation}}),
        )?;
        veyndo_studio::http::product_editor::create_in_transaction(&mut tx, h, &id, product)
            .await?;
        managed_data::save_tx(platform.rules, &mut tx, t, &manifest, entity, &offer.guide).await?;
        ids.push(id)
    }
    tx.commit().await?;
    Ok(
        json!({"scope":t,"installed":installed,"products":ids,"app":manifest.id,"digest":approval.digest,"published":false}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_cannot_cross_environments_or_skip_a_gap() {
        let mut p = json!({"manifest":{"permissions":["admin.slot"]},"target":{"scope":"one","compatible":true,"settingsRevision":1},"business":{"gaps":[]},"lock":{"source":"one"}});
        let r = json!({"approve":true,"permissions":["admin.slot"],"digest":review(&p["lock"],&p["target"])});
        assert!(admission(&p, &r).is_ok());
        for path in [
            "/target/scope",
            "/target/settingsRevision",
            "/lock/source",
            "/manifest/permissions",
        ] {
            let mut other = p.clone();
            *other.pointer_mut(path).unwrap() = json!("changed");
            assert!(admission(&other, &r).is_err());
        }
        p["business"]["gaps"] = json!(["Unconfirmed tax"]);
        assert!(admission(&p, &r).is_err());
    }
}
