//! Agent identity verification: which identity scheme a signed request uses, the key it names (shop-registered, then operator-wide), the RFC 9421 check and one-time nonce admission. The verdict is a typed `AgentIdentity`; it never grants a merchant or customer right.
use crate::domain::agent_signature::{self, AgentSignature, Covered, Refusal};
use crate::domain::jwk::Jwk;
use crate::store::agent_identities;
use serde_json::Value;
use veyndo_core::agent_purchase::AgentIdentity;
use veyndo_core::shop_scope::{header, tenant};
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, process_config};

/// An agent identity scheme: how a request is recognised as one of its signatures.
pub trait Scheme: Sync {
    /// The stable scheme name stored with keys and verdicts.
    fn name(&self) -> &'static str;
    /// The signature belongs to this scheme.
    fn claims(&self, signature: &AgentSignature) -> bool;
}

/// Visa Trusted Agent Protocol: RFC 9421 signatures tagged `agent-browser-auth` or `agent-payer-auth`.
pub struct VisaTap;

impl Scheme for VisaTap {
    fn name(&self) -> &'static str {
        "visa_tap"
    }
    fn claims(&self, s: &AgentSignature) -> bool {
        agent_signature::TAGS.contains(&s.tag.as_str())
    }
}

/// The schemes this server recognises, in order; add another RFC 9421 profile here.
pub const SCHEMES: &[&dyn Scheme] = &[&VisaTap];

fn refuse(r: Refusal) -> Error {
    Error(
        StatusCode::UNAUTHORIZED,
        format!(
            "{}: the agent request signature was not accepted",
            r.code()
        ),
    )
}

/// The key an operator configured for every shop under `AGENT_IDENTITY_KEYS`.
fn operator_key(scheme: &str, key_id: &str) -> Option<(Jwk, Option<String>)> {
    let keys = process_config::get().agent_identity_keys.get(scheme)?.as_array()?;
    keys.iter().find_map(|k| {
        let jwk: Jwk = serde_json::from_value(k.clone()).ok()?;
        (jwk.kid == key_id && jwk.usable()).then(|| {
            (
                jwk,
                k.get("name").and_then(Value::as_str).map(str::to_string),
            )
        })
    })
}

/// Verifies the request's agent signature. No signature is `None`; a present but invalid one is a refusal the agent sees.
pub async fn identify(
    a: &State,
    h: &RequestContext,
    path: &str,
    method: &str,
) -> Result<Option<AgentIdentity>> {
    if header(h, "signature-input").is_none() && header(h, "signature").is_none() {
        return Ok(None);
    }
    let s = agent_signature::parse(header(h, "signature-input"), header(h, "signature"))
        .map_err(refuse)?;
    let scheme = SCHEMES
        .iter()
        .find(|scheme| scheme.claims(&s))
        .ok_or(refuse(Refusal::MissingParameter))?;
    let t = tenant(h)?;
    let authority = header(h, "host").unwrap_or("");
    let registered = agent_identities::active_key(&a.db, &t, scheme.name(), &s.key_id).await?;
    let (jwk, name) = match registered {
        Some(k) => (
            serde_json::from_value::<Jwk>(k.jwk).map_err(|_| refuse(Refusal::UnknownKey))?,
            Some(k.name),
        ),
        None => operator_key(scheme.name(), &s.key_id).ok_or(refuse(Refusal::UnknownKey))?,
    };
    let covered = Covered {
        authority,
        path,
        method,
    };
    agent_signature::verify(&s, &covered, &jwk, chrono::Utc::now().timestamp()).map_err(refuse)?;
    let mut tx = a.db.begin().await?;
    if !agent_identities::accept_nonce(&mut tx, &t, (scheme.name(), &s.key_id), &s.nonce, s.expires)
        .await?
    {
        return Err(refuse(Refusal::Replayed));
    }
    tx.commit().await?;
    Ok(Some(AgentIdentity {
        scheme: scheme.name().into(),
        agent_id: format!("{}:{}", scheme.name(), s.key_id),
        key_id: s.key_id,
        verified: true,
        name,
        tag: s.tag,
    }))
}
