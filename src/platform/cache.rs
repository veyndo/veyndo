//! Operator purge of a shop's public response cache through the cache invalidation notice: the whole shop, one sales channel, a resource kind or one product, confirmed and recorded in the audit trail.
use super::auth;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::public_reads::Purge;
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Error, Result, StatusCode, bad, validate_tenant};

/// A purge request: `scope` (`shop`, `channel`, `lists`, `details`, `navigation`, `apps`,
/// `product`), the channel or product `id` where the scope needs one, a reason and the shop ID typed again.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Request {
    #[serde(deserialize_with = "lenient")]
    scope: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    reason: Option<String>,
    #[serde(deserialize_with = "lenient")]
    confirm_shop_id: Option<String>,
}

pub(super) async fn purge(
    State(a): State<App>,
    h: RequestContext,
    Path(tenant): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let actor = auth::actor(&h)?.to_owned();
    validate_tenant(&tenant)?;
    let input: Request = view(&v);
    let scope = input.scope.as_deref().unwrap_or_default();
    let purge = Purge::parse(scope, input.id.as_deref())
        .ok_or(bad("Unknown purge scope or invalid channel/product ID"))?;
    let reason = input
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty() && r.len() <= 500)
        .ok_or(bad("A reason is required"))?;
    if input.confirm_shop_id.as_deref() != Some(tenant.as_str()) {
        return Err(bad("Confirm the shop ID before purging"));
    }
    if !veyndo_core::store::tenants::exists(&a.db, &tenant).await? {
        return Err(Error(StatusCode::NOT_FOUND, "Shop not found".into()));
    }
    let tag = purge.tag();
    let mut tx = a.db.begin().await?;
    veyndo_shop::store::operator_control::audit(
        &mut tx,
        &actor,
        "cache.purged",
        &tenant,
        &json!({"scope": scope, "id": input.id.as_deref().map(str::trim), "tag": tag, "reason": reason}),
    )
    .await?;
    // The notice is delivered to every replica's listener, this one included, when the audit commits.
    veyndo_core::store::outbox::notice_purge(&mut *tx, &tenant, &tag).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "tenant": tenant,
        "tag": tag,
        "purged": true,
        "scope": "public response cache of every HTTP replica; the next public read renders from the database; a shared CDN in front of Core keeps its copy until the public Cache-Control lets it go (s-maxage 2 s for priced reads, 30 s for content, plus stale-while-revalidate); Core has no CDN purge call, and media objects are content-addressed"
    })))
}
