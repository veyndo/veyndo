//! Agent identity verification: which identity scheme a signed request uses (Visa TAP, Web Bot Auth), the key it names (shop-registered, operator-wide, then the Web Bot Auth key directory the signature covers), the RFC 9421 check and one-time nonce admission. The verdict is a typed `AgentIdentity`; it never grants a merchant or customer right.
use crate::domain::agent_signature::{self, AgentSignature, Covered, Refusal};
use crate::domain::jwk::Jwk;
use crate::ports::KeyDirectories;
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

/// Web Bot Auth (draft-ietf-webbotauth-httpsig-protocol-01): signatures tagged `web-bot-auth` whose key is published in the covered `Signature-Agent` directory.
pub struct WebBotAuth;

impl Scheme for WebBotAuth {
    fn name(&self) -> &'static str {
        "web_bot_auth"
    }
    fn claims(&self, s: &AgentSignature) -> bool {
        s.web_bot_auth()
    }
}

/// The schemes this server recognises, in order; add another RFC 9421 profile here.
pub const SCHEMES: &[&dyn Scheme] = &[&VisaTap, &WebBotAuth];

/// The key a Web Bot Auth key directory publishes under the signature's key id (its RFC 7638 thumbprint).
fn directory_key(jwks: &Value, key_id: &str) -> Option<Jwk> {
    jwks.get("keys")?
        .as_array()?
        .iter()
        .take(32)
        .filter_map(|k| serde_json::from_value::<Jwk>(k.clone()).ok())
        .find(|k| k.usable() && k.thumbprint() == key_id)
}

fn refuse(r: Refusal) -> Error {
    Error(
        StatusCode::UNAUTHORIZED,
        format!("{}: the agent request signature was not accepted", r.code()),
    )
}

/// The key an operator configured for every shop under `AGENT_IDENTITY_KEYS`.
fn operator_key(scheme: &str, key_id: &str) -> Option<(Jwk, Option<String>)> {
    let keys = process_config::get()
        .agent_identity_keys
        .get(scheme)?
        .as_array()?;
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

/// Verifies the request's agent signature. No signature, or a Web Bot Auth key no registry or covered directory knows, is `None` (unverified); a present but invalid one is a refusal the agent sees.
pub async fn identify(
    a: &State,
    h: &RequestContext,
    path: &str,
    method: &str,
    directories: &dyn KeyDirectories,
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
    let signature_agent = header(h, "signature-agent");
    // A Web Bot Auth signature must cover its own Signature-Agent member before any key is looked up.
    let directory = if s.web_bot_auth() {
        Some(agent_signature::attributed_agent(&s, signature_agent).map_err(refuse)?)
    } else {
        None
    };
    let registered = agent_identities::active_key(&a.db, &t, scheme.name(), &s.key_id).await?;
    // A shop-registered or operator key is attributed to its key id; only a key found in the covered directory is attributed to that directory's host.
    let (jwk, name, attributed) = match registered {
        Some(k) => (
            serde_json::from_value::<Jwk>(k.jwk).map_err(|_| refuse(Refusal::UnknownKey))?,
            Some(k.name),
            None,
        ),
        None => match operator_key(scheme.name(), &s.key_id) {
            Some((jwk, name)) => (jwk, name, None),
            None => {
                let url = directory.as_deref().ok_or(refuse(Refusal::UnknownKey))?;
                // An unreachable directory or a key it does not publish leaves a Web Bot Auth agent
                // unverified (the draft's third outcome), never a server error the agent could probe.
                let jwks = directories.keys(url).await.ok().flatten();
                let Some(jwk) = jwks.and_then(|jwks| directory_key(&jwks, &s.key_id)) else {
                    return Ok(None);
                };
                let host = reqwest::Url::parse(url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
                    .ok_or(refuse(Refusal::SignatureAgent))?;
                (jwk, Some(host.clone()), Some(host))
            }
        },
    };
    let covered = Covered {
        authority,
        path,
        method,
        signature_agent,
    };
    agent_signature::verify(&s, &covered, &jwk, chrono::Utc::now().timestamp()).map_err(refuse)?;
    if let Some(nonce) = &s.nonce {
        let mut tx = a.db.begin().await?;
        if !agent_identities::accept_nonce(
            &mut tx,
            &t,
            (scheme.name(), &s.key_id),
            nonce,
            s.expires,
        )
        .await?
        {
            return Err(refuse(Refusal::Replayed));
        }
        tx.commit().await?;
    }
    Ok(Some(AgentIdentity {
        scheme: scheme.name().into(),
        agent_id: format!(
            "{}:{}",
            scheme.name(),
            attributed.as_deref().unwrap_or(&s.key_id)
        ),
        key_id: s.key_id,
        verified: true,
        name,
        tag: s.tag,
        directory: attributed.and(directory),
    }))
}

#[cfg(test)]
mod tests {
    use super::{SCHEMES, directory_key};
    use crate::domain::jwk::tests::ed25519;
    use serde_json::json;

    #[test]
    fn a_directory_key_is_found_only_by_its_thumbprint_and_web_bot_auth_is_a_scheme() {
        let (_, key) = ed25519();
        let jwks = json!({"keys":[{"kty":"OKP","crv":"Ed25519","x":key.x,"kid":"anything"}]});
        assert!(directory_key(&jwks, &key.thumbprint()).is_some());
        assert!(directory_key(&jwks, "agent-key-1").is_none());
        assert!(directory_key(&json!({"keys":"x"}), &key.thumbprint()).is_none());
        assert_eq!(
            SCHEMES.iter().map(|s| s.name()).collect::<Vec<_>>(),
            ["visa_tap", "web_bot_auth"]
        );
    }
}
