//! Merchant webhook subscriptions without an app: list, create (secret shown once), update, delete, secret rotation, test delivery, delivery log and replay. The signing secret and every send live in the standard `webhooks` connector app; this owner keeps the subscription, its creator and the hand-off log.
use crate::ports::Platform;
use crate::service::service_call::platform_call;
use crate::service::webhook_dispatch::{SERVICE, required_rights};
use crate::store::job_creators;
use crate::store::webhook_subscriptions::{self as subs, Change, New, Subscription};
use axum::Json;
use axum::extract::{Path, Query, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict, hash, uid};
use veyndo_identity::{merchant, permit};

/// At most this many subscriptions per shop.
const MAX_SUBSCRIPTIONS: i64 = 25;

/// A subscription as written by the merchant.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    #[serde(default = "yes")]
    pub active: bool,
    #[serde(default)]
    pub revision: Option<i64>,
}
fn yes() -> bool {
    true
}

/// The endpoint: public HTTPS without credentials, query or fragment; plain HTTP only to a loopback test receiver, which the connector admits only when its operator listed that exact origin.
fn endpoint(url: &str) -> Result<String> {
    let u = reqwest::Url::parse(url).map_err(|_| bad("Invalid webhook URL"))?;
    let loopback = u.scheme() == "http" && matches!(u.host_str(), Some("127.0.0.1" | "localhost"));
    if !loopback {
        crate::domain::event_destination::destination(url)?;
    } else if !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err(bad(
            "Webhook URL must not carry credentials, query or fragment",
        ));
    }
    Ok(u.to_string())
}

/// Event kinds: exact (`order.placed`) or a family wildcard (`order.*`) of a subscribable family the member may currently read.
fn kinds(h: &RequestContext, events: &[String]) -> Result<Value> {
    if events.is_empty() || events.len() > 50 {
        return Err(bad("Subscribe to 1..50 event kinds"));
    }
    let pattern = regex::Regex::new(r"^[a-z][a-z_]{0,40}\.([a-z][a-z_.]{0,60}|\*)$").unwrap();
    let mut out: Vec<&str> = vec![];
    for e in events {
        if !pattern.is_match(e) {
            return Err(bad(format!("Invalid event kind {e}")));
        }
        let rights =
            required_rights(e).ok_or(bad(format!("Event family of {e} cannot be subscribed")))?;
        for r in rights {
            permit(h, r).map_err(|_| {
                Error(
                    StatusCode::FORBIDDEN,
                    format!("Subscribing to {e} requires {r}"),
                )
            })?;
        }
        if !out.contains(&e.as_str()) {
            out.push(e);
        }
    }
    Ok(json!(out))
}

fn view(s: &Subscription) -> Value {
    json!({"id": s.id, "name": s.name, "url": s.url, "events": s.events, "createdBy": s.created_by,
        "secretFingerprint": s.secret_fingerprint, "active": s.active, "revision": s.revision,
        "createdAt": s.created_at, "updatedAt": s.updated_at})
}

/// The connector's delivery log.
#[derive(Deserialize)]
struct Attempts {
    elements: Value,
}

fn fingerprint(secret: &str) -> String {
    hash(secret)[..12].to_owned()
}

fn member(h: &RequestContext) -> Result<String> {
    header(h, "x-rac-user")
        .filter(|u| *u != "bootstrap")
        .map(str::to_owned)
        .ok_or(Error(
            StatusCode::FORBIDDEN,
            "A member account is required for webhooks".into(),
        ))
}

fn live(h: &RequestContext) -> Result<()> {
    if h.access.as_ref().is_some_and(|s| s.parent.is_some()) {
        return Err(bad(
            "Webhooks are configured in the live shop, not in a sandbox",
        ));
    }
    Ok(())
}

fn name(input: &Input) -> Result<&str> {
    Some(input.name.trim())
        .filter(|s| !s.is_empty() && s.chars().count() <= 100)
        .ok_or(bad("Webhook name required (at most 100 characters)"))
}

