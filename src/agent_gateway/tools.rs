//! The gateway's MCP operations, aligned with OpenAI's commerce plugin guidance: a product lookup with price, availability and variants for a delivery country and postal code, a `continue_url` checkout handoff, and the linked shopper's order history, reorder and profile, each admitted only by the scope the shopper granted. They read through the existing catalog, checkout, order and account owners.
use crate::cart_mutation::set_items;
use crate::cart_price::cart_json;
use crate::cart_storage::load_cart;
use crate::foundation::App;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{channel, tenant};
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_customers::service::agent_links as links;
use veyndo_shop::domain::cart_lines::{self, EarlierLine, EarlierPart};
use veyndo_shop::types::cart::StoredCart;

/// The gateway's operations and their catalogue descriptions.
pub(crate) const CAPABILITIES: &[(&str, &str)] = &[
    (
        "catalog.lookup",
        "Look up one product for a delivery country and postal code: price, availability, variants and shipping",
    ),
    (
        "checkout.continue",
        "Hand the cart over to the shop's own checkout page with a single-use continue_url",
    ),
    (
        "account.orders",
        "Read the linked shopper's order history (needs the orders scope)",
    ),
    (
        "account.reorder",
        "Add an item of a past order to the shopper's cart at its current price (needs orders and cart)",
    ),
    (
        "account.profile",
        "Read the linked shopper's name, email and addresses (needs the profile scope)",
    ),
];

pub(crate) fn owns(name: &str) -> bool {
    CAPABILITIES.iter().any(|(n, _)| *n == name)
}

/// The scopes a gateway operation needs from the link; none for guest operations.
fn needs(name: &str) -> &'static [&'static str] {
    match name {
        "account.orders" => &["orders"],
        "account.reorder" => &["orders", "cart"],
        "account.profile" => &["profile"],
        _ => &[],
    }
}

/// A shopper operation admitted only under a link granting its scopes.
pub(crate) fn link_scoped(name: &str) -> bool {
    !needs(name).is_empty()
}

/// What a person decides in their account and no scope of a link hands over: the purchase of a colleague above the threshold of their unit.
const OF_A_PERSON: &str = "b2b.approval.decide";

/// Discovery and invocation admission: account operations need a link granting their scopes; a link without `purchase` hides checkout completion, and no link gives an approval.
pub(crate) fn visible(h: &RequestContext, name: &str) -> Option<bool> {
    if name == "checkout.complete"
        && let Some(link) = &h.agent_link
    {
        return Some(link.grants("purchase"));
    }
    if name == OF_A_PERSON && h.agent_link.is_some() {
        return Some(false);
    }
    if !owns(name) {
        return None;
    }
    let needed = needs(name);
    Some(
        !link_scoped(name)
            || h.agent_link
                .as_ref()
                .is_some_and(|l| needed.iter().all(|s| l.grants(s))),
    )
}

const CART_TOKEN: &str = r#"{"type":"string","maxLength":200,"description":"The cart token from cart.create, when the client cannot send the sw-context-token header"}"#;

/// Input contracts of the gateway's operations.
pub(crate) fn schema(name: &str) -> Option<Value> {
    let token: Value = serde_json::from_str(CART_TOKEN).expect("static schema");
    Some(match name {
        "catalog.lookup" => json!({"type":"object","properties":{
            "productId":{"type":"string","minLength":1,"maxLength":200},
            "country":{"type":"string","pattern":"^[A-Z]{2}$","description":"ISO 3166-1 alpha-2 delivery country"},
            "postalCode":{"type":"string","maxLength":16},
            "limit":{"type":"integer","minimum":1,"maximum":100}},
            "required":["productId"],"additionalProperties":false}),
        "checkout.continue" => {
            json!({"type":"object","properties":{"cartToken":token},"additionalProperties":false})
        }
        "account.orders" => json!({"type":"object","properties":{
            "after":{"type":"string","maxLength":200},
            "query":{"type":"string","maxLength":200,"description":"Only orders with an item whose name contains this text"}},
            "additionalProperties":false}),
        "account.reorder" => json!({"type":"object","properties":{
            "orderId":{"type":"string","minLength":1,"maxLength":200},
            "lineItemId":{"type":"string","maxLength":200},
            "quantity":{"type":"integer","minimum":1,"maximum":999},
            "cartToken":token},
            "required":["orderId"],"additionalProperties":false}),
        "account.profile" => json!({"type":"object","properties":{},"additionalProperties":false}),
        _ => return None,
    })
}

