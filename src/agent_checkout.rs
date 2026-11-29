//! Shared glue of the agent purchase protocols (ACP, UCP): verify the agent's signature, find a payment method that charges its credential, set the native checkout selection and place the order through the native checkout with the purchase presented to the payments owner. No business rule lives here.
use crate::capabilities;
use crate::cart_mutation::Edits;
use crate::cart_price::cart_json;
use crate::cart_storage::load_cart;
use crate::foundation::App;
use crate::order_checkout::checkout;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use veyndo_core::agent_purchase::{AgentIdentity, AgentPurchase};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad};
use veyndo_shop::types::cart::StoredCart;

/// Verifies an RFC 9421 agent signature (Visa TAP and other registered schemes); `None` without a signature.
pub(crate) async fn identify(
    a: &App,
    h: &RequestContext,
    path: &str,
    method: &str,
) -> Result<Option<AgentIdentity>> {
    veyndo_identity::service::agent_identity::identify(&a.core, h, path, method).await
}

/// The native payment method of this channel whose provider charges credentials of `kind`.
pub(crate) async fn credential_method(
    a: &App,
    h: &RequestContext,
    kind: &str,
) -> Result<Option<(String, String, String)>> {
    let tenant = veyndo_core::shop_scope::tenant(h)?;
    let channel = veyndo_core::shop_scope::channel(h);
    let methods =
        veyndo_payments::store::provider_registry::credential_methods(&a.core, &tenant, channel)
            .await?;
    let options = veyndo_checkout::service::checkout_options::options(
        &a.core,
        &crate::cart_price::Quotes(a),
        h,
    )
    .await?;
    let listed: Options = view(&options);
    Ok(listed.payments.into_iter().find_map(|p| {
        let m = methods.iter().find(|m| {
            Some(&m.provider) == p.provider.as_ref()
                && Some(&m.method) == p.provider_method.as_ref()
                && m.credential_kinds.iter().any(|k| k == kind)
        })?;
        Some((p.id, m.provider.clone(), m.method.clone()))
    }))
}

/// The payment methods of the checkout options.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Options {
    #[serde(deserialize_with = "lenient")]
    payments: Vec<OptionPayment>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OptionPayment {
    id: String,
    provider: Option<String>,
    provider_method: Option<String>,
}

/// The native checkout selection fields an agent protocol may set; absent fields stay as they are.
#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectionPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub customer_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_address: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shipping_method_id: Option<String>,
}

/// The selection fields a patch may depend on.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct CurrentSelection {
    pub customer_email: Option<String>,
}

/// The current native selection of a cart's projection.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Projected {
    checkout: Value,
}

/// The cart's current checkout contact.
pub(crate) async fn current(a: &App, c: &StoredCart) -> Result<CurrentSelection> {
    Ok(view(&view::<Projected>(&cart_json(a, c).await?).checkout))
}

/// Changes the native checkout selection of the cart through the native selection owner.
pub(crate) async fn select(
    a: &App,
    h: &RequestContext,
    c: &StoredCart,
    patch: &SelectionPatch,
) -> Result<StoredCart> {
    let mut selection = view::<Projected>(&cart_json(a, c).await?).checkout;
    if !selection.is_object() {
        selection = serde_json::json!({});
    }
    let before = selection.clone();
    merge(&mut selection, patch)?;
    if selection == before {
        // An unchanged selection keeps the cart revision, so an approval for this revision stays valid.
        return Ok(c.clone());
    }
    let edits = Edits::new(a, None, None);
    veyndo_checkout::store::cart_selection::select(
        &a.core,
        &edits,
        h,
        &serde_json::json!({"revision":c.revision,"checkout":selection}),
    )
    .await?;
    load_cart(a, h).await
}

/// The quoted total the purchase is judged at.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Quoted {
    #[serde(deserialize_with = "lenient")]
    price: QuotedPrice,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuotedPrice {
    total_minor: Value,
    currency: Option<String>,
}

/// The operations graph marks the native purchase as needing a person's approval (high risk or irreversible).
pub(crate) fn purchase(
    protocol: &'static str,
    agent: Option<AgentIdentity>,
) -> AgentPurchase {
    AgentPurchase {
        protocol,
        agent,
        operation_requires_approval: capabilities::requires_approval("checkout.complete"),
        ..AgentPurchase::default()
    }
}

/// Places the order of the request's cart as an agent purchase: the payments owner's preflight may record an approval request; the native checkout then admits, binds and commits.
pub(crate) async fn place(
    a: &App,
    h: &RequestContext,
    p: AgentPurchase,
    key: &str,
) -> Result<Value> {
    let c = load_cart(a, h).await?;
    let quoted: Quoted = view(&cart_json(a, &c).await?);
    let minor = quoted
        .price
        .total_minor
        .as_str()
        .and_then(|v| v.parse::<i64>().ok())
        .ok_or(bad("Cart total unavailable"))?;
    let currency = quoted.price.currency.unwrap_or_else(|| "EUR".into());
    let mut h = h.clone();
    h.agent_purchase = Some(p);
    if c.status == "open" {
        let products: Vec<String> = c.data.items.iter().map(|i| i.id.clone()).collect();
        let mut tx = a.core.db.begin().await?;
        let categories =
            veyndo_catalog::store::categories::of_products(&mut tx, &c.tenant, &products).await?;
        let refusal = veyndo_payments::service::agent_payments::preflight(
            &mut tx,
            &h,
            &c,
            (minor, &currency),
            &categories,
        )
        .await?;
        tx.commit().await?;
        if let Some(e) = refusal {
            return Err(e);
        }
    }
    checkout(a, &h, key).await
}
