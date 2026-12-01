//! onX partner transport for Studio: connect with a scoped integration key, change, pause or revoke, read and replay the event log.
use crate::domain::onx_partner::{self, EVENT_TYPES};
use crate::store::onx_partners::{self as stored, Delivery, NewPartner, Partner, PartnerUpdate};
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, hash, uid};
use veyndo_identity::types::envelopes::Integration;
use veyndo_identity::{merchant, permit};

/// At most this many partner connections per shop.
const LIMIT: i64 = 20;

/// A partner as Studio shows it; the credential itself is never returned again.
pub fn partner_json(p: &Partner) -> Value {
    json!({"id":p.id,"name":p.name,"capabilities":p.capabilities,"events":p.events,"salesChannelId":p.sales_channel_id,"locale":p.locale,"keyId":p.key_id,"active":p.active,"revision":p.revision,"createdAt":p.created_at,"updatedAt":p.updated_at,"pendingEvents":p.pending})
}

/// One queued event as the partner and the event log read it.
pub fn delivery_json(d: &Delivery) -> Value {
    json!({"eventId":d.event_id.to_string(),"type":d.r#type,"orderId":d.order_id,"state":d.state,"attempts":d.attempts,"occurredAt":d.created_at,"deliveredAt":d.delivered_at,"acknowledgedAt":d.acknowledged_at})
}

/// The partner settings a merchant submits when connecting or changing a partner.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct PartnerInput {
    #[serde(deserialize_with = "lenient")]
    name: Option<String>,
    #[serde(deserialize_with = "lenient")]
    capabilities: Option<Vec<String>>,
    #[serde(deserialize_with = "lenient")]
    events: Option<Vec<String>>,
    #[serde(deserialize_with = "lenient")]
    sales_channel_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    locale: Option<String>,
    #[serde(deserialize_with = "lenient")]
    expires_in_days: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    non_expiring: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    active: Option<bool>,
}

/// The integration key the identity owner created for the partner.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CreatedKey {
    #[serde(deserialize_with = "lenient")]
    id: String,
    #[serde(deserialize_with = "lenient")]
    key: String,
}

/// The sales channel fields a capturing partner is admitted by.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CaptureChannel {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
    #[serde(deserialize_with = "lenient")]
    locales: Option<Vec<String>>,
}

/// A capturing partner needs a marketplace channel and one of its languages; others need neither.
async fn capture_target(
    tx: &mut sqlx::PgConnection,
    t: &str,
    capture: bool,
    channel: Option<&str>,
    locale: Option<&str>,
) -> Result<()> {
    if !capture {
        return if channel.is_none() && locale.is_none() {
            Ok(())
        } else {
            Err(bad(
                "Only a partner that captures orders has a sales channel",
            ))
        };
    }
    let (Some(channel), Some(locale)) = (channel, locale) else {
        return Err(bad(
            "A partner that captures orders needs a marketplace channel and a language",
        ));
    };
    let document = veyndo_marketing::store::app_channels::lock_document(tx, t, channel)
        .await?
        .ok_or(bad("Unknown sales channel"))?;
    let admitted: CaptureChannel = view(&document);
    if admitted.kind.as_deref() != Some("marketplace") {
        return Err(bad("Captured onX orders enter a marketplace sales channel"));
    }
    if !admitted
        .locales
        .is_some_and(|ls| ls.iter().any(|l| l == locale))
    {
        return Err(bad("The language is not enabled in this sales channel"));
    }
    Ok(())
}

/// Lists the shop's partner connections.
pub async fn list(Shared(a): Shared<State>, h: RequestContext) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    let rows = stored::list(&a, &t).await?;
    Ok(Json(
        json!({"partners":rows.iter().map(partner_json).collect::<Vec<_>>(),"eventTypes":EVENT_TYPES,"capabilities":onx_partner::CAPABILITIES}),
    ))
}

