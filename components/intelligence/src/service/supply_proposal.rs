//! Reorder proposals: a signed offer from the supplier shop's public checkout on this installation, checked against the ceiling; approval hands over to that checkout and orders nothing.
//! Everything at the supplier runs in the supplier's own database scope, as a visitor of its open storefront; the link and the ceiling stay in the scope of the buying shop.
use crate::service::signed_offer;
use crate::store::product_reads::stock as product_stock;
use crate::types::events::ReorderApproved;
use axum::Json;
use axum::extract::State as Shared;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::future::Future;
use veyndo_checkout::http::handoff;
use veyndo_checkout::store::cart_create::new_cart_context;
use veyndo_core::document::{lenient, lenient_list, merge, view};
use veyndo_core::shop_scope::{channel, header};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict, uid};
use veyndo_identity::{merchant, permit};
use veyndo_inventory::domain::{reorder, supply};
use veyndo_marketing::service::channel_access;
use veyndo_pricing::types::currency::scale;
use veyndo_runtime::tenant_scope::{Scope, scoped};
use veyndo_shop::ports::Carts;
use veyndo_shop::service::availability;
use veyndo_shop::service::read_cache::settings;
use veyndo_shop::store::access_snapshot;
use veyndo_shop::types::cart::Item;

/// The storefront request a visitor fills a basket with.
const BASKET: (&str, &str) = ("/store-api/checkout/cart", "POST");

/// A guest at the supplier shop, exactly as any visitor: no merchant authority crosses the shop boundary.
fn guest(shop: &str, token: Option<&str>) -> Result<RequestContext> {
    let mut h = RequestContext::new();
    h.insert(
        "x-tenant",
        shop.parse().map_err(|_| bad("Invalid supplier shop"))?,
    );
    if let Some(token) = token {
        h.insert(
            "sw-context-token",
            token.parse().map_err(|_| bad("Invalid supplier cart"))?,
        );
    }
    Ok(h)
}

/// Lets a visitor into the supplier's storefront by the rules of its front door: no private sandbox, an open shop and a
/// public sales channel.
async fn admitted(a: &State, shop: &str) -> Result<()> {
    let mut visitor = guest(shop, None)?;
    let access = access_snapshot::load(a, None, shop, channel(&visitor)).await?;
    if access.parent.is_some() {
        return Err(Error(
            StatusCode::UNAUTHORIZED,
            "Merchant login required".into(),
        ));
    }
    visitor.access = Some(access);
    let (path, method) = BASKET;
    availability::admit(a, &visitor, path, method).await?;
    channel_access::admit(a, &visitor, path, method, None).await?;
    Ok(())
}

/// Runs a visit at the supplier in the supplier's scope, so it reads and writes what a visitor there does and nothing
/// of the buying shop.
async fn at_supplier<T>(
    a: &State,
    shop: &str,
    visit: impl Future<Output = Result<T>>,
) -> Result<T> {
    scoped(Scope::Tenant(shop.into()), async {
        admitted(a, shop).await?;
        visit.await
    })
    .await
}

/// The signed offer of the supplier for one link; a shop never buys from itself.
async fn offer(a: &State, carts: &dyn Carts, buyer: &str, link: &supply::Link) -> Result<Value> {
    if link.supplier_shop == buyer {
        return Err(bad("A shop cannot be its own supplier"));
    }
    at_supplier(a, &link.supplier_shop, quoted(a, carts, link)).await
}

/// A fresh guest cart at the supplier holding the reorder quantity, and its signed offer.
async fn quoted(a: &State, carts: &dyn Carts, link: &supply::Link) -> Result<Value> {
    let visitor = guest(&link.supplier_shop, None)?;
    let cart = new_cart_context(a, &visitor, &format!("supply-{}", uid()), "mcp").await?;
    let holder = guest(&link.supplier_shop, Some(&cart.token))?;
    let revision = carts.load(&holder).await?.revision;
    let quantity =
        u32::try_from(link.reorder_quantity).map_err(|_| bad("Invalid reorder quantity"))?;
    let replaced = carts
        .replace(
            &holder,
            vec![Item {
                id: link.supplier_product_id.clone(),
                quantity,
                offer: None,
            }],
            Some(revision),
        )
        .await?;
    let quote = carts.view(&replaced).await?;
    let signed = signed_offer::issue(carts, &holder).await?;
    let stock = view::<Quote>(&quote)
        .line_items
        .first()
        .and_then(|l| l.stock)
        .unwrap_or(0);
    let signed: SignedOffer = view(&signed);
    Ok(
        json!({"cartToken":cart.token,"payload":signed.payload,"payloadBase64":signed.payload_base64,"signature":signed.signature,"keyId":signed.key_id,
        "supplierStockEnough":stock >= i64::from(link.reorder_quantity)}),
    )
}