async fn connector(a: &Platform, t: &str, action: &str, v: &Value) -> Result<Value> {
    platform_call(a, t, SERVICE, &format!("actions/{action}"), v).await
}

pub async fn list(Shared(a): Shared<Platform>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut conn = a.db.begin().await?;
    let rows = subs::list(&mut conn, &t).await?;
    Ok(Json(
        json!({"elements": rows.iter().map(view).collect::<Vec<_>>(), "limit": MAX_SUBSCRIPTIONS}),
    ))
}

pub async fn detail(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let mut conn = a.db.begin().await?;
    let s = subs::get(&mut conn, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    Ok(Json(view(&s)))
}

pub async fn create(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Json(input): Json<Input>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    let user = member(&h)?;
    let name = name(&input)?;
    let url = endpoint(&input.url)?;
    let events = kinds(&h, &input.events)?;
    let id = format!("wh_{}", uid());
    let secret = format!("whsec_{}{}", uid(), uid());
    let mut tx = a.db.begin().await?;
    // An advisory lock, not the shop row: the connector call below writes rows that reference the shop.
    crate::store::locks::advisory(&mut tx, &format!("webhooks:{t}"), 0x5748).await?;
    if subs::count(&mut tx, &t).await? >= MAX_SUBSCRIPTIONS {
        return Err(bad(format!(
            "Maximum {MAX_SUBSCRIPTIONS} webhooks per shop"
        )));
    }
    subs::insert(
        &mut tx,
        New {
            tenant: &t,
            id: &id,
            name,
            url: &url,
            events: &events,
            created_by: &user,
            fingerprint: &fingerprint(&secret),
        },
    )
    .await?;
    // The connector stores the secret encrypted before the subscription becomes visible.
    connector(
        &a,
        &t,
        "subscribe",
        &json!({"id": id, "url": url, "secret": secret, "active": input.active, "revision": 1}),
    )
    .await?;
    if !input.active {
        subs::update(
            &mut tx,
            &t,
            &id,
            1,
            Change {
                name,
                url: &url,
                events: &events,
                active: false,
                fingerprint: None,
                creator: None,
            },
        )
        .await?;
    }
    let s = subs::get(&mut tx, &t, &id)
        .await?
        .ok_or(bad("Webhook vanished"))?;
    tx.commit().await?;
    let mut out = view(&s);
    if let Some(o) = out.as_object_mut() {
        o.insert("secret".into(), json!(secret));
    }
    Ok(Json(out))
}

pub async fn update(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<Input>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    member(&h)?;
    let revision = input.revision.ok_or(bad("revision required"))?;
    let name = name(&input)?;
    let url = endpoint(&input.url)?;
    let events = kinds(&h, &input.events)?;
    let mut tx = a.db.begin().await?;
    subs::lock(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    let next = subs::update(
        &mut tx,
        &t,
        &id,
        revision,
        Change {
            name,
            url: &url,
            events: &events,
            active: input.active,
            fingerprint: None,
            creator: None,
        },
    )
    .await?
    .ok_or(conflict("Webhook changed; reload and retry"))?;
    connector(
        &a,
        &t,
        "subscribe",
        &json!({"id": id, "url": url, "active": input.active, "revision": next}),
    )
    .await?;
    let s = subs::get(&mut tx, &t, &id)
        .await?
        .ok_or(bad("Webhook vanished"))?;
    tx.commit().await?;
    Ok(Json(view(&s)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Revision {
    pub revision: i64,
}

pub async fn remove(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<Revision>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    let mut tx = a.db.begin().await?;
    subs::lock(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    if !subs::delete(&mut tx, &t, &id, q.revision).await? {
        return Err(conflict("Webhook changed; reload and retry"));
    }
    connector(&a, &t, "unsubscribe", &json!({"id": id})).await?;
    tx.commit().await?;
    Ok(Json(json!({"deleted": true})))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotation {
    pub revision: i64,
    #[serde(default)]
    pub grace_seconds: u32,
}

/// Replaces the signing secret; for `graceSeconds` (at most 7 days) the connector signs with both secrets.
pub async fn rotate(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(input): Json<Rotation>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    let user = member(&h)?;
    if input.grace_seconds > 604_800 {
        return Err(bad("Grace period must be at most 7 days"));
    }
    let secret = format!("whsec_{}{}", uid(), uid());
    let mut tx = a.db.begin().await?;
    subs::lock(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    let s = subs::get(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    // Events go out under the rights of the creator. When that person is no member of this shop, for example after it moved here, whoever sets the new secret answers for it.
    let creator = if job_creators::membership(&mut tx, &t, &s.created_by)
        .await?
        .is_none()
    {
        let events: Vec<String> =
            serde_json::from_value(s.events.clone()).map_err(|_| bad("Invalid stored events"))?;
        kinds(&h, &events)?;
        Some(user)
    } else {
        None
    };
    let next = subs::update(
        &mut tx,
        &t,
        &id,
        input.revision,
        Change {
            name: &s.name,
            url: &s.url,
            events: &s.events,
            active: s.active,
            fingerprint: Some(&fingerprint(&secret)),
            creator: creator.as_deref(),
        },
    )
    .await?
    .ok_or(conflict("Webhook changed; reload and retry"))?;
    connector(&a, &t, "subscribe", &json!({"id": id, "url": s.url, "active": s.active, "revision": next, "secret": secret, "graceSeconds": input.grace_seconds})).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id": id, "revision": next, "secret": secret, "secretFingerprint": fingerprint(&secret), "graceSeconds": input.grace_seconds}),
    ))
}

/// Queues a signed `webhook.test` delivery to the endpoint.
pub async fn test(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    let mut conn = a.db.begin().await?;
    let s = subs::get(&mut conn, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    drop(conn);
    let job = connector(
        &a,
        &t,
        "test",
        &json!({"id": s.id, "revision": s.revision, "nonce": uid()}),
    )
    .await?;
    Ok(Json(job))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LogQuery {
    #[serde(default)]
    pub before: Option<i64>,
    #[serde(default)]
    pub limit: Option<i64>,
}

/// The hand-off log (this owner) beside the connector's attempts, backoff, dead letters and uncertain sends.
pub async fn deliveries(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path(id): Path<String>,
    Query(q): Query<LogQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let mut conn = a.db.begin().await?;
    subs::get(&mut conn, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Webhook not found".into()))?;
    let log = subs::log(&mut conn, &t, &id, q.before, limit).await?;
    drop(conn);
    let attempts = match connector(&a, &t, "deliveries", &json!({"id": id})).await {
        Ok(v) => serde_json::from_value::<Attempts>(v).map_or(Value::Null, |a| a.elements),
        Err(_) => Value::Null,
    };
    Ok(Json(json!({
        "handoffs": log.iter().map(|r| json!({"eventId": r.event_id, "kind": r.kind, "state": r.state,
            "attempts": r.attempts, "error": r.error, "createdAt": r.created_at, "handedOffAt": r.handed_off_at})).collect::<Vec<_>>(),
        "deliveries": attempts,
        "next": (log.len() as i64 == limit).then(|| log.last().map(|r| r.event_id)).flatten(),
    })))
}

/// Replays one event: a hand-off that never reached the connector is queued again; a handed-off event becomes a new connector job under a fresh replay key with the current endpoint and secret.
pub async fn replay(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path((id, event)): Path<(String, i64)>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    live(&h)?;
    let mut tx = a.db.begin().await?;
    let state = subs::state(&mut tx, &t, &id, event)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Delivery not found".into()))?;
    let out = match state.as_str() {
        "failed" | "skipped" => {
            subs::requeue(&mut tx, &t, &id, event).await?;
            json!({"replayed": true, "requeued": true})
        }
        "handed_off" => {
            let job = connector(&a, &t, "replay", &json!({"id": id, "eventId": event})).await?;
            json!({"replayed": true, "job": job})
        }
        _ => return Err(conflict("Delivery is still being handed off")),
    };
    tx.commit().await?;
    Ok(Json(out))
}
