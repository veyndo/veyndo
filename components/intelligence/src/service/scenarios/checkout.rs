//! How a simulated customer buys: with a cart and an account, through the storefront's own checkout, at exactly the total the shop showed.
use super::desk::{Desk, Problem};
use crate::domain::actors::roles::Role;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use veyndo_core::document::{lenient, view};
use veyndo_core::{Result, State, conflict};
use veyndo_shop::domain::geography::catalogue;
use veyndo_shop::service::read_cache::settings as shop_settings;

/// The header that carries a customer's session.
pub const SESSION: &str = "x-customer-token";
/// The header that carries a cart.
pub const CART: &str = "sw-context-token";

/// How the buyer pays and where the parcel goes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Purchase {
    /// The simulated payment method.
    pub payment: String,
    /// The shipping method.
    pub shipping: String,
    /// The delivery country.
    pub country: String,
    /// Its first region, or nothing.
    pub region: String,
}

impl Purchase {
    /// The first way to pay without money and to ship within one country that the shop offers.
    pub async fn first(a: &State, tenant: &str, channel: &str) -> Result<Self> {
        let (settings, _) = shop_settings(a, tenant, channel).await?;
        settings
            .countries
            .iter()
            .find_map(|country| {
                let payment = settings.payments.iter().find(|p| {
                    p.active && p.mode == "simulated" && !p.business_only && p.available_in(country)
                })?;
                let shipping = settings
                    .shipping
                    .iter()
                    .find(|s| s.active && s.countries.contains(country))?;
                let region = catalogue(&settings.country_definitions)
                    .into_iter()
                    .find(|c| c.code == *country)
                    .and_then(|c| c.states.first().map(|s| s.code.clone()));
                Some(Self {
                    payment: payment.id.clone(),
                    shipping: shipping.id.clone(),
                    country: country.clone(),
                    region: region.unwrap_or_default(),
                })
            })
            .ok_or(conflict(
                "Enable a simulated payment and a shipping method for one country before simulating a business",
            ))
    }
}

/// Who buys with which cart.
#[derive(Clone, Copy)]
pub struct Buyer<'a> {
    /// The customer session.
    pub session: &'a str,
    /// The token of the cart.
    pub cart: &'a str,
    /// The address the shop writes to.
    pub email: &'a str,
}

impl<'a> Buyer<'a> {
    /// The headers that name the buyer and the cart.
    pub fn headers(self) -> [(&'static str, &'a str); 2] {
        [(SESSION, self.session), (CART, self.cart)]
    }
}

/// A cart as the shop showed it before the order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reviewed {
    /// The revision the buyer saw.
    pub revision: i64,
    /// The exact total in minor units.
    pub total_minor: i64,
}

/// Accepts the terms and chooses payment and shipping. Nothing is ordered yet.
pub async fn review(
    desk: &mut Desk<'_>,
    role: Role,
    buyer: Buyer<'_>,
    how: &Purchase,
) -> std::result::Result<Reviewed, Problem> {
    let headers = buyer.headers();
    let policy = desk.get(role, "/store-api/legal", &headers).await?;
    let version = view::<Policy>(&policy).policy_version;
    desk.put(
        role,
        "/store-api/legal/acceptance",
        json!({"policyVersion":version,"terms":true,"digitalImmediate":true}),
        &headers,
    )
    .await?;
    let cart = desk.get(role, "/store-api/checkout/cart", &headers).await?;
    let cart: Cart = view(&cart);
    let address = json!({"firstName":"Simulated","lastName":"Buyer","street":"Teststrasse 1","zipcode":"10115","city":"Test City","country":how.country,"countryStateId":how.region});
    let selection = json!({"country":how.country,"shippingMethodId":how.shipping,"paymentMethodId":how.payment,"address":address,"billingAddress":address,"customerEmail":buyer.email});
    let mut checkout = cart.checkout;
    if let (Value::Object(current), Value::Object(selected)) = (&mut checkout, &selection) {
        current.extend(selected.clone());
    } else {
        checkout = selection;
    }
    let reviewed = desk
        .put(
            role,
            "/store-api/checkout/context",
            json!({"revision":cart.revision,"checkout":checkout}),
            &headers,
        )
        .await?;
    let reviewed: Cart = view(&reviewed);
    let total = reviewed
        .total_minor()
        .ok_or(Problem::missing("exact total"))?;
    Ok(Reviewed {
        revision: reviewed.revision,
        total_minor: total,
    })
}

/// Orders the reviewed cart and returns the ID of the order. The same key with the same cart is the same order, however
/// often it is sent.
pub async fn place(
    desk: &mut Desk<'_>,
    role: Role,
    buyer: Buyer<'_>,
    reviewed: &Reviewed,
    key: &str,
) -> std::result::Result<String, Problem> {
    let (revision, total) = (
        reviewed.revision.to_string(),
        reviewed.total_minor.to_string(),
    );
    let currency = desk.shop().currency.clone();
    let mut confirmed = buyer.headers().to_vec();
    confirmed.extend([
        ("idempotency-key", key),
        ("x-commerce-cart-revision", revision.as_str()),
        ("x-commerce-total-minor", total.as_str()),
        ("x-commerce-currency", currency.as_str()),
    ]);
    let order = desk
        .post(role, "/store-api/checkout/order", json!({}), &confirmed)
        .await?;
    view::<Placed>(&order).id.ok_or(Problem::missing("order"))
}

/// A cart.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Cart {
    /// The token whoever opened it uses.
    #[serde(deserialize_with = "lenient")]
    pub token: Option<String>,
    /// Its revision.
    #[serde(deserialize_with = "lenient")]
    pub revision: i64,
    checkout: Value,
    #[serde(deserialize_with = "lenient")]
    price: CartPrice,
}

impl Cart {
    /// The exact total in minor units, when the shop stated one.
    pub fn total_minor(&self) -> Option<i64> {
        self.price
            .total_minor
            .as_ref()
            .and_then(|total| total.parse().ok())
    }
}

/// The exact total of a cart.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CartPrice {
    #[serde(deserialize_with = "lenient")]
    total_minor: Option<String>,
}

/// The terms a buyer accepts.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Policy {
    policy_version: Value,
}

/// The answer to an order.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Placed {
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
}
