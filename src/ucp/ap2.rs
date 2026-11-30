//! UCP payment handlers and the AP2 mandate extension as a protocol adapter: advertise one handler per connected credential-capable provider method, sign each checkout as the merchant authorization, and translate a completion's checkout mandate and payment instrument into the provider-neutral agent purchase. Verification rules belong to `veyndo_payments::domain::mandate`.
use super::document::{UcpCapability, UcpDocument};
use crate::agent_checkout::{self, SelectionPatch};
use crate::foundation::App;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::agent_purchase::{
    AgentPurchase, CredentialConstraints, DelegatedCredential, VerifiedMandates,
};
use veyndo_core::document::{lenient, view};
use veyndo_core::request_context::RequestContext;
use veyndo_core::shop_scope::{channel, tenant};
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_identity::domain::jwk::Jwk;
use veyndo_intelligence::service::fact_signing;
use veyndo_payments::domain::mandate::{self, Expected, code};

pub(crate) const CAPABILITY: &str = mandate::EXTENSION;
/// The version of Veyndo's delegated-credential payment handler declaration.
const HANDLER_VERSION: &str = "2026-11-29";
const HANDLER_SPEC: &str = "https://www.veyndo.ai/docs/agent-payments.html#ucp-payment-handlers";

/// One payment handler per ready provider method that charges agent credentials.
pub(super) async fn handlers(a: &App, h: &RequestContext) -> Result<BTreeMap<String, Value>> {
    let methods = veyndo_payments::store::provider_registry::credential_methods(
        &a.core,
        &tenant(h)?,
        channel(h),
    )
    .await?;
    Ok(methods
        .into_iter()
        .map(|m| {
            let id = format!("veyndo.{}.{}", m.provider, m.method);
            let value = json!({"id":id,"version":HANDLER_VERSION,"spec":HANDLER_SPEC,
                "config":{"provider":m.provider,"method":m.method,"environment":m.environment,"credential_kinds":m.credential_kinds},
                "available_instruments":m.credential_kinds.iter().map(|k| json!({"type":k})).collect::<Vec<_>>()});
            (id, value)
        })
        .collect())
}

/// Adds the extension to the document metadata and signs the checkout as the merchant authorization (detached JWS over JCS, RFC 7515 Appendix F).
pub(super) fn authorize(doc: &mut UcpDocument) -> Result<()> {
    doc.ucp
        .capabilities
        .insert(CAPABILITY, UcpCapability::version(super::UCP_VERSION));
    doc.ap2 = None;
    let checkout = doc.json();
    let kid = fact_signing::key_id().ok_or(Error(
        StatusCode::SERVICE_UNAVAILABLE,
        "merchant_authorization_missing: the shop's signing key is not configured".into(),
    ))?;
    let (header, input) = mandate::merchant_signing_input(&checkout, "EdDSA", &kid);
    let (_, signature) = fact_signing::sign_bytes(input.as_bytes())?;
    doc.ap2 = Some(json!({"merchant_authorization":mandate::detached(&header, &signature)}));
    Ok(())
}

/// The shop's own key checks a merchant authorization.
fn merchant(alg: &str, kid: &str, input: &[u8], signature: &[u8]) -> bool {
    alg == "EdDSA"
        && fact_signing::key_id().as_deref() == Some(kid)
        && fact_signing::verify(input, signature).unwrap_or(false)
}

/// The AP2 issuer keys the shop trusts: registered `ap2_platform` keys, then operator-wide ones.
async fn issuers(a: &App, tenant: &str) -> Result<Vec<Jwk>> {
    let mut keys: Vec<Jwk> = veyndo_identity::store::agent_identities::list(&a.core.db, tenant)
        .await?
        .into_iter()
        .filter(|k| k.active && k.scheme == "ap2_platform")
        .filter_map(|k| serde_json::from_value(k.jwk).ok())
        .collect();
    if let Some(list) = veyndo_core::process_config::get()
        .agent_identity_keys
        .get("ap2_platform")
        .and_then(Value::as_array)
    {
        keys.extend(
            list.iter()
                .filter_map(|k| serde_json::from_value(k.clone()).ok()),
        );
    }
    Ok(keys.into_iter().filter(Jwk::usable).collect())
}

/// The contact of a UCP buyer object.
#[derive(Deserialize, Default)]
#[serde(default)]
struct BuyerEmail {
    email: Option<String>,
}

