//! Projects the native cart, quote, checkout options and order into an ACP CheckoutSession: integer minor amounts from Commerce Core, never recomputed prices.
use super::PREFIX;
use crate::cart_price::cart_json;
use crate::foundation::App;
use crate::ucp::keep_present;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::Result;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::request_context::RequestContext;
use veyndo_shop::types::cart::StoredCart;

/// The cart-level price of a quote.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Price {
    total_minor: Value,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    #[serde(deserialize_with = "lenient")]
    currency_scale: Option<i64>,
    #[serde(deserialize_with = "lenient")]
    position_price: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    total_price: Option<f64>,
    #[serde(deserialize_with = "keep_present")]
    tax: Option<Value>,
}

impl Price {
    fn factor(&self) -> f64 {
        10_f64.powi(self.currency_scale.unwrap_or(2) as i32)
    }
    fn to_minor(&self, v: Option<f64>) -> i64 {
        (v.unwrap_or(0.) * self.factor()).round() as i64
    }
    /// The exact payable total in minor units.
    pub(super) fn minor(&self) -> i64 {
        self.total_minor
            .as_str()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| self.to_minor(self.total_price))
    }
    pub(super) fn code(&self) -> String {
        self.currency.clone().unwrap_or_else(|| "EUR".into())
    }
    fn tax_minor(&self) -> i64 {
        match &self.tax {
            Some(Value::Number(n)) => self.to_minor(n.as_f64()),
            Some(Value::Array(t)) => t
                .iter()
                .map(|t| self.to_minor(t.get("tax").and_then(Value::as_f64)))
                .sum(),
            _ => 0,
        }
    }
}

/// The cart-level price of a quote, for the adapter's completion.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Quoted {
    #[serde(deserialize_with = "lenient")]
    pub(super) price: Price,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Quote {
    #[serde(deserialize_with = "lenient")]
    price: Price,
    #[serde(deserialize_with = "lenient")]
    line_items: Vec<Line>,
    #[serde(deserialize_with = "lenient")]
    checkout: Selection,
    /// Whether anything of the cart travels, as the shop decided it.
    #[serde(deserialize_with = "lenient")]
    requires_shipping: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Line {
    id: Value,
    referenced_id: Value,
    label: Value,
    quantity: Value,
    #[serde(deserialize_with = "lenient")]
    price: LinePrice,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct LinePrice {
    #[serde(deserialize_with = "lenient")]
    unit_price: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    total_price: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    calculated_taxes: Vec<Tax>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Tax {
    #[serde(deserialize_with = "lenient")]
    tax: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Selection {
    shipping_method_id: Option<String>,
    customer_email: Option<String>,
    #[serde(deserialize_with = "keep_present")]
    address: Option<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Options {
    #[serde(deserialize_with = "lenient")]
    shipping: Vec<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Order {
    id: Value,
    #[serde(deserialize_with = "lenient")]
    payment: OrderPayment,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OrderPayment {
    state: Value,
    provider: Value,
}

/// The order a completed session links to.
#[derive(Serialize)]
struct Placed {
    order: Value,
}

fn total(kind: &str, text: &str, amount: i64) -> Value {
    json!({"type":kind,"display_text":text,"amount":amount})
}

/// The CheckoutSession of a native cart.
pub(super) async fn session(a: &App, h: &RequestContext, c: &StoredCart) -> Result<Value> {
    let q: Quote = view(&cart_json(a, c).await?);
    let p = &q.price;
    let lines: Vec<Value> = q
        .line_items
        .iter()
        .map(|l| {
            let subtotal = p.to_minor(l.price.total_price);
            let tax: i64 = l
                .price
                .calculated_taxes
                .iter()
                .map(|t| p.to_minor(t.tax))
                .sum();
            json!({"id":l.id,"item":{"id":l.referenced_id,"quantity":l.quantity},"name":l.label,
                "unit_amount":p.to_minor(l.price.unit_price),"base_amount":subtotal,"discount":0,"subtotal":subtotal,"tax":tax,"total":subtotal})
        })
        .collect();
    let items = p.to_minor(p.position_price);
    let payable = p.minor();
    let options: Options = view(
        &veyndo_checkout::service::checkout_options::options(
            &a.core,
            &crate::cart_price::Quotes(a),
            h,
        )
        .await?,
    );
    // Of a cart of which nothing travels there is no method to choose, and no address the session waits for.
    let ships = q.requires_shipping != Some(false);
    let method = q.checkout.shipping_method_id.as_ref().filter(|_| ships);
    let fulfillment: Vec<Value> = options
        .shipping
        .iter()
        .filter(|_| ships)
        .map(|s| {
            let amount = s
                .get("priceMinor")
                .and_then(Value::as_i64)
                .unwrap_or_else(|| p.to_minor(s.get("price").and_then(Value::as_f64)));
            json!({"type":"shipping","id":s.get("id"),"title":s.get("name"),"subtotal":amount,"tax":0,"total":amount})
        })
        .collect();
    let ready = q.checkout.customer_email.is_some()
        && (!ships || q.checkout.address.as_ref().is_some_and(Value::is_object))
        && !c.data.items.is_empty();
    let status = match c.status.as_str() {
        "completed" => "completed",
        "cancelled" => "canceled",
        _ if ready => "ready_for_payment",
        _ => "not_ready_for_payment",
    };
    let id = format!("{PREFIX}{}", c.token);
    let mut s = json!({
        "id": id,
        "protocol": {"name":"acp","version":super::VERSION},
        "status": status,
        "currency": p.code().to_ascii_lowercase(),
        "line_items": lines,
        "totals": [
            total("items_base_amount", "Items", items),
            total("subtotal", "Subtotal", items),
            total("fulfillment", "Shipping", (payable - items).max(0)),
            total("tax", "Tax (included)", p.tax_minor()),
            total("total", "Total", payable),
        ],
        "fulfillment_options": fulfillment,
        "selected_fulfillment_options": method.iter().map(|id| json!({"type":"shipping","shipping":{"option_id":id}})).collect::<Vec<_>>(),
        "fulfillment_option_id": method,
        "messages": [],
        "links": [],
        "capabilities": {"payment":{"credentials":["shared_payment_token","network_token"]}},
        "payment_provider": {"provider":"delegated_credential","supported_payment_methods":["card"]},
    });
    if let Some(order) = c.data.order.as_ref().map(view::<Order>) {
        merge(
            &mut s,
            Placed {
                order: json!({"id":order.id,"checkout_session_id":id,"permalink_url":null,
                    "payment":{"state":order.payment.state,"provider":order.payment.provider}}),
            },
        )?;
    }
    Ok(s)
}
