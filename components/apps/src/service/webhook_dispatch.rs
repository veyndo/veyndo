//! Hands webhook deliveries to the standard `webhooks` connector app: lease one hand-off, recheck the subscription creator's current rights for the event family, then submit the event under its stable idempotency key. The connector queue owns attempts, backoff, dead letter and uncertainty; this worker only retries the hand-off itself.
use crate::ports::Platform;
use crate::service::service_call;
use crate::store::{job_creators, webhook_subscriptions as subs};
use serde_json::{Value, json};
use veyndo_core::{RequestContext, Result, StatusCode};
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// The connector app that owns merchant webhook delivery.
pub const SERVICE: &str = "webhooks";

/// The rights a subscription's creator must still hold to receive an event family; none for families that cannot be subscribed.
pub fn required_rights(kind: &str) -> Option<&'static [&'static str]> {
    match kind.split('.').next()? {
        "order" | "cart" => Some(&["developer.read", "orders.read", "customers.pii"]),
        "customer" => Some(&["developer.read", "customers.read", "customers.pii"]),
        "product" | "variant" | "category" => Some(&["developer.read", "catalog.read"]),
        _ => None,
    }
}

/// Whether the member's current rights admit an event family.
async fn admitted(conn: &mut sqlx::PgConnection, t: &str, user: &str, kind: &str) -> Result<bool> {
    let Some(rights) = required_rights(kind) else {
        return Ok(false);
    };
    let Some(m) = job_creators::membership(conn, t, user).await? else {
        return Ok(false);
    };
    let mut h = RequestContext::new();
    h.principal.user = Some(user.to_owned());
    h.principal.role = Some(m.role);
    h.principal.permissions = (!m.permissions.is_null()).then(|| m.permissions.to_string());
    Ok(rights
        .iter()
        .all(|r| veyndo_identity::domain::permissions::allowed(&h, r)))
}

/// One hand-off attempt; false when nothing was due.
pub async fn once(a: &Platform) -> Result<bool> {
    scoped(Scope::System, run(a)).await
}

async fn run(a: &Platform) -> Result<bool> {
    let lease = uuid::Uuid::new_v4();
    let mut tx = a.db.begin().await?;
    let Some(c) = subs::claim(&mut tx, lease).await? else {
        return Ok(false);
    };
    let event: Option<(i64, Value)> =
        veyndo_core::store::outbox_reads::traced(&mut tx, &c.tenant, &[c.event_id])
            .await?
            .into_iter()
            .next()
            .map(|e| (e.known_as, e.data));
    let admitted = c.active && admitted(&mut tx, &c.tenant, &c.created_by, &c.kind).await?;
    tx.commit().await?;
    let (state, error, delay) = match (event, admitted) {
        (None, _) => ("skipped", Some("Event no longer retained".to_owned()), 0),
        (_, false) => (
            "skipped",
            Some("Subscription inactive or its creator lacks the rights for this event".to_owned()),
            0,
        ),
        (Some((event_id, data)), true) => {
            let envelope = json!({
                "apiVersion": "1", "tenant": c.tenant, "app": SERVICE,
                "subscriptionId": c.subscription_id, "revision": c.revision,
                "eventId": event_id, "kind": c.kind, "data": data,
                "idempotencyKey": format!("{}:{SERVICE}:{}:{}", c.tenant, c.subscription_id, event_id),
            });
            match service_call::platform_call(a, &c.tenant, SERVICE, "events", &envelope).await {
                Ok(_) => ("handed_off", None, 0),
                Err(e)
                    if [
                        StatusCode::BAD_REQUEST,
                        StatusCode::NOT_FOUND,
                        StatusCode::CONFLICT,
                    ]
                    .contains(&e.0) =>
                {
                    ("failed", Some(e.1), 0)
                }
                Err(e) if c.attempts >= 8 => ("failed", Some(e.1), 0),
                Err(e) => (
                    "queued",
                    Some(e.1),
                    (1i32 << c.attempts.clamp(1, 8)).min(300),
                ),
            }
        }
    };
    let mut tx = a.db.begin().await?;
    subs::finish(&mut tx, &c, lease, state, error.as_deref(), delay).await?;
    tx.commit().await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::required_rights;

    #[test]
    fn personal_data_families_require_pii_rights() {
        assert!(
            required_rights("order.placed")
                .unwrap()
                .contains(&"customers.pii")
        );
        assert!(
            required_rights("customer.custom_fields_changed")
                .unwrap()
                .contains(&"customers.pii")
        );
        assert!(
            !required_rights("product.updated")
                .unwrap()
                .contains(&"customers.pii")
        );
        assert!(required_rights("oauth_client.created").is_none());
        assert!(required_rights("").is_none());
    }
}
