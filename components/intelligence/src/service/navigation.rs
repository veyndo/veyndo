//! Model navigation names native views, never URLs or authority. Admission rechecks current rights and tenant-owned records.
use crate::store::product_reads::entity_exists;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result, State, bad};
use veyndo_identity::{merchant, permit};

/// The list view entity a reviewed working view addresses.
pub trait Entity {
    /// `products`, `orders` or `customers`.
    fn entity(&self) -> &str;
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// A native Studio place, optionally with one owned record.
pub struct Navigation {
    /// The native view name.
    pub view: String,
    /// The record the view opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}
/// Each native view, the right it needs and the native modules of the system index a merchant operates there. The first
/// view that lists a module is where the module is opened; the first module of a view is what the view stands for.
const VIEWS: &[(&str, &str, &[&str])] = &[
    ("productData", "catalog.read", &["catalog", "inventory"]),
    ("orders", "orders.read", &["orders", "checkout"]),
    ("customers", "customers.read", &["customers"]),
    ("overview", "overview.read", &["studio"]),
    ("savedViews", "read", &["studio"]),
    ("knowledge", "knowledge.read", &["intelligence"]),
    (
        "commerce",
        "settings.read",
        &["shop", "pricing", "payments", "shipping"],
    ),
    ("channels", "channels.read", &["protocols"]),
    ("design", "channels.read", &["studio"]),
    (
        "automation",
        "automation.read",
        &["marketing", "automation"],
    ),
    ("apps", "apps.read", &["apps", "host", "connectors"]),
    ("storyfronts", "apps.read", &["apps"]),
    ("developers", "developer.read", &["apps"]),
    ("environments", "environments.read", &["studio"]),
    ("users", "team.manage", &["identity"]),
    ("b2b", "b2b.read", &["b2b"]),
    ("pos", "pos.use", &["pos"]),
];
/// The view a native module of the system index is operated in, when the caller may open it.
pub fn view_of_module(h: &RequestContext, module: &str) -> Option<&'static str> {
    let view = VIEWS
        .iter()
        .find(|(_, _, modules)| modules.contains(&module))?
        .0;
    openable(h, view).is_ok().then_some(view)
}
/// The native module a view operates, as the system index names it.
pub fn module_of_view(view: &str) -> Option<&'static str> {
    VIEWS
        .iter()
        .find(|(v, _, _)| *v == view)?
        .2
        .first()
        .copied()
}
/// Requires the rights a view needs before a merchant is sent there.
fn openable(h: &RequestContext, view: &str) -> Result<()> {
    let right = VIEWS
        .iter()
        .find(|(v, _, _)| *v == view)
        .ok_or(bad("Unknown native view"))?
        .1;
    permit(h, right)?;
    if ["orders", "customers"].contains(&view) {
        permit(h, "customers.pii")?;
    }
    if view == "design" {
        permit(h, "catalog.read")?;
    }
    Ok(())
}
/// The schema of a navigation target.
pub fn schema() -> Value {
    json!({"type":["object","null"],"additionalProperties":false,"properties":{
        "view":{"type":"string","enum":VIEWS.iter().map(|(v,_,_)|*v).collect::<Vec<_>>()},
        "id":{"type":["string","null"],"minLength":1,"maxLength":160}
    },"required":["view","id"]})
}
/// A navigation target and a working view must address the same entity.
pub fn validate_view(target: Option<&Navigation>, view: Option<&impl Entity>) -> Result<()> {
    if let (Some(target), Some(view)) = (target, view) {
        let entity = match target.view.as_str() {
            "productData" => Some("products"),
            "orders" => Some("orders"),
            "customers" => Some("customers"),
            _ => None,
        };
        if entity.is_some_and(|entity| entity != view.entity()) {
            return Err(bad(
                "Navigation and working view address different entities; preserve the verified navigation target and use its matching working-view entity",
            ));
        }
    }
    Ok(())
}
/// Admits a navigation target with current rights and an owned record.
pub async fn admit(a: &State, h: &RequestContext, target: &Navigation) -> Result<()> {
    openable(h, &target.view)?;
    if let Some(id) = &target.id {
        if id.is_empty() || id.len() > 160 {
            return Err(bad("Invalid navigation reference"));
        }
        if !["productData", "orders", "customers"].contains(&target.view.as_str()) {
            return Err(bad("This native view does not accept an entity reference"));
        }
        let exists = entity_exists(&a.db, &target.view, &merchant(h)?, id)
            .await?
            .ok_or(bad("This native view does not accept an entity reference"))?;
        if !exists {
            return Err(bad("Navigation reference is unavailable in this shop"));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn product_navigation_cannot_open_an_order_working_view() {
        let target = Navigation {
            view: "productData".into(),
            id: Some("bag".into()),
        };
        struct View {
            entity: &'static str,
        }
        impl Entity for View {
            fn entity(&self) -> &str {
                self.entity
            }
        }
        let mut view = View { entity: "orders" };
        assert!(validate_view(Some(&target), Some(&view)).is_err());
        view.entity = "products";
        assert!(validate_view(Some(&target), Some(&view)).is_ok());
        assert!(validate_view(None, Some(&view)).is_ok());
    }
    #[test]
    fn every_view_stands_for_a_module_and_opens_only_with_its_right() {
        for (view, _, _) in VIEWS {
            assert!(module_of_view(view).is_some(), "{view}");
        }
        assert_eq!(module_of_view("https://example.test"), None);
        let nobody = RequestContext::default();
        assert_eq!(view_of_module(&nobody, "orders"), None);
        assert_eq!(view_of_module(&nobody, "unknown"), None);
    }
    #[test]
    fn navigation_cannot_supply_urls_or_permissions() {
        veyndo_core::model_contract::validate_native(
            &schema(),
            &json!({"view":"productData","id":"sku"}),
        )
        .unwrap();
        for value in [
            json!({"view":"https://example.com","id":null}),
            json!({"view":"orders","id":null,"tenant":"foreign"}),
            json!({"view":"commerce","id":null,"script":"alert(1)"}),
        ] {
            assert!(veyndo_core::model_contract::validate_native(&schema(), &value).is_err());
        }
    }
}
