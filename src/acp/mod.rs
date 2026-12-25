//! Agentic Commerce Protocol (ACP 2026-04-17) checkout sessions as a protocol adapter: create, update, retrieve, complete and cancel map onto the native cart, selection, quote and checkout owners; prices come from Commerce Core; the Shared Payment Token is presented to the payments owner as a delegated credential. No business rule lives here.
use crate::agent_checkout::{self, SelectionPatch};
use crate::cart_mutation;
use crate::cart_price::cart_json;
use crate::cart_storage::load_cart;
use crate::foundation::App;
use axum::Json;
use axum::Router;
use axum::extract::{OriginalUri, Path, State};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_checkout::store::cart_create::new_cart_context;
use veyndo_core::agent_purchase::{CredentialConstraints, DelegatedCredential};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Error, bad, conflict};
use veyndo_shop::domain::cart_lines::validate as validate_items;
use veyndo_shop::types::cart::{Item, StoredCart};

mod session;
use session::session;

/// The ACP version this adapter implements.
pub(crate) const VERSION: &str = "2026-04-17";
/// Session IDs carry the native cart capability; the prefix marks them as ACP sessions.
const PREFIX: &str = "cs_";

/// An ACP error response: `{type, code, message}` with the native status.
pub(crate) struct AcpError(Error);

impl From<Error> for AcpError {
    fn from(e: Error) -> Self {
        AcpError(e)
    }
}

impl IntoResponse for AcpError {
    fn into_response(self) -> Response {
        let (status, detail) = (self.0.0, self.0.1);
        let (code, message) = match detail.split_once(": ") {
            Some((c, m))
                if !c.is_empty() && c.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') =>
            {
                (c.to_string(), m.to_string())
            }
            _ => (
                match status {
                    StatusCode::NOT_FOUND => "not_found",
                    StatusCode::CONFLICT => "conflict",
                    StatusCode::PAYMENT_REQUIRED => "payment_declined",
                    StatusCode::FORBIDDEN => "forbidden",
                    _ => "invalid",
                }
                .to_string(),
                detail,
            ),
        };
        let kind = if status.is_server_error() {
            if status == StatusCode::SERVICE_UNAVAILABLE {
                "service_unavailable"
            } else {
                "processing_error"
            }
        } else {
            "invalid_request"
        };
        (
            status,
            Json(json!({"type":kind,"code":code,"message":message})),
        )
            .into_response()
    }
}

type Reply = std::result::Result<Response, AcpError>;

fn reply(status: StatusCode, body: Value) -> Reply {
    let mut r = (status, Json(body)).into_response();
    r.headers_mut()
        .insert("api-version", HeaderValue::from_static(VERSION));
    Ok(r)
}

/// The request of one session: its cart capability is the session ID.
fn bind(h: &RequestContext, id: &str) -> Result<RequestContext, Error> {
    let token = id
        .strip_prefix(PREFIX)
        .filter(|t| !t.is_empty() && t.len() <= 200)
        .ok_or(Error(
            StatusCode::NOT_FOUND,
            "Checkout session not found".into(),
        ))?;
    let mut h = h.clone();
    h.insert(
        "sw-context-token",
        token
            .parse()
            .map_err(|_| Error(StatusCode::NOT_FOUND, "Checkout session not found".into()))?,
    );
    Ok(h)
}

