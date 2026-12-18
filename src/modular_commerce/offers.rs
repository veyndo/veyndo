//! HTTP and MCP adapters for versioned offers, server-issued quotes and atomic acceptance.
use super::{App, RequestContext, apply_obligations, checked_lock, merchant};
use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::shop_scope::{channel, header, tenant, token};
use veyndo_core::{Error, Result, StatusCode, bad, conflict, uid};
use veyndo_host::composition::ModelLock;
use veyndo_host::plan::digest;
use veyndo_orders::domain::{
    commercial_quotes::{ChargePlan, OfferVersion},
    obligations::Obligation,
};
use veyndo_orders::store::{commerce_models, commercial_quotes as store};
use veyndo_pricing::{
    cart::Item,
    offer::{ChargeKind, CommitmentKind},
};
use veyndo_shop::types::cart::StoredCart;

pub(super) fn decode<T: DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|e| bad(e.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Selection {
    offer_id: String,
    offer_version: u32,
    quantity: u32,
    #[serde(default)]
    holds: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Accept {
    quote_id: String,
    idempotency_key: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Terms {
    offer: OfferVersion,
    offer_digest: String,
    quantity: u32,
    currency_scale: u8,
    #[serde(flatten)]
    plan: ChargePlan,
    holds: BTreeMap<String, String>,
    model_lock: ModelLock,
    actor: String,
    channel: String,
}

impl Terms {
    fn obligations(&self, tenant: &str, order_id: &str) -> Result<Vec<Obligation>> {
        let mut items = Vec::new();
        let mut holds = self.holds.clone();
        for line in &self.offer.lines {
            let mut reference = self.offer.reference(line);
            if let Some(id) = holds.remove(&line.entry) {
                if !matches!(line.commitment, CommitmentKind::ReserveWindow)
                    || !id.starts_with("hold_")
                    || id.contains(':')
                    || id.len() > 128
                {
                    return Err(bad("Invalid capacity hold selection"));
                }
                reference.subject.id = format!("alloc:{id}:{}", line.subject.id);
            }
            items.push(Item {
                id: line.subject.id.clone(),
                offer: Some(reference),
                quantity: self.quantity,
            });
        }
        if !holds.is_empty() {
            return Err(bad("Unknown capacity line"));
        }
        let mut obligations = Obligation::from_items(tenant, order_id, &items);
        obligations.sort_by(|x, y| x.subject.id.cmp(&y.subject.id));
        Ok(obligations)
    }
}

fn validate_binding(offer: &OfferVersion, lock: &ModelLock) -> Result<()> {
    for line in &offer.lines {
        let entry = lock
            .graph
            .entries
            .get(&line.entry)
            .ok_or_else(|| bad("Unknown model entry"))?;
        let expected = match line.commitment {
            CommitmentKind::ReserveWindow => "inventory.reservations",
            CommitmentKind::ProcessUsage => "pricing.quote",
            _ => "orders.fulfilment",
        };
        if entry.capability != expected {
            return Err(bad("Commitment incompatible with model entry"));
        }
        if let Some(bindings) = lock.graph.parameter_bindings.get(&entry.namespace) {
            for (name, value) in bindings {
                let path = if entry.namespace.is_empty() {
                    name.clone()
                } else {
                    format!("{}::{name}", entry.namespace)
                };
                let unit = lock
                    .graph
                    .parameter_specs
                    .get(&path)
                    .and_then(|s| s.unit.as_deref());
                if unit == Some("calendar_period")
                    && !matches!(&line.charge,ChargeKind::Recurring{period,..} if value.as_str()==Some(period.as_str()))
                {
                    return Err(conflict("Charge period differs from the locked model"));
                }
                if name == "grossMinor" && value.as_i64() != Some(line.gross_minor) {
                    return Err(conflict("Price differs from the locked model"));
                }
            }
        }
        if let ChargeKind::Metered { unit, .. } = &line.charge
            && entry.unit.as_ref() != Some(unit)
        {
            return Err(conflict("Meter unit differs from model"));
        }
    }
    Ok(())
}

pub(super) async fn publish_offer(
    a: &App,
    h: &RequestContext,
    t: &str,
    offer: OfferVersion,
) -> Result<Value> {
    offer.validate(t)?;
    let (settings, _) = veyndo_shop::service::read_cache::settings(a, t, channel(h)).await?;
    let scale = settings.currencies.selected(&offer.currency)?.scale;
    offer.rate(1, scale)?;
    let mut tx = a.core.db.begin().await?;
    let lock = checked_lock(
        &mut tx,
        t,
        &offer.model_id,
        &offer.model_version,
        &offer.compiled_digest,
    )
    .await?;
    lock.verify(crate::project::active_project(h)?)
        .map_err(|e| conflict(&e))?;
    validate_binding(&offer, &lock)?;
    let terms = json!({"offer":offer,"currencyScale":scale});
    let digest = digest(&terms);
    store::publish_offer(&mut tx, t, &offer, &digest, &terms).await?;
    tx.commit().await?;
    Ok(json!({"offerId":offer.offer_id,"offerVersion":offer.offer_version,"digest":digest}))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Published {
    offer: OfferVersion,
    currency_scale: u8,
}

pub(super) async fn issue_quote(
    a: &App,
    h: &RequestContext,
    t: &str,
    actor: String,
    selection: Selection,
) -> Result<Value> {
    use sqlx::Acquire;
    let mut tx = a.core.db.begin().await?;
    let stored = store::offer(
        &mut tx,
        t,
        &selection.offer_id,
        selection.offer_version.into(),
    )
    .await?
    .ok_or_else(|| Error(StatusCode::NOT_FOUND, "Unknown offer version".into()))?;
    if digest(&stored.terms) != stored.digest {
        return Err(conflict("Offer integrity mismatch"));
    }
    let Published {
        offer,
        currency_scale,
    } = decode(stored.terms)?;
    let lock = checked_lock(
        &mut tx,
        t,
        &offer.model_id,
        &offer.model_version,
        &offer.compiled_digest,
    )
    .await?;
    lock.verify(crate::project::active_project(h)?)
        .map_err(|e| conflict(&e))?;
    validate_binding(&offer, &lock)?;
    let terms = Terms {
        plan: offer.rate(selection.quantity, currency_scale)?,
        offer,
        offer_digest: stored.digest,
        quantity: selection.quantity,
        currency_scale,
        holds: selection.holds,
        model_lock: lock,
        actor: actor.clone(),
        channel: channel(h).into(),
    };
    // Run the same reservation logic in a savepoint. This is only an availability
    // check; acceptance must re-acquire capacity and may lose a race.
    let mut probe = tx.begin().await?;
    let probe_id = uid();
    let obligations = terms.obligations(t, &probe_id)?;
    apply_obligations(&mut probe, t, &probe_id, &actor, &obligations, false, true).await?;
    probe.rollback().await?;
    let now = store::now(&mut tx).await?;
    let expires_at = terms
        .offer
        .lines
        .iter()
        .filter_map(|line| line.term.map(|w| w.end_epoch_secs))
        .fold(now + terms.offer.ttl_seconds, i64::min);
    if expires_at <= now {
        return Err(conflict("Offer term expired"));
    }
    let quote_id = uid();
    let snapshot = json!(terms);
    let digest = digest(&(t, &quote_id, &actor, expires_at, &snapshot));
    let quote = store::Quote {
        quote_id,
        digest,
        terms: snapshot,
        expires_at,
    };
    store::save_quote(&mut tx, t, &actor, &terms.offer, &quote).await?;
    tx.commit().await?;
    Ok(
        json!({"quoteId":quote.quote_id,"digest":quote.digest,"terms":quote.terms,"expiresAt":quote.expires_at}),
    )
}

pub(super) fn merchant_actor(h: &RequestContext) -> Result<String> {
    let p = &h.principal;
    if p.user.is_none() && p.app.is_none() && p.agent_key.is_none() {
        return Err(bad("Principal required"));
    }
    Ok(format!(
        "merchant:{}",
        digest(&(
            &p.user,
            &p.app,
            &p.agent_key,
            p.personal_session,
            channel(h)
        ))
    ))
}

fn buyer_actor(h: &RequestContext, cart: Option<&StoredCart>) -> Result<String> {
    if header(h, "x-rac-channel-preview").is_some()
        || h.agent_purchase.is_some()
        || h.agent_link.is_some()
    {
        return Err(bad("Quote requires direct buyer authority"));
    }
    if let Some(c) = cart {
        veyndo_shop::domain::cart_admission::request(h, c)?;
        if c.status != "open"
            || c.data.company.is_some()
            || c.data.pos_actor.is_some()
            || c.data.admin_actor.is_some()
        {
            return Err(conflict("Expected an open direct buyer cart"));
        }
        Ok(format!(
            "cart:{}",
            digest(&(
                &c.tenant,
                &c.id,
                &c.token,
                c.revision,
                &c.data.customer_id,
                &c.data.sales_channel
            ))
        ))
    } else {
        let bearer = header(h, "x-commerce-buyer-token")
            .filter(|s| (32..=128).contains(&s.len()))
            .ok_or_else(|| bad("Buyer context required"))?;
        Ok(format!(
            "buyer:{}",
            digest(&(tenant(h)?, channel(h), bearer))
        ))
    }
}

struct NativePurchase<'a> {
    order_id: &'a str,
    currency: &'a str,
    physical: Vec<Obligation>,
}

async fn accept(
    tx: &mut sqlx::PgConnection,
    h: &RequestContext,
    t: &str,
    actor: String,
    req: Accept,
    purchase: Option<NativePurchase<'_>>,
) -> Result<Value> {
    if !(8..=128).contains(&req.idempotency_key.len()) {
        return Err(bad("Invalid idempotency key"));
    }
    let q = store::lock_quote(tx, t, &actor, &req.quote_id).await?;
    if let Some(receipt) = store::replay(tx, t, &actor, &req.quote_id, &req.idempotency_key).await?
    {
        if purchase.is_some() {
            return Err(conflict("Quote already accepted"));
        }
        return Ok(receipt);
    }
    if q.expires_at <= store::now(tx).await?
        || digest(&(t, &q.quote_id, &actor, q.expires_at, &q.terms)) != q.digest
    {
        return Err(conflict("Expired or altered quote"));
    }
    let terms: Terms = decode(q.terms.clone())?;
    let offer = &terms.offer;
    let lock = checked_lock(
        tx,
        t,
        &offer.model_id,
        &offer.model_version,
        &offer.compiled_digest,
    )
    .await?;
    lock.verify(crate::project::active_project(h)?)
        .map_err(|e| conflict(&e))?;
    if digest(&lock) != digest(&terms.model_lock)
        || terms.actor != actor
        || terms.channel != channel(h)
    {
        return Err(conflict("Quote binding mismatch"));
    }
    let order_id = purchase
        .as_ref()
        .map(|p| p.order_id.to_owned())
        .unwrap_or_else(uid);
    let mut obligations = terms.obligations(t, &order_id)?;
    if let Some(native) = purchase {
        if offer.currency != native.currency || terms.plan.due_now_minor != 0 {
            return Err(conflict(
                "Mixed cart requires matching currency and separately due future charges",
            ));
        }
        if obligations
            .iter()
            .any(|o| native.physical.iter().any(|p| p.line_id == o.line_id))
        {
            return Err(conflict("Overlapping native and offer line identifiers"));
        }
        obligations.extend(native.physical);
    }
    let records = apply_obligations(
        tx,
        t,
        &order_id,
        &actor,
        &obligations,
        terms.plan.due_now_minor == 0,
        false,
    )
    .await?;
    let agreement_id = format!("agr_{order_id}");
    let agreement = commerce_models::bind_agreement(
        tx,
        t,
        &agreement_id,
        &offer.model_id,
        &offer.model_version,
        &offer.compiled_digest,
        &json!(lock.providers()),
        &json!(obligations),
        obligations.len() as i64,
    )
    .await?;
    let receipt = json!({"agreementId":agreement_id,"quoteId":q.quote_id,"quoteDigest":q.digest,"terms":q.terms,
        "records":records,"obligations":agreement.obligations,"orderId":order_id});
    store::accept(
        tx,
        t,
        &actor,
        &req.quote_id,
        &req.idempotency_key,
        &agreement_id,
        &receipt,
    )
    .await?;
    Ok(receipt)
}

pub(super) async fn merchant_accept(
    a: &App,
    h: &RequestContext,
    t: &str,
    req: Accept,
) -> Result<Value> {
    let mut tx = a.core.db.begin().await?;
    let receipt = accept(&mut tx, h, t, merchant_actor(h)?, req, None).await?;
    tx.commit().await?;
    Ok(receipt)
}

pub(super) async fn publish_offer_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<OfferVersion>,
) -> Result<Json<Value>> {
    Ok(Json(publish_offer(&a, &h, &merchant(&a, &h)?, req).await?))
}
pub(super) async fn quote_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Selection>,
) -> Result<Json<Value>> {
    Ok(Json(
        issue_quote(&a, &h, &merchant(&a, &h)?, merchant_actor(&h)?, req).await?,
    ))
}
pub(super) async fn accept_quote_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Accept>,
) -> Result<Json<Value>> {
    Ok(Json(
        merchant_accept(&a, &h, &merchant(&a, &h)?, req).await?,
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OfferFilter {
    profile_id: String,
}
pub(super) async fn list_offers_http(
    State(a): State<App>,
    h: RequestContext,
    Query(req): Query<OfferFilter>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let offers = store::listed(&mut tx, &t, &req.profile_id).await?;
    tx.commit().await?;
    let offers = offers
        .into_iter()
        .map(|o| decode::<Published>(o.terms).map(|p| p.offer))
        .collect::<Result<Vec<_>>>()?;
    Ok(Json(json!({"offers":offers})))
}
pub(super) async fn store_quote_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Selection>,
) -> Result<Json<Value>> {
    let cart = if token(&h).is_ok() {
        Some(crate::cart_storage::load_cart(&a, &h).await?)
    } else {
        None
    };
    Ok(Json(
        issue_quote(&a, &h, &tenant(&h)?, buyer_actor(&h, cart.as_ref())?, req).await?,
    ))
}
pub(super) async fn store_accept_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Accept>,
) -> Result<Json<Value>> {
    let t = tenant(&h)?;
    let mut tx = a.core.db.begin().await?;
    let cart = if let Ok(token) = token(&h) {
        Some(
            veyndo_checkout::store::carts::lock_by_token(&mut tx, &t, token)
                .await?
                .ok_or_else(|| bad("Unknown cart"))?
                .into_cart()?,
        )
    } else {
        None
    };
    let receipt = accept(&mut tx, &h, &t, buyer_actor(&h, cart.as_ref())?, req, None).await?;
    tx.commit().await?;
    Ok(Json(receipt))
}

pub(crate) async fn bind_checkout_obligations(
    tx: &mut sqlx::PgConnection,
    cart: &StoredCart,
    h: &RequestContext,
    order: &mut Value,
) -> Result<()> {
    let Some(id) = header(h, "x-commerce-quote-id") else {
        return Ok(());
    };
    #[derive(Deserialize)]
    struct Order {
        id: String,
        money: veyndo_pricing::money::Money,
        obligations: Vec<Obligation>,
    }
    let native: Order = decode(order.clone())?;
    let purchase = NativePurchase {
        order_id: &native.id,
        currency: native.money.currency().code(),
        physical: native.obligations,
    };
    let req = Accept {
        quote_id: id.into(),
        idempotency_key: header(h, "idempotency-key")
            .ok_or_else(|| bad("Idempotency key required"))?
            .into(),
    };
    let receipt = accept(
        tx,
        h,
        &cart.tenant,
        buyer_actor(h, Some(cart))?,
        req,
        Some(purchase),
    )
    .await?;
    veyndo_core::document::merge(
        order,
        json!({"modularCommerce":receipt,"obligations":receipt.get("obligations")}),
    )
}

pub(super) async fn store_receipt_http(
    State(a): State<App>,
    h: RequestContext,
    Json(req): Json<Accept>,
) -> Result<Json<Value>> {
    let cart = if token(&h).is_ok() {
        Some(crate::cart_storage::load_cart(&a, &h).await?)
    } else {
        None
    };
    let mut tx = a.core.db.begin().await?;
    let receipt = store::replay(
        &mut tx,
        &tenant(&h)?,
        &buyer_actor(&h, cart.as_ref())?,
        &req.quote_id,
        &req.idempotency_key,
    )
    .await?
    .ok_or_else(|| Error(StatusCode::NOT_FOUND, "No receipt".into()))?;
    tx.commit().await?;
    Ok(Json(receipt))
}
