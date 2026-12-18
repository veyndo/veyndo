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
    /// The private quote contains the complete compiled model and principal for acceptance.
    /// Only the agreed commercial details and their model digest belong in a public receipt.
    fn public(&self) -> Value {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct PublicTerms<'a> {
            offer: &'a OfferVersion,
            offer_digest: &'a str,
            quantity: u32,
            currency_scale: u8,
            channel: &'a str,
            model_lock: Value,
            #[serde(flatten)]
            plan: &'a ChargePlan,
        }
        json!(PublicTerms {
            offer: &self.offer,
            offer_digest: &self.offer_digest,
            quantity: self.quantity,
            currency_scale: self.currency_scale,
            channel: &self.channel,
            model_lock: json!({"digest":self.model_lock.graph.digest}),
            plan: &self.plan,
        })
    }

    /// Reservation and hold attachment both retain the pool lock until this transaction ends.
    async fn verify_pool_units(&self, tx: &mut sqlx::PgConnection, tenant: &str) -> Result<()> {
        for line in &self.offer.lines {
            if line.subject.source == "inventory"
                && let Some(unit) = self
                    .model_lock
                    .graph
                    .entries
                    .get(&line.entry)
                    .and_then(|entry| entry.unit.as_ref())
                && super::cap_store::pool(tx, tenant, &line.subject.id)
                    .await?
                    .is_none_or(|pool| pool.unit != *unit)
            {
                return Err(conflict("Capacity unit differs from model"));
            }
        }
        Ok(())
    }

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