/// The request fields of create and update.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SessionInput {
    line_items: Option<Vec<LineInput>>,
    items: Option<Vec<LineInput>>,
    #[serde(deserialize_with = "lenient")]
    currency: Option<String>,
    buyer: Option<Buyer>,
    fulfillment_details: Option<Fulfillment>,
    selected_fulfillment_options: Option<Vec<Value>>,
    fulfillment_option_id: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LineInput {
    id: String,
    quantity: Option<u32>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Buyer {
    email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    full_name: Option<String>,
}

impl Buyer {
    fn name(&self) -> String {
        let part = |name: &Option<String>| name.clone().unwrap_or_default();
        let parts = || format!("{} {}", part(&self.first_name), part(&self.last_name));
        (self.full_name.clone()).unwrap_or_else(|| parts().trim().to_string())
    }
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Fulfillment {
    name: Option<String>,
    email: Option<String>,
    address: Option<Address>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Address {
    name: Option<String>,
    line_one: String,
    line_two: Option<String>,
    city: String,
    country: String,
    postal_code: String,
}

impl Address {
    fn country(&self) -> String {
        self.country.to_ascii_uppercase()
    }

    /// The native address; one without a name takes the name of the recipient or the buyer. The native address has no
    /// free-text region: subdivisions are validated IDs, so ACP `state` is not carried.
    fn native(&self, recipient: Option<&String>, buyer: Option<&Buyer>) -> Value {
        let name = (self.name.as_ref().or(recipient).cloned())
            .or_else(|| buyer.map(Buyer::name))
            .unwrap_or_default();
        json!({"name":name,"street":self.line_one,"additionalAddressLine1":self.line_two.clone().unwrap_or_default(),"postalCode":self.postal_code,"city":self.city,"country":self.country()})
    }
}

impl SessionInput {
    fn items(&self) -> Option<Result<Vec<Item>, Error>> {
        let lines = self.line_items.as_ref().or(self.items.as_ref())?;
        Some((|| {
            if lines.is_empty() || lines.len() > 100 {
                return Err(bad("line_items requires 1 to 100 items"));
            }
            let items: Vec<Item> = lines
                .iter()
                .map(|l| Item {
                    id: l.id.clone(),
                    quantity: l.quantity.unwrap_or(1),
                    offer: None,
                })
                .collect();
            validate_items(&items)?;
            Ok(items)
        })())
    }
}

/// Applies buyer, address and fulfillment choice to the native checkout selection.
async fn apply(
    a: &App,
    h: &RequestContext,
    c: StoredCart,
    input: &SessionInput,
) -> Result<StoredCart, Error> {
    let buyer = input.buyer.clone();
    let fulfillment = input.fulfillment_details.clone();
    let shipping = input.fulfillment_option_id.clone().or_else(|| {
        input
            .selected_fulfillment_options
            .as_ref()
            .and_then(|o| o.first())
            .and_then(|o| {
                o.pointer("/shipping/option_id")
                    .or_else(|| o.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
    });
    if buyer.is_none() && fulfillment.is_none() && shipping.is_none() {
        return Ok(c);
    }
    let email = buyer
        .as_ref()
        .and_then(|b| b.email.clone())
        .or_else(|| fulfillment.as_ref().and_then(|f| f.email.clone()));
    let mut patch = SelectionPatch {
        customer_email: email,
        shipping_method_id: shipping,
        ..SelectionPatch::default()
    };
    if let Some(fulfillment) = &fulfillment
        && let Some(address) = &fulfillment.address
    {
        let native = address.native(fulfillment.name.as_ref(), buyer.as_ref());
        patch.country = Some(address.country());
        patch.address = Some(native.clone());
        patch.billing_address = Some(native);
    }
    agent_checkout::select(a, h, &c, &patch).await
}

async fn create(State(a): State<App>, h: RequestContext, Json(v): Json<Value>) -> Reply {
    let input: SessionInput = view(&v);
    let items = input.items().ok_or(bad("line_items required"))??;
    let mut h = h;
    if let Some(code) = input.currency.as_deref() {
        h.insert(
            "x-commerce-currency",
            code.to_ascii_uppercase()
                .parse()
                .map_err(|_| bad("Invalid currency"))?,
        );
    }
    let c = new_cart_context(&a, &h, "", "acp").await?;
    let mut ch = h.clone();
    ch.insert("sw-context-token", c.token.parse().unwrap());
    let c = cart_mutation::set_items(&a, &ch, items, Some(c.revision)).await?;
    let c = apply(&a, &ch, c, &input).await?;
    reply(StatusCode::CREATED, session(&a, &ch, &c).await?)
}

async fn retrieve(State(a): State<App>, h: RequestContext, Path(id): Path<String>) -> Reply {
    let h = bind(&h, &id)?;
    let c = load_cart(&a, &h).await?;
    reply(StatusCode::OK, session(&a, &h, &c).await?)
}

async fn update(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Reply {
    let h = bind(&h, &id)?;
    let input: SessionInput = view(&v);
    let mut c = load_cart(&a, &h).await?;
    if c.status != "open" {
        return Err(Error(
            StatusCode::METHOD_NOT_ALLOWED,
            "conflict: the checkout session is no longer open".into(),
        )
        .into());
    }
    if let Some(items) = input.items() {
        let items = cart_mutation::known_lines(&c, items?);
        c = cart_mutation::set_items(&a, &h, items, Some(c.revision)).await?;
    }
    let c = apply(&a, &h, c, &input).await?;
    reply(StatusCode::OK, session(&a, &h, &c).await?)
}

/// The payment fields of a completion, in the schema form (`instrument.credential`) and the example form (`token`, `provider`).
#[derive(Deserialize, Default)]
#[serde(default)]
struct Completion {
    #[serde(deserialize_with = "lenient")]
    payment_data: PaymentData,
    buyer: Option<Buyer>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymentData {
    token: Option<String>,
    provider: Option<String>,
    #[serde(deserialize_with = "lenient")]
    instrument: Instrument,
    billing_address: Option<Address>,
    /// The delegate_payment allowance the token was issued under, when the agent passes it on.
    allowance: Option<Allowance>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Instrument {
    #[serde(deserialize_with = "lenient")]
    credential: InstrumentCredential,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct InstrumentCredential {
    #[serde(rename = "type")]
    kind: Option<String>,
    token: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Allowance {
    max_amount: Option<i64>,
    currency: Option<String>,
    checkout_session_id: Option<String>,
    merchant_id: Option<String>,
    expires_at: Option<String>,
}

/// The Shared Payment Token and its limits: the allowance when the agent passes it on, otherwise this checkout (the provider then enforces the token's real usage limits).
fn credential(
    t: &str,
    id: &str,
    cart: &StoredCart,
    total: i64,
    currency: &str,
    p: &PaymentData,
) -> Result<DelegatedCredential, Error> {
    let token = p
        .instrument
        .credential
        .token
        .clone()
        .or_else(|| p.token.clone())
        .filter(|t| !t.is_empty())
        .ok_or(Error(
            StatusCode::BAD_REQUEST,
            "payment_data_required: payment_data with a Shared Payment Token is required".into(),
        ))?;
    let kind = match p.instrument.credential.kind.as_deref() {
        Some("network_token") => "network_token",
        _ => "shared_payment_token",
    };
    let constraints = match &p.allowance {
        Some(al) => CredentialConstraints {
            seller: al.merchant_id.clone().unwrap_or_default(),
            max_amount_minor: al.max_amount.unwrap_or(0),
            currency: al.currency.clone().unwrap_or_default().to_ascii_uppercase(),
            expires_at: al
                .expires_at
                .as_deref()
                .and_then(|e| chrono::DateTime::parse_from_rfc3339(e).ok())
                .map_or(0, |d| d.timestamp()),
            single_use: true,
            checkout_session_id: al
                .checkout_session_id
                .as_ref()
                .map(|s| if s == id { cart.id.clone() } else { s.clone() }),
            declared: true,
        },
        None => CredentialConstraints {
            seller: t.into(),
            max_amount_minor: total,
            currency: currency.into(),
            expires_at: chrono::Utc::now().timestamp() + 600,
            single_use: true,
            checkout_session_id: Some(cart.id.clone()),
            declared: false,
        },
    };
    Ok(DelegatedCredential {
        kind: kind.into(),
        scheme: p.provider.clone().unwrap_or_else(|| "stripe".into()),
        token,
        constraints,
    })
}

async fn complete(
    State(a): State<App>,
    uri: OriginalUri,
    h: RequestContext,
    Path(id): Path<String>,
    Json(v): Json<Value>,
) -> Reply {
    let h = bind(&h, &id)?;
    let key = header(&h, "idempotency-key")
        .ok_or(Error(
            StatusCode::BAD_REQUEST,
            "idempotency_key_required: Idempotency-Key header is required".into(),
        ))?
        .to_string();
    let input: Completion = view(&v);
    // A presented signature is verified on every call, also replays on a completed session.
    let identity = agent_checkout::identify(&a, &h, uri.path(), "POST").await?;
    let mut c = load_cart(&a, &h).await?;
    if c.status == "open" {
        if let Some(buyer) = input.buyer.clone() {
            let patch = SessionInput {
                buyer: Some(buyer),
                ..SessionInput::default()
            };
            c = apply(&a, &h, c, &patch).await?;
        }
        let mut purchase = agent_checkout::purchase("acp", identity);
        // The credential is bound to the total the session showed. The address of the card can change it for a purchase of
        // which nothing travels; a higher total is refused.
        let quote: session::Quoted = view(&cart_json(&a, &c).await?);
        let price = quote.price;
        let total = price.minor();
        let t = tenant(&h)?;
        let cred = credential(&t, &id, &c, total, &price.code(), &input.payment_data)?;
        let (method, ..) = agent_checkout::credential_method(&a, &h, &cred.kind)
            .await?
            .ok_or(Error(
                StatusCode::PAYMENT_REQUIRED,
                "credential_unsupported: no connected payment method of this shop charges Shared Payment Tokens".into(),
            ))?;
        purchase.credential = Some(cred);
        // The address of the card is that of the invoice. The goods go where the session said.
        let billing = input.payment_data.billing_address.as_ref();
        let choice = SelectionPatch {
            payment_method_id: Some(method),
            billing_address: billing.map(|card| card.native(None, input.buyer.as_ref())),
            ..SelectionPatch::default()
        };
        agent_checkout::select(&a, &h, &c, &choice).await?;
        agent_checkout::place(&a, &h, purchase, &key).await?;
    } else if c.status != "completed" {
        return Err(
            conflict("checkout_session_canceled: the checkout session was canceled").into(),
        );
    }
    let c = load_cart(&a, &h).await?;
    reply(StatusCode::OK, session(&a, &h, &c).await?)
}

async fn cancel(State(a): State<App>, h: RequestContext, Path(id): Path<String>) -> Reply {
    let h = bind(&h, &id)?;
    let c = load_cart(&a, &h).await?;
    let n = crate::modular_commerce::holds::cancel_cart(&a, &c.tenant, &c.id).await?;
    if n != 1 {
        return Err(Error(
            StatusCode::METHOD_NOT_ALLOWED,
            "conflict: the checkout session is already completed or canceled".into(),
        )
        .into());
    }
    let c = load_cart(&a, &h).await?;
    reply(StatusCode::OK, session(&a, &h, &c).await?)
}

/// Routes stay under the shared tenant, channel, admission and authentication middleware of the Store API.
pub(crate) fn router() -> Router<App> {
    Router::new()
        .route("/store-api/acp/checkout_sessions", post(create))
        .route(
            "/store-api/acp/checkout_sessions/{id}",
            get(retrieve).post(update),
        )
        .route(
            "/store-api/acp/checkout_sessions/{id}/complete",
            post(complete),
        )
        .route("/store-api/acp/checkout_sessions/{id}/cancel", post(cancel))
}
