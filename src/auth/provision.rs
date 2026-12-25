//! Reusable synthetic shop provisioning for initial signup and additional shops owned by the same merchant.
use super::hash_password;
use crate::catalog_model::prototype_products;
use crate::commerce::Guards;
use crate::foundation::App;
use crate::store::{platform, shops};
use crate::{accounts, auth, categories, demo_catalog, modular_commerce};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use serde_json::json;
use std::env;
use std::sync::Arc;
use veyndo_apps::sandbox::Sandbox;
use veyndo_core::Result;
use veyndo_core::bad;
use veyndo_core::conflict;
use veyndo_core::document::{lenient, view};
use veyndo_core::hash;
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::header;
use veyndo_core::validate_tenant;
use veyndo_intelligence::knowledge;
use veyndo_shop::domain::defaults;
use veyndo_shop::service::settings_writes;
use veyndo_shop::types::settings::BusinessModelRef;

/// A shop to create: its address and name, the language its owner signs up in, the business models they run and the demo
/// data it starts with.
#[derive(Default)]
pub(crate) struct Opening<'a> {
    pub slug: &'a str,
    pub name: &'a str,
    /// Becomes the main language of the shop where new shops have it.
    pub locale: Option<&'a str>,
    /// Built-in business models by id, active from the start.
    pub business_models: &'a [String],
    pub demo_catalog: bool,
    /// The password hash of a demo customer, where the shop gets one.
    pub demo_customer: Option<String>,
}

/// The built-in business models of these ids in the version Studio would activate now.
fn models(ids: &[String]) -> Result<Vec<BusinessModelRef>> {
    ids.iter()
        .map(|id| {
            let profile = modular_commerce::load_builtin_profile(id)?;
            Ok(BusinessModelRef {
                id: profile.id,
                version: profile.version,
            })
        })
        .collect()
}

/// The business models an optional JSON list names.
pub(super) fn model_ids(list: &Value) -> Result<Vec<String>> {
    if list.is_null() {
        return Ok(Vec::new());
    }
    Vec::deserialize(list).map_err(|_| bad("businessModels must be a list of business-model ids"))
}

/// Creates the shop with the demo data this server gives a merchant's shops.
pub(super) async fn provision(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: &str,
    opening: Opening<'_>,
) -> Result<Sandbox> {
    let seed_demo = env::var("SEED_DEMO").as_deref() != Ok("false");
    let opening = Opening {
        demo_catalog: seed_demo,
        demo_customer: opening.demo_customer.filter(|_| seed_demo),
        ..opening
    };
    provision_shop(tx, user, opening).await
}
pub(crate) async fn provision_shop(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: &str,
    opening: Opening<'_>,
) -> Result<Sandbox> {
    let slug = opening.slug;
    if [
        "app",
        "www",
        "api",
        "admin",
        "mail",
        "platform",
        "experience",
    ]
    .contains(&slug)
    {
        return Err(bad("Reserved shop ID"));
    }
    let settings = defaults::opening(opening.locale, models(opening.business_models)?);
    shops::lock_id(tx, slug).await?;
    if shops::alias_taken(tx, slug).await? {
        return Err(conflict("Shop address is already used by a frontend"));
    }
    if !shops::create(tx, slug, opening.name).await? {
        return Err(conflict("Workspace ID already exists"));
    }
    shops::add_owner(tx, user, slug).await?;
    settings_writes::open(&Guards, tx, slug, &settings).await?;
    if opening.demo_catalog {
        demo_catalog::insert(tx, slug, &settings.main_locale).await?;
    }
    shops::insert_experience(
        &mut **tx,
        slug,
        json!({"mode":"balanced","headline":"A considered wardrobe. Made for everyday."}),
        false,
    )
    .await?;
    for variant in ["discovery", "comparison"] {
        shops::insert_policy(&mut **tx, slug, variant, false).await?;
    }
    shops::seed_automation(&mut **tx, slug).await?;
    if let Some(password) = &opening.demo_customer {
        shops::insert_demo_customer(&mut **tx, slug, password, false).await?;
        accounts::seed_demo_address(tx, slug).await?;
    }
    let wat = include_str!("../../extensions/company-limit.wat");
    let sandbox = Sandbox::new(wat).map_err(bad)?;
    shops::insert_extension(&mut **tx, slug, wat, &hash(wat), false).await?;
    categories::seed(tx, slug).await?;
    if opening.demo_catalog {
        demo_catalog::categories(tx, slug).await?;
    }
    Ok(sandbox)
}
/// The JSON fields `create_workspace` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CreateWorkspaceInput {
    #[serde(deserialize_with = "lenient")]
    workspace_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    workspace_name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
    business_models: Value,
}