/// Every supplier link at or below its reorder point, with the supplier's signed offer and whether it fits the ceiling.
pub async fn propose(a: &State, carts: &dyn Carts, h: &RequestContext) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "catalog.read")?;
    permit(h, "settings.read")?;
    let (settings, revision) = settings(a, &t, "default").await?;
    let currency = settings.currencies.pricing_currency.clone();
    let scale = scale(&currency).ok_or(bad("Currency missing"))?;
    let ceiling = settings.supply.max_order_minor;
    let (mut lines, mut sufficient) = (Vec::new(), 0);
    for link in settings.supply.links.iter().take(50) {
        let row = product_stock(&a.db, &t, &link.product_id).await?;
        let Some(row) = row else {
            lines.push(json!({"productId":link.product_id,"supplierShop":link.supplier_shop,"error":"product_missing"}));
            continue;
        };
        let stock = row.stock;
        if stock > link.reorder_point {
            sufficient += 1;
            continue;
        }
        let mut line = json!({"productId":link.product_id,"name":row.name,"stock":stock,"reorderPoint":link.reorder_point,
            "quantity":link.reorder_quantity,"supplierShop":link.supplier_shop,"supplierProductId":link.supplier_product_id});
        match offer(a, carts, &t, link).await {
            Ok(found) => {
                let terms = view::<SignedOffer>(&found).payload;
                let terms = view::<OfferTerms>(&terms);
                let total = terms
                    .total_minor
                    .as_deref()
                    .and_then(|v| v.parse::<u64>().ok());
                let same = terms.currency.as_deref() == Some(currency.as_str());
                merge(
                    &mut line,
                    json!({"offer":found,"sameCurrency":same,"withinCeiling":reorder::within_ceiling(same, total, ceiling)}),
                )?;
            }
            Err(e) => {
                merge(
                    &mut line,
                    json!({"error":"supplier_refused","detail":e.1.chars().take(200).collect::<String>()}),
                )?;
            }
        }
        lines.push(line);
    }
    Ok(
        json!({"lines":lines,"sufficient":sufficient,"links":settings.supply.links.len(),"maxOrderMinor":ceiling,"currency":currency,"scale":scale,
        "settingsRevision":revision,"network":"same-installation","orders":"none"}),
    )
}

/// Approval re-checks the signed offer and the ceiling, then issues the supplier's own single-use checkout link.
/// An approved signed supply proposal and the cart it was made for.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SignedSupply {
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    product_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    payload_base64: Option<String>,
    #[serde(deserialize_with = "lenient")]
    signature: Option<String>,
    #[serde(deserialize_with = "lenient")]
    cart_token: Option<String>,
}

pub async fn approve(a: &State, carts: &dyn Carts, h: &RequestContext, v: &Value) -> Result<Value> {
    let t = merchant(h)?;
    permit(h, "settings.write")?;
    permit(h, "catalog.read")?;
    let input: SignedSupply = view(v);
    if input.approve != Some(true) {
        return Err(bad("Explicit approve=true required"));
    }
    let (Some(product), Some(encoded), Some(signature), Some(token)) = (
        input.product_id.as_deref(),
        input.payload_base64.as_deref(),
        input.signature.as_deref(),
        input.cart_token.as_deref(),
    ) else {
        return Err(bad(
            "productId, payloadBase64, signature and cartToken required",
        ));
    };
    let (settings, _) = settings(a, &t, "default").await?;
    let link = settings
        .supply
        .links
        .iter()
        .find(|l| l.product_id == product)
        .ok_or(bad("No supplier link for this product"))?;
    let ceiling = settings
        .supply
        .max_order_minor
        .ok_or(conflict("Set a ceiling per reorder before approving one"))?;
    let holder = guest(&link.supplier_shop, Some(token))?;
    let shown = json!({"payloadBase64":encoded,"signature":signature});
    let checked = at_supplier(
        a,
        &link.supplier_shop,
        signed_offer::verify(carts, &holder, &shown),
    )
    .await?;
    if view::<Verification>(&checked).honoured != true {
        return Err(conflict(
            "The supplier's offer is no longer valid; request a new proposal",
        ));
    }
    let signed: Value = URL_SAFE_NO_PAD
        .decode(encoded)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or(bad("Invalid offer"))?;
    let total = reorder::admit(
        &signed,
        link,
        &settings.currencies.pricing_currency,
        ceiling,
    )?;
    let ask = json!({"revision":view::<OfferPayload>(&signed).cart_revision});
    let handoff = at_supplier(
        a,
        &link.supplier_shop,
        handoff::issue(Shared(a.clone()), holder, Json(ask)),
    )
    .await?
    .0;
    let handoff: Handoff = view(&handoff);
    let offer: OfferPayload = view(&signed);
    let approved = ReorderApproved {
        product_id: product,
        supplier_shop: &link.supplier_shop,
        quantity: link.reorder_quantity,
        total_minor: total.to_string(),
        currency: offer.currency.as_str(),
        actor: header(h, "x-rac-user"),
    };
    veyndo_core::events::emit(&a.db, &t, &approved).await?;
    Ok(
        json!({"approved":true,"ordered":false,"supplierShop":link.supplier_shop,"checkoutPath":handoff.checkout_path,"expiresInSeconds":handoff.expires_in_seconds,"totalMinor":total.to_string()}),
    )
}

/// The supplier's quote of the reorder cart.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Quote {
    #[serde(deserialize_with = "lenient_list")]
    line_items: Vec<QuoteLine>,
}

/// The supplier stock of a quoted line.
#[derive(Deserialize, Default)]
#[serde(default)]
struct QuoteLine {
    #[serde(deserialize_with = "lenient")]
    stock: Option<i64>,
}

/// A signed supplier offer.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SignedOffer {
    payload: Value,
    payload_base64: Value,
    signature: Value,
    key_id: Value,
}

/// The offer terms a proposal compares with its ceiling.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OfferTerms {
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
}

/// Whether the supplier still honours an offer.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Verification {
    honoured: Value,
}

/// The decoded offer payload an approval binds to.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OfferPayload {
    cart_revision: Value,
    currency: Value,
}

/// The checkout handoff the supplier issued.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Handoff {
    checkout_path: Value,
    expires_in_seconds: Value,
}