/// The cart token argument every cart tool also accepts.
pub(crate) fn cart_token_property() -> Value {
    serde_json::from_str(CART_TOKEN).expect("static schema")
}

/// The cart projection fields the gateway reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Quote {
    #[serde(deserialize_with = "lenient")]
    price: QuotePrice,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<QuoteLine>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuotePrice {
    total_minor: Value,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuoteLine {
    label: Value,
    quantity: Value,
    #[serde(deserialize_with = "lenient")]
    price: LinePrice,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LinePrice {
    total_price: Value,
}

/// The quoted total of a cart projection in minor units and its currency.
pub(super) fn total(quoted: &Value) -> Result<(i64, String)> {
    let q: Quote = view(quoted);
    let minor = q
        .price
        .total_minor
        .as_str()
        .and_then(|v| v.parse::<i64>().ok())
        .or_else(|| q.price.total_minor.as_i64())
        .ok_or(bad("Cart total unavailable"))?;
    Ok((minor, q.price.currency.unwrap_or_else(|| "EUR".into())))
}

/// The cart lines a shopper sees when asked to approve a purchase.
pub(crate) fn summary(quoted: &Value) -> Value {
    let q: Quote = view(quoted);
    json!(
        q.line_items
            .iter()
            .take(50)
            .map(
                |l| json!({"label":l.label,"quantity":l.quantity,"totalPrice":l.price.total_price})
            )
            .collect::<Vec<_>>()
    )
}

/// The order ID fields a checkout result may carry.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Placed {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    order: Named,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Named {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}

/// The order a checkout result names.
pub(crate) fn order_id(v: &Value) -> Option<String> {
    let p: Placed = view(v);
    p.order.id.or(p.order_id).or(p.id)
}

/// The lookup arguments.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Lookup {
    #[serde(deserialize_with = "lenient")]
    product_id: String,
    #[serde(deserialize_with = "lenient")]
    country: Option<String>,
    #[serde(deserialize_with = "lenient")]
    postal_code: Option<String>,
    #[serde(deserialize_with = "lenient")]
    limit: Option<u32>,
}

/// The product fields of the storefront detail the lookup reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ProductView {
    id: Value,
    product_number: Value,
    name: Value,
    description: Value,
    options: Value,
    price: Value,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    stock: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    extra: ProductExtra,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ProductExtra {
    #[serde(deserialize_with = "lenient")]
    digital: Option<bool>,
}

/// The storefront product detail the lookup reads.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Detail {
    #[serde(deserialize_with = "lenient")]
    product: ProductView,
    #[serde(deserialize_with = "lenient")]
    variants: Vec<ProductView>,
    #[serde(deserialize_with = "lenient")]
    currency_context: CurrencyContext,
    #[serde(deserialize_with = "lenient")]
    variants_pagination: Pagination,
    delivery: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CurrencyContext {
    #[serde(deserialize_with = "lenient")]
    code: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Pagination {
    #[serde(deserialize_with = "lenient")]
    has_more: bool,
}

/// A decimal amount string of a major-unit price, as the guidance's `price.amount` uses it.
fn decimal(v: &Value) -> Value {
    v.as_f64()
        .map(|p| json!(format!("{p:.2}")))
        .unwrap_or(Value::Null)
}

/// The availability status of a product for a delivery decision.
fn availability(p: &ProductView, deliverable: Option<bool>) -> &'static str {
    match (deliverable, p.stock) {
        (Some(false), _) => "unavailable_in_location",
        (_, None) => "unknown",
        (_, Some(s)) if s > 0 => "in_stock",
        _ => "out_of_stock",
    }
}

/// One product or variant in the lookup shape.
fn offer(p: &ProductView, currency: &str, deliverable: Option<bool>) -> Value {
    let status = availability(p, deliverable);
    json!({"productId":p.id,"sku":p.product_number,"title":p.name,"options":p.options,
        "price":{"amount":decimal(&p.price),"currency":p.currency.as_deref().unwrap_or(currency)},
        "availability":{"status":status},
        "checkoutable":status=="in_stock"})
}

async fn lookup(a: &App, h: &RequestContext, v: &Value) -> Result<Value> {
    let q: Lookup = view(v);
    let criteria = serde_json::from_value(json!({"limit":q.limit.unwrap_or(50)}))
        .map_err(|_| bad("Invalid variant criteria"))?;
    let Json(detail) = crate::commerce::product_detail(
        State(axum::extract::FromRef::from_ref(a)),
        h.clone(),
        Path(q.product_id.clone()),
        axum::extract::Query(criteria),
    )
    .await?;
    let detail: Detail = view(&detail);
    let t = tenant(h)?;
    let (config, _) = veyndo_shop::service::read_cache::settings(&a.core, &t, channel(h)).await?;
    let digital = detail.product.extra.digital == Some(true);
    let methods: Vec<&str> = match q.country.as_deref() {
        Some(country) => config
            .shipping
            .iter()
            .filter(|m| m.active && m.countries.iter().any(|c| c == country))
            .map(|m| m.id.as_str())
            .collect(),
        None => vec![],
    };
    let deliverable = q.country.as_deref().map(|country| {
        digital || config.countries.iter().any(|c| c == country) && !methods.is_empty()
    });
    let currency = detail
        .currency_context
        .code
        .clone()
        .or(detail.product.currency.clone())
        .unwrap_or_else(|| "EUR".into());
    let status = availability(&detail.product, deliverable);
    let basis = if q.country.is_some() {
        "shop_stock_and_country_delivery"
    } else {
        "shop_stock"
    };
    let message = q.postal_code.as_ref().map(|_| {
        "Availability is decided per delivery country; the postal code is not used for regional stock."
    });
    let p = &detail.product;
    Ok(
        json!({"productId":p.id,"sku":p.product_number,"title":p.name,"description":p.description,
        "options":p.options,
        "price":{"amount":decimal(&p.price),"currency":p.currency.as_deref().unwrap_or(&currency)},
        "availability":{"status":status,"basis":basis,"message":message},
        "checkoutable":status=="in_stock",
        "location":{"country":q.country,"postalCode":q.postal_code},
        "variants":detail.variants.iter().map(|v|offer(v,&currency,deliverable)).collect::<Vec<_>>(),
        "variantsComplete":!detail.variants_pagination.has_more,
        "fulfillment":[{"type":if digital {"digital"} else {"shipping"},"available":deliverable,
            "methods":methods,"estimatedDays":detail.delivery}],
        "checkedAt":chrono::Utc::now().timestamp()}),
    )
}

/// The handoff ticket fields.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Ticket {
    #[serde(deserialize_with = "lenient")]
    checkout_path: Option<String>,
    expires_in_seconds: Value,
}

