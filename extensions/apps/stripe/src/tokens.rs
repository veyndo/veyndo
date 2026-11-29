//! Purpose-bound HMAC tokens for the buyer frame, approval links and onboarding links; keys derive from the environment's service credential.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

fn key(secret: &str, purpose: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC key");
    mac.update(b"veyndo-stripe-token-v1:");
    mac.update(purpose.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// Seconds since the Unix epoch.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Signs `claims` for one purpose; a token of another purpose or environment never verifies.
pub fn sign(secret: &str, purpose: &str, claims: &Value) -> String {
    let body = URL_SAFE_NO_PAD.encode(claims.to_string());
    let mut mac = Hmac::<Sha256>::new_from_slice(&key(secret, purpose)).expect("HMAC key");
    mac.update(body.as_bytes());
    format!(
        "{body}.{}",
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    )
}

/// Verifies signature and the optional `exp` claim and returns the claims.
pub fn verify(secret: &str, purpose: &str, token: &str) -> Option<Value> {
    if token.len() > 2048 {
        return None;
    }
    let (body, signature) = token.split_once('.')?;
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&key(secret, purpose)).ok()?;
    mac.update(body.as_bytes());
    mac.verify_slice(&signature).ok()?;
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(body).ok()?).ok()?;
    if claims
        .get("exp")
        .and_then(Value::as_i64)
        .is_some_and(|exp| exp < now())
    {
        return None;
    }
    Some(claims)
}

/// Hex SHA-256 used for idempotency keys and stored digests.
pub fn digest(parts: &[&str]) -> String {
    use sha2::Digest;
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.len().to_le_bytes());
        h.update(p.as_bytes());
    }
    format!("{:x}", h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn tokens_are_bound_to_secret_purpose_and_expiry() {
        let t = sign(
            "secret-one-synthetic",
            "session",
            &json!({"a":"att","exp":now()+60}),
        );
        assert_eq!(
            verify("secret-one-synthetic", "session", &t).unwrap()["a"],
            "att"
        );
        assert!(verify("secret-two-synthetic", "session", &t).is_none());
        assert!(verify("secret-one-synthetic", "approval", &t).is_none());
        let expired = sign("secret-one-synthetic", "session", &json!({"exp":now()-1}));
        assert!(verify("secret-one-synthetic", "session", &expired).is_none());
        let (body, _) = t.split_once('.').unwrap();
        let forged = format!("{body}.AAAA");
        assert!(verify("secret-one-synthetic", "session", &forged).is_none());
    }

    #[test]
    fn digests_separate_their_parts() {
        assert_ne!(digest(&["ab", "c"]), digest(&["a", "bc"]));
        assert_eq!(digest(&["x"]).len(), 64);
    }
}