/// The completion fields this adapter reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Completion {
    #[serde(deserialize_with = "lenient")]
    ap2: Ap2Input,
    #[serde(deserialize_with = "lenient")]
    payment: PaymentInput,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ap2Input {
    checkout_mandate: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PaymentInput {
    #[serde(deserialize_with = "lenient")]
    instruments: Vec<Instrument>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(super) struct Instrument {
    pub handler_id: String,
    #[serde(deserialize_with = "lenient")]
    pub credential: InstrumentCredential,
    pub billing_address: Option<Value>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(super) struct InstrumentCredential {
    #[serde(rename = "type")]
    pub kind: String,
    pub token: String,
}

fn refusal(code: &str) -> Error {
    let status = if code == mandate::code::REQUIRED {
        StatusCode::CONFLICT
    } else {
        StatusCode::FORBIDDEN
    };
    Error(status, format!("{code}: the AP2 mandate was not accepted"))
}

/// The credential kind an instrument names; the AP2 composite token is the payment mandate.
fn kind_of(c: &InstrumentCredential, ap2: bool) -> &'static str {
    match c.kind.as_str() {
        "shared_payment_token" => "shared_payment_token",
        "network_token" => "network_token",
        _ if ap2 => "ap2_payment_mandate",
        _ if c.token.starts_with("spt_") => "shared_payment_token",
        _ => "unsupported",
    }
}

/// The instrument the agent pays with, if any.
pub(super) fn instrument(v: &Value) -> Option<Instrument> {
    view::<Completion>(v).payment.instruments.into_iter().next()
}

/// Translates an AP2 completion into the agent purchase: verified checkout mandate, payment mandate as the delegated credential with its exact limits.
pub(super) async fn present(
    a: &App,
    h: &RequestContext,
    v: &Value,
    current: &Value,
    mut purchase: AgentPurchase,
) -> Result<AgentPurchase> {
    let input: Completion = view(v);
    let t = tenant(h)?;
    let raw = input
        .ap2
        .checkout_mandate
        .filter(|m| !m.is_empty())
        .ok_or(refusal(code::REQUIRED))?;
    let keys = issuers(a, &t).await?;
    let issuer = |kid: &str| keys.iter().find(|k| k.kid == kid).cloned();
    let now = chrono::Utc::now().timestamp();
    let verified = mandate::verify_checkout_mandate(
        &raw,
        &issuer,
        &merchant,
        &Expected {
            audience: &t,
            checkout: current,
            now,
        },
    )
    .map_err(refusal)?;
    let instrument = input
        .payment
        .instruments
        .into_iter()
        .next()
        .ok_or(refusal(code::REQUIRED))?;
    let terms = mandate::terms(current);
    let total = terms.total.ok_or(bad("Checkout total unavailable"))?;
    let currency = terms.currency.clone().unwrap_or_else(|| "EUR".into());
    let expires = mandate::check_payment_mandate(
        &instrument.credential.token,
        &issuer,
        &t,
        total,
        &currency,
        now,
    )
    .map_err(refusal)?;
    purchase.credential = Some(DelegatedCredential {
        kind: kind_of(&instrument.credential, true).into(),
        scheme: "ap2".into(),
        token: instrument.credential.token.clone(),
        constraints: CredentialConstraints {
            seller: t.clone(),
            max_amount_minor: total,
            currency,
            expires_at: expires.min(verified.expires_at),
            single_use: true,
            checkout_session_id: terms.id.clone(),
            declared: true,
        },
    });
    purchase.mandates = Some(VerifiedMandates {
        checkout_mandate_digest: verified.digest,
        signer: verified.signer,
        expires_at: verified.expires_at,
        mandate_id: verified.mandate_id,
        payment_mandate: Some(instrument.credential.token),
    });
    Ok(purchase)
}

/// A non-AP2 instrument (for example a Shared Payment Token through a Veyndo handler); its limits are the ones the agent declares or, absent those, this checkout.
pub(super) fn delegated(
    t: &str,
    instrument: &Instrument,
    current: &Value,
) -> Result<DelegatedCredential> {
    let terms = mandate::terms(current);
    let total = terms.total.ok_or(bad("Checkout total unavailable"))?;
    let kind = kind_of(&instrument.credential, false);
    if kind == "unsupported" || instrument.credential.token.is_empty() {
        return Err(Error(
            StatusCode::PAYMENT_REQUIRED,
            "credential_unsupported: the payment instrument is not a supported agent credential"
                .into(),
        ));
    }
    Ok(DelegatedCredential {
        kind: kind.into(),
        scheme: if kind == "shared_payment_token" {
            "stripe".into()
        } else {
            "network".into()
        },
        token: instrument.credential.token.clone(),
        constraints: CredentialConstraints {
            seller: t.into(),
            max_amount_minor: total,
            currency: terms.currency.clone().unwrap_or_else(|| "EUR".into()),
            expires_at: chrono::Utc::now().timestamp() + 600,
            single_use: true,
            checkout_session_id: terms.id.clone(),
            declared: false,
        },
    })
}

/// Selects the native payment method behind the instrument's handler and its billing address.
pub(super) async fn select_handler(
    a: &App,
    h: &RequestContext,
    instrument: &Instrument,
    kind: &str,
) -> Result<()> {
    let (id, provider, method) = agent_checkout::credential_method(a, h, kind)
        .await?
        .ok_or(Error(
        StatusCode::PAYMENT_REQUIRED,
        "credential_unsupported: no connected payment method of this shop charges this credential"
            .into(),
    ))?;
    if !instrument.handler_id.is_empty()
        && instrument.handler_id != format!("veyndo.{provider}.{method}")
    {
        return Err(bad("Unknown payment handler"));
    }
    let c = crate::cart_storage::load_cart(a, h).await?;
    // The UCP buyer's contact is the native checkout contact the provider invoice needs.
    let email = match agent_checkout::current(a, &c).await?.customer_email {
        Some(_) => None,
        None => c
            .data
            .buyer
            .as_ref()
            .and_then(|b| view::<BuyerEmail>(b).email),
    };
    agent_checkout::select(
        a,
        h,
        &c,
        &SelectionPatch {
            payment_method_id: Some(id),
            billing_address: instrument.billing_address.clone(),
            customer_email: email,
            ..SelectionPatch::default()
        },
    )
    .await?;
    Ok(())
}