/// Connects a partner: creates its integration key with exactly the rights of its capabilities and returns that key once.
pub async fn create(
    Shared(a): Shared<State>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    if veyndo_core::store::environments::parent(&a, &t)
        .await?
        .is_some()
    {
        return Err(bad("Connect onX partners in the live shop"));
    }
    let input: PartnerInput = view(&v);
    let name = input
        .name
        .as_deref()
        .and_then(onx_partner::name)
        .ok_or(bad("Partner name required (1 to 100 characters)"))?
        .to_owned();
    let capabilities = onx_partner::capabilities(input.capabilities.as_deref().unwrap_or_default())
        .ok_or(bad("Choose one or more of: read, fulfill, capture"))?;
    let events = onx_partner::events(input.events.as_deref().unwrap_or_default())
        .ok_or(bad("Unknown onX event type"))?;
    let capture = capabilities.iter().any(|c| c == "capture");
    {
        let mut tx = a.db.begin().await?;
        capture_target(
            &mut tx,
            &t,
            capture,
            input.sales_channel_id.as_deref(),
            input.locale.as_deref(),
        )
        .await?;
        if stored::count(&mut tx, &t).await? >= LIMIT {
            return Err(bad("Maximum 20 onX partners per shop"));
        }
    }
    // The identity owner creates the key: expiry rules, the 32-key limit and the creator's rights apply unchanged.
    let Json(key) = veyndo_identity::http::integrations::integration_create(
        Shared(a.clone()),
        h.clone(),
        Json(Integration {
            name: format!("onX · {name}"),
            permissions: onx_partner::scopes(&capabilities),
            expires_in_days: input.expires_in_days.unwrap_or(90),
            non_expiring: input.non_expiring.unwrap_or(false),
            agent_budget: None,
        }),
    )
    .await?;
    let CreatedKey {
        id: key_id,
        key: secret,
    } = view(&key);
    let id = uid();
    let stored_partner = async {
        let mut tx = a.db.begin().await?;
        capture_target(
            &mut tx,
            &t,
            capture,
            input.sales_channel_id.as_deref(),
            input.locale.as_deref(),
        )
        .await?;
        stored::insert(
            &mut tx,
            NewPartner {
                tenant: &t,
                id: &id,
                name: &name,
                capabilities: &json!(capabilities),
                events: &json!(events),
                sales_channel_id: input.sales_channel_id.as_deref(),
                locale: input.locale.as_deref(),
                key_id: &key_id,
                credential_digest: &hash(&secret),
            },
        )
        .await?;
        tx.commit().await?;
        Ok::<_, Error>(())
    }
    .await;
    if let Err(error) = stored_partner {
        // Never leave a usable key behind for a partner that was not stored.
        let Json(_) = veyndo_identity::http::integrations::integration_revoke(
            Shared(a.clone()),
            h.clone(),
            Path(key_id),
        )
        .await?;
        return Err(error);
    }
    let partner = stored::get(&a, &t, &id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    Ok(Json(
        json!({"partner":partner_json(&partner),"key":secret,"workspace":t,"endpoint":"/onx/mcp"}),
    ))
}

/// Changes a partner's name, subscriptions, channel or pause state at the revision the merchant saw.
pub async fn update(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    let input: PartnerInput = view(&v);
    let current = stored::get(&a, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Partner not found".into()))?;
    if input.capabilities.is_some() {
        return Err(bad(
            "Capabilities are fixed by the partner's key; connect a new partner to change them",
        ));
    }
    let name = match input.name.as_deref() {
        Some(n) => {
            onx_partner::name(n).ok_or(bad("Partner name required (1 to 100 characters)"))?
        }
        None => current.name.as_str(),
    }
    .to_owned();
    let events = match input.events.as_deref() {
        Some(e) => json!(onx_partner::events(e).ok_or(bad("Unknown onX event type"))?),
        None => current.events.clone(),
    };
    let capture = current
        .capabilities
        .as_array()
        .is_some_and(|c| c.iter().any(|c| c == "capture"));
    let channel = input
        .sales_channel_id
        .clone()
        .or(current.sales_channel_id.clone());
    let locale = input.locale.clone().or(current.locale.clone());
    let active = input.active.unwrap_or(current.active);
    let mut tx = a.db.begin().await?;
    capture_target(&mut tx, &t, capture, channel.as_deref(), locale.as_deref()).await?;
    if active && !current.active && stored::lock(&mut tx, &t, &id).await?.is_none() {
        return Err(Error(StatusCode::NOT_FOUND, "Partner not found".into()));
    }
    let saved = stored::update(
        &mut tx,
        PartnerUpdate {
            tenant: &t,
            id: &id,
            revision: input.revision.ok_or(bad("Revision required"))?,
            name: &name,
            events: &events,
            sales_channel_id: channel.as_deref(),
            locale: locale.as_deref(),
            active,
        },
    )
    .await?;
    if !saved {
        return Err(conflict("Partner changed; reload it"));
    }
    tx.commit().await?;
    let partner = stored::get(&a, &t, &id)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;
    Ok(Json(json!({"partner":partner_json(&partner)})))
}

/// Revokes a partner's integration key and deactivates the partner; its event log stays readable.
pub async fn revoke(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    let mut tx = a.db.begin().await?;
    let (_, key) = stored::lock(&mut tx, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Partner not found".into()))?;
    stored::deactivate(&mut tx, &t, &id).await?;
    tx.commit().await?;
    let Json(_) = veyndo_identity::http::integrations::integration_revoke(
        Shared(a.clone()),
        h.clone(),
        Path(key),
    )
    .await?;
    Ok(Json(json!({"revoked":true})))
}

/// The paging cursor of the event log.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct LogQuery {
    before: Option<String>,
}

/// Reads a partner's event log, newest first, 50 at a time.
pub async fn events(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path(id): Path<String>,
    axum::extract::Query(q): axum::extract::Query<LogQuery>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    stored::get(&a, &t, &id)
        .await?
        .ok_or(Error(StatusCode::NOT_FOUND, "Partner not found".into()))?;
    let before = q
        .before
        .as_deref()
        .map(|b| b.parse::<i64>().map_err(|_| bad("Invalid event cursor")))
        .transpose()?;
    let rows = stored::log(&a, &t, &id, before, 51).await?;
    let next = (rows.len() > 50).then(|| rows[49].event_id.to_string());
    Ok(Json(
        json!({"events":rows.iter().take(50).map(delivery_json).collect::<Vec<_>>(),"next":next}),
    ))
}

/// Queues one logged event for the partner again, for example after the partner lost it.
pub async fn redeliver(
    Shared(a): Shared<State>,
    h: RequestContext,
    Path((id, event)): Path<(String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "users")?;
    let event = event.parse::<i64>().map_err(|_| bad("Invalid event"))?;
    let mut tx = a.db.begin().await?;
    if !stored::redeliver(&mut tx, &t, &id, event).await? {
        return Err(Error(StatusCode::NOT_FOUND, "Event not found".into()));
    }
    tx.commit().await?;
    Ok(Json(json!({"queued":true})))
}