/// The single-use transfer of the cart to the shop's checkout page.
async fn continue_checkout(a: &App, h: &RequestContext) -> Result<Value> {
    let c = load_cart(a, h).await?;
    let Json(ticket) = crate::checkout_handoff::issue(
        State(axum::extract::FromRef::from_ref(a)),
        h.clone(),
        Json(json!({"revision":c.revision})),
    )
    .await?;
    let ticket: Ticket = view(&ticket);
    let path = ticket
        .checkout_path
        .ok_or(bad("Checkout handoff unavailable"))?;
    let origin = crate::mcp::public_origin()
        .unwrap_or_else(|| veyndo_customers::http::agent_links::issuer(h));
    let url = format!("{origin}{path}");
    Ok(
        json!({"continueUrl":url,"continue_url":url,"expiresInSeconds":ticket.expires_in_seconds,
        "singleUse":true,"cartRevision":c.revision}),
    )
}

/// The linked shopper's email, read only for a scope the link grants.
async fn shopper(a: &App, h: &RequestContext) -> Result<(String, String, String)> {
    let link = h
        .agent_link
        .as_ref()
        .ok_or(Error(StatusCode::FORBIDDEN, "agent_link_required".into()))?;
    let t = tenant(h)?;
    let email = links::customer_email(&a.core, &t, &link.customer_id).await?;
    Ok((t, email, link.customer_id.clone()))
}