pub(crate) async fn create_workspace(
    State(a): State<App>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: CreateWorkspaceInput = view(&v);
    auth::permit(&h, "read")?;
    let user = header(&h, "x-rac-user")
        .filter(|u| *u != "bootstrap")
        .ok_or(bad("Use a personal merchant account"))?;
    // Only a live personal session may create another workspace or carry MFA proof.
    super::mfa::personal(&a, &h).await?;
    let slug = input
        .workspace_id
        .as_deref()
        .ok_or(bad("Workspace ID required"))?;
    validate_tenant(slug)?;
    let name = input
        .workspace_name
        .as_deref()
        .filter(|s| !s.trim().is_empty() && s.len() <= 100)
        .ok_or(bad("Workspace name required"))?;
    let business_models = model_ids(&input.business_models)?;
    let demo = hash_password("demo-business".into()).await?;
    let mut tx = a.db.begin().await?;
    let token = header(&h, "authorization").and_then(|v| v.strip_prefix("Bearer "));
    platform::lock_account(&mut tx, user).await?;
    if !super::mfa::trusted_session_tx(&mut tx, user, token).await? {
        return Err(veyndo_core::Error(
            axum::http::StatusCode::UNAUTHORIZED,
            "Personal session expired".into(),
        ));
    }
    let opening = Opening {
        slug,
        name,
        locale: input.locale.as_deref(),
        business_models: &business_models,
        demo_customer: Some(demo),
        ..Opening::default()
    };
    let sandbox = provision(&mut tx, user, opening).await?;
    tx.commit().await?;
    a.apps.sandboxes.insert(slug.into(), Arc::new(sandbox));
    for p in prototype_products(&a, slug).await? {
        knowledge::sync_product_scoped(&a.db, slug, &json!(p)).await?;
    }
    knowledge::seed_relations(&a.db, slug).await?;
    Ok(Json(
        super::sessions::issue_session_with_proof(&a, user, slug, token).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::{CreateWorkspaceInput, model_ids, models};
    use serde_json::{Value, json};
    use veyndo_core::document::view;

    #[test]
    fn a_new_shop_names_built_in_models_by_id() {
        let read = |list: Value| model_ids(&list).map_err(|e| e.1);
        assert!(read(Value::Null).unwrap().is_empty());
        assert!(read(json!([])).unwrap().is_empty());
        let ids = read(json!(["rental", "booking-capacity"])).unwrap();
        let named = models(&ids).unwrap_or_default();
        assert_eq!(
            json!(named),
            json!([{"id":"rental","version":"1.0.0"},{"id":"booking-capacity","version":"1.0.0"}])
        );
        for wrong in [json!("rental"), json!({"id":"rental"}), json!([7])] {
            assert_eq!(
                read(wrong).unwrap_err(),
                "businessModels must be a list of business-model ids"
            );
        }
        let unknown = models(&["rental".into(), "leasing".into()]).err().unwrap();
        assert_eq!(unknown.0, axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(unknown.1, "Unknown business-model profile leasing");
    }

    #[test]
    fn an_older_caller_creates_a_shop_without_language_or_models() {
        let old: CreateWorkspaceInput =
            view(&json!({"workspaceId":"a-shop","workspaceName":"A shop"}));
        assert_eq!(old.locale, None);
        assert!(model_ids(&old.business_models).unwrap().is_empty());
        let odd: CreateWorkspaceInput = view(&json!({"workspaceId":"a-shop","locale":7}));
        assert_eq!(odd.workspace_id.as_deref(), Some("a-shop"));
        assert_eq!(odd.locale, None);
    }
}