fn validate_binding(h: &RequestContext, offer: &OfferVersion, lock: &ModelLock) -> Result<()> {
    for line in &offer.lines {
        if !lock.graph.exports.contains(&line.entry) {
            return Err(conflict("Offer entry is not exported by the model"));
        }
        let entry = lock
            .graph
            .entries
            .get(&line.entry)
            .ok_or_else(|| bad("Unknown model entry"))?;
        if matches!(line.commitment, CommitmentKind::ReserveWindow)
            && line.subject.source != "inventory"
        {
            return Err(bad("Capacity reservation requires an inventory resource"));
        }
        if line.subject.source == "inventory" {
            crate::project::require(h, "inventory")?;
            if !lock
                .graph
                .entries
                .values()
                .any(|e| e.capability == "inventory.reservations")
            {
                return Err(conflict("Native inventory must be pinned in the model"));
            }
        }
        let expected = match line.commitment {
            CommitmentKind::ReserveWindow => "inventory.reservations",
            CommitmentKind::ProcessUsage => "pricing.quote",
            _ => "orders.fulfilment",
        };
        if entry.capability != expected {
            return Err(bad("Commitment incompatible with model entry"));
        }
        for (namespace, bindings) in &lock.graph.parameter_bindings {
            if !namespace.is_empty()
                && *namespace != entry.namespace
                && !entry.namespace.starts_with(&format!("{namespace}::"))
            {
                continue;
            }
            for (name, value) in bindings {
                let path = if namespace.is_empty() {
                    name.clone()
                } else {
                    format!("{namespace}::{name}")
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
    validate_binding(h, &offer, &lock)?;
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
    QuoteActor { actor, holder }: QuoteActor,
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
    validate_binding(h, &offer, &lock)?;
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
    apply_obligations(&mut probe, t, &probe_id, &holder, &obligations, false, true).await?;
    terms.verify_pool_units(&mut probe, t).await?;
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
        json!({"quoteId":quote.quote_id,"digest":quote.digest,"terms":terms.public(),"expiresAt":quote.expires_at}),
    )
}

/// Quote authority is revision-bound. Resource ownership must survive a completed cart.
pub(super) struct QuoteActor {
    actor: String,
    holder: String,
}

pub(super) fn merchant_actor(h: &RequestContext) -> Result<QuoteActor> {
    let p = &h.principal;
    if p.user.is_none() && p.app.is_none() && p.agent_key.is_none() {
        return Err(bad("Principal required"));
    }
    let integration = if !p.personal_session && p.agent_key.is_none() {
        let token = header(h, "authorization")
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or_else(|| bad("Missing integration credential"))?;
        Some(veyndo_core::hash(token))
    } else {
        None
    };
    let actor = format!(
        "merchant:{}",
        digest(&(
            &p.user,
            &p.app,
            &p.agent_key,
            p.personal_session,
            integration,
            channel(h)
        ))
    );
    Ok(QuoteActor {
        holder: actor.clone(),
        actor,
    })
}

fn direct_holder(
    h: &RequestContext,
    cart: Option<&StoredCart>,
    completed_read: bool,
) -> Result<String> {
    if header(h, "x-rac-channel-preview").is_some()
        || h.agent_purchase.is_some()
        || h.agent_link.is_some()
    {
        return Err(bad("Quote requires direct buyer authority"));
    }
    if let Some(c) = cart {
        veyndo_shop::domain::cart_admission::request(h, c)?;
        if !(c.status == "open" || completed_read && c.status == "completed")
            || c.data.company.is_some()
            || c.data.pos_actor.is_some()
            || c.data.admin_actor.is_some()
        {
            return Err(conflict("Expected an open direct buyer cart"));
        }
        Ok(format!(
            "cart-holder:{}",
            digest(&(
                &c.tenant,
                &c.id,
                &c.token,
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

fn buyer_actor(h: &RequestContext, cart: Option<&StoredCart>) -> Result<QuoteActor> {
    let holder = direct_holder(h, cart, false)?;
    let actor = match cart {
        Some(c) => format!("cart:{}", digest(&(&holder, c.revision))),
        None => holder.clone(),
    };
    Ok(QuoteActor { actor, holder })
}

async fn buyer_cart(a: &App, h: &RequestContext) -> Result<Option<StoredCart>> {
    if token(h).is_ok() {
        Ok(Some(crate::cart_storage::load_cart(a, h).await?))
    } else {
        Ok(None)
    }
}

async fn quote_actor(a: &App, h: &RequestContext) -> Result<QuoteActor> {
    buyer_actor(h, buyer_cart(a, h).await?.as_ref())
}

pub(super) async fn hold_actor(a: &App, h: &RequestContext) -> Result<String> {
    Ok(quote_actor(a, h).await?.holder)
}

pub(super) async fn entitlement_holder(a: &App, h: &RequestContext) -> Result<String> {
    direct_holder(h, buyer_cart(a, h).await?.as_ref(), true)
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
    QuoteActor { actor, holder }: QuoteActor,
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
    validate_binding(h, offer, &lock)?;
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
        &holder,
        &obligations,
        terms.plan.due_now_minor == 0,
        false,
    )
    .await?;
    terms.verify_pool_units(tx, t).await?;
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
    let receipt = json!({"agreementId":agreement_id,"quoteId":q.quote_id,"quoteDigest":q.digest,"terms":terms.public(),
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
    let Some(stored) = store::model(&mut tx, &t, &req.profile_id, None).await? else {
        return Ok(Json(json!({"offers":[]})));
    };
    let lock: ModelLock = decode(stored.model_lock)?;
    lock.verify(crate::project::active_project(&h)?)
        .map_err(|e| conflict(&e))?;
    let offers = store::listed(
        &mut tx,
        &t,
        &req.profile_id,
        &lock.graph.root_version,
        &lock.graph.digest,
    )
    .await?;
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
    let actor = quote_actor(&a, &h).await?;
    Ok(Json(issue_quote(&a, &h, &tenant(&h)?, actor, req).await?))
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
    let actor = quote_actor(&a, &h).await?.actor;
    let mut tx = a.core.db.begin().await?;
    let receipt = store::replay(
        &mut tx,
        &tenant(&h)?,
        &actor,
        &req.quote_id,
        &req.idempotency_key,
    )
    .await?
    .ok_or_else(|| Error(StatusCode::NOT_FOUND, "No receipt".into()))?;
    tx.commit().await?;
    Ok(Json(receipt))
}

/// A task may only publish, quote or accept offers pinned to the task's exact model.
/// The operation still owns input validation. Malformed arguments reach its needs-input path.
pub(super) async fn check_task_scope(
    a: &App,
    h: &RequestContext,
    profile: &super::BusinessModelProfile,
    operation: &str,
    input: &Value,
) -> Result<()> {
    let denied = || {
        Error(
            StatusCode::FORBIDDEN,
            "Offer unavailable for this task".into(),
        )
    };
    let t = tenant(h)?;
    let offer = match operation {
        "commerce.offers.list" => {
            if let Ok(filter) = OfferFilter::deserialize(input)
                && filter.profile_id != profile.id
            {
                return Err(denied());
            }
            return Ok(());
        }
        "commerce.offers.publish" => {
            let Ok(offer) = OfferVersion::deserialize(input) else {
                return Ok(());
            };
            offer
        }
        "commerce.offers.request" | "commerce.offers.quote" => {
            let Ok(s) = Selection::deserialize(input) else {
                return Ok(());
            };
            let mut tx = a.core.db.begin().await?;
            let stored = store::offer(&mut tx, &t, &s.offer_id, s.offer_version.into())
                .await?
                .ok_or_else(denied)?;
            tx.commit().await?;
            decode::<Published>(stored.terms)?.offer
        }
        "commerce.quotes.accept" | "commerce.quotes.confirm" | "commerce.quotes.receipt" => {
            let Ok(req) = Accept::deserialize(input) else {
                return Ok(());
            };
            let actor = if operation == "commerce.quotes.accept" {
                merchant_actor(h)?.actor
            } else {
                quote_actor(a, h).await?.actor
            };
            let mut tx = a.core.db.begin().await?;
            let quote = store::lock_quote(&mut tx, &t, &actor, &req.quote_id)
                .await
                .map_err(|e| {
                    if e.0 == StatusCode::CONFLICT {
                        denied()
                    } else {
                        e
                    }
                })?;
            tx.commit().await?;
            decode::<Terms>(quote.terms)?.offer
        }
        _ => return Ok(()),
    };
    if offer.model_id != profile.id
        || offer.model_version != profile.version
        || profile
            .parameters
            .get("compiledDigest")
            .and_then(Value::as_str)
            != Some(offer.compiled_digest.as_str())
    {
        return Err(denied());
    }
    Ok(())
}