/// The customer order projection fields an agent may see.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CustomerOrder {
    id: Value,
    order_number: Value,
    state: Value,
    order_date_time: Value,
    #[serde(deserialize_with = "lenient")]
    cart: OrderCart,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderCart {
    #[serde(deserialize_with = "lenient")]
    price: OrderPrice,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<OrderLine>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderPrice {
    total_price: Value,
    currency: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderLine {
    id: Value,
    #[serde(deserialize_with = "lenient")]
    referenced_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    label: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    price: OrderLinePrice,
    #[serde(deserialize_with = "lenient")]
    offer: Option<EarlierPart>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct OrderLinePrice {
    unit_price: Value,
}

/// An order in the shape an agent needs: no addresses, payment details or notes.
fn past_order(o: &CustomerOrder) -> Value {
    json!({"orderId":o.id,"orderNumber":o.order_number,"state":o.state,
        "orderDateTime":o.order_date_time,"total":o.cart.price.total_price,
        "currency":o.cart.price.currency,
        "items":o.cart.line_items.iter().map(|l|json!({"lineItemId":l.id,"productId":l.referenced_id,
            "name":l.label,"quantity":l.quantity,"unitPrice":l.price.unit_price,
            "offerId":l.offer.as_ref().map(|part|&part.offer_id)})).collect::<Vec<_>>()})
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Orders {
    #[serde(deserialize_with = "lenient")]
    after: Option<String>,
    #[serde(deserialize_with = "lenient")]
    query: Option<String>,
}

async fn orders(a: &App, h: &RequestContext, v: &Value) -> Result<Value> {
    let (t, email, _) = shopper(a, h).await?;
    let q: Orders = view(v);
    let owned =
        veyndo_orders::http::account_orders::owned(&a.core, &t, &email, None, q.after.as_deref())
            .await?;
    let needle = q.query.as_deref().map(str::to_lowercase);
    let orders: Vec<Value> = owned
        .iter()
        .map(view::<CustomerOrder>)
        .filter(|o| {
            needle.as_deref().is_none_or(|n| {
                o.cart.line_items.iter().any(|l| {
                    l.label
                        .as_deref()
                        .is_some_and(|name| name.to_lowercase().contains(n))
                })
            })
        })
        .map(|o| past_order(&o))
        .collect();
    Ok(json!({"orders":orders}))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Reorder {
    #[serde(deserialize_with = "lenient")]
    order_id: String,
    #[serde(deserialize_with = "lenient")]
    line_item_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    quantity: Option<u32>,
}

/// The cart with these lines bought again, and what was added to it.
async fn add_again(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    cart: &StoredCart,
    past: Vec<EarlierLine>,
) -> Result<(Vec<Value>, StoredCart)> {
    let again = crate::modular_commerce::offer_again::lines(&a.core, tenant, past).await?;
    let added = again
        .iter()
        .map(|i| {
            json!({"productId":i.id,"quantity":i.quantity,
            "offerId":i.offer.as_ref().map(|offer|&offer.offer_id)})
        })
        .collect();
    let items = cart_lines::add(&cart.data.items, again)?;
    Ok((added, set_items(a, h, items, Some(cart.revision)).await?))
}

/// Adds past items to the shopper's own cart at today's price and availability, an offer whole and in the version on sale; the
/// cart stays unchanged when an item is unavailable or an offer cannot be bought again without the shopper.
async fn reorder(a: &App, h: &RequestContext, v: &Value) -> Result<Value> {
    let (t, email, customer) = shopper(a, h).await?;
    let r: Reorder = view(v);
    let found =
        veyndo_orders::http::account_orders::owned(&a.core, &t, &email, Some(&r.order_id), None)
            .await?;
    let order: CustomerOrder = found
        .first()
        .map(view)
        .ok_or(Error(StatusCode::NOT_FOUND, "Order not found".into()))?;
    let past: Vec<EarlierLine> = order
        .cart
        .line_items
        .iter()
        .filter(|l| {
            r.line_item_id
                .as_deref()
                .is_none_or(|id| l.id.as_str() == Some(id))
        })
        .filter_map(|l| {
            Some(EarlierLine {
                id: l.referenced_id.clone()?,
                quantity: r.quantity.or(l.quantity).unwrap_or(1).max(1),
                offer: l.offer.clone(),
            })
        })
        .collect();
    if past.is_empty() {
        return Ok(json!({"status":"not_added","message":"The order has no such item"}));
    }
    let c = load_cart(a, h).await?;
    if c.data.customer_id.as_deref() != Some(customer.as_str()) {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "link_cart_not_bound: create the cart with this link".into(),
        ));
    }
    match add_again(a, h, &t, &c, past).await {
        Ok((items, updated)) => {
            Ok(json!({"status":"added","items":items,"cart":cart_json(a,&updated).await?}))
        }
        // Unavailable or no longer purchasable items leave the cart as it was.
        Err(e) if !e.0.is_server_error() => Ok(json!({"status":"not_added","message":e.1})),
        Err(e) => Err(e),
    }
}

/// The contact names of a customer profile.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Names {
    name: Value,
    first_name: Value,
    last_name: Value,
}

async fn profile(a: &App, h: &RequestContext) -> Result<Value> {
    let (t, email, id) = shopper(a, h).await?;
    let row = veyndo_customers::store::accounts::row(&a.core, &t, &email).await?;
    let names: Names = view(&row.profile);
    let addresses =
        veyndo_customers::service::address_entries::address_list(&a.core, &t, &email).await?;
    Ok(
        json!({"id":id,"email":row.email,"name":names.name,"firstName":names.first_name,
        "lastName":names.last_name,"addresses":addresses}),
    )
}

/// Runs a gateway operation; admission already checked the link scopes.
pub(crate) async fn invoke(a: &App, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    match name {
        "catalog.lookup" => lookup(a, h, v).await,
        "checkout.continue" => continue_checkout(a, h).await,
        "account.orders" => orders(a, h, v).await,
        "account.reorder" => reorder(a, h, v).await,
        "account.profile" => profile(a, h).await,
        _ => Err(bad("Unknown capability")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veyndo_core::agent_purchase::AgentLink;

    fn linked(scopes: &[&str]) -> RequestContext {
        let mut h = RequestContext::new();
        h.agent_link = Some(AgentLink {
            scopes: scopes.iter().map(|s| s.to_string()).collect(),
            ..AgentLink::default()
        });
        h
    }

    #[test]
    fn account_tools_need_their_scopes_and_purchase_gates_checkout() {
        let guest = RequestContext::new();
        assert_eq!(visible(&guest, "catalog.lookup"), Some(true));
        assert_eq!(visible(&guest, "account.orders"), Some(false));
        assert_eq!(visible(&guest, "checkout.complete"), None);
        assert_eq!(
            visible(&linked(&["catalog"]), "account.orders"),
            Some(false)
        );
        assert_eq!(visible(&linked(&["orders"]), "account.orders"), Some(true));
        assert_eq!(
            visible(&linked(&["orders"]), "account.reorder"),
            Some(false)
        );
        assert_eq!(
            visible(&linked(&["orders", "cart"]), "account.reorder"),
            Some(true)
        );
        assert_eq!(visible(&linked(&["cart"]), "account.profile"), Some(false));
        assert_eq!(
            visible(&linked(&["cart"]), "checkout.complete"),
            Some(false)
        );
        assert_eq!(
            visible(&linked(&["cart", "purchase"]), "checkout.complete"),
            Some(true)
        );
        for (name, _) in CAPABILITIES {
            assert!(schema(name).is_some(), "{name}");
        }
    }

    #[test]
    fn lookup_offers_and_order_projection_follow_the_guidance_shape() {
        let p: ProductView = view(
            &json!({"id":"p1","name":"Lamp","price":68.0,"currency":"EUR","stock":3,"options":{"color":"red"}}),
        );
        let o = offer(&p, "EUR", Some(true));
        assert_eq!(o["price"], json!({"amount":"68.00","currency":"EUR"}));
        assert_eq!(o["availability"]["status"], "in_stock");
        assert_eq!(
            offer(&p, "EUR", Some(false))["availability"]["status"],
            "unavailable_in_location"
        );
        let empty: ProductView = view(&json!({"stock":0}));
        assert_eq!(
            offer(&empty, "EUR", None)["availability"]["status"],
            "out_of_stock"
        );
        let order = json!({"id":"o1","orderNumber":"1001","billingAddress":{"street":"x"},
            "cart":{"price":{"totalPrice":10,"currency":"EUR"},"lineItems":[{"id":"l1","referencedId":"p1","label":"Lamp","quantity":2,"price":{"unitPrice":5}},
                {"id":"l2","referencedId":"p2","label":"Course – Access","quantity":1,"price":{"unitPrice":0},"offer":{"lineId":"access","offerId":"offer:course","offerVersion":3}}]}});
        let past = past_order(&view(&order));
        assert_eq!(
            past["items"][0],
            json!({"lineItemId":"l1","productId":"p1","name":"Lamp","quantity":2,"unitPrice":5,"offerId":null})
        );
        assert_eq!(past["items"][1]["offerId"], "offer:course");
        assert!(past.get("billingAddress").is_none());
        assert_eq!(
            order_id(&json!({"order":{"id":"o9"}})).as_deref(),
            Some("o9")
        );
        assert_eq!(
            total(&json!({"price":{"totalMinor":"1299","currency":"EUR"}})).unwrap(),
            (1299, "EUR".into())
        );
    }
}
