//! Service-account authorization: a signed JWT assertion (RS256) exchanged for a short-lived Merchant API access token. The key never leaves the connector's encrypted configuration.
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::{Value, json};
use veyndo_connector_runtime::{Error, Result, checked, network};

/// The only scope the app requests.
pub const SCOPE: &str = "https://www.googleapis.com/auth/content";

/// The service-account fields the app reads.
pub struct ServiceAccount {
    pub client_email: String,
    pub private_key: Vec<u8>,
}

/// Reads a service-account key file (JSON, as Google issues it).
pub fn service_account(raw: &str) -> Result<ServiceAccount> {
    let v: Value = serde_json::from_str(raw)
        .map_err(|_| Error::Invalid("Service-account key must be JSON"))?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    checked(
        text("type") == "service_account",
        "Upload a Google service-account key",
    )?;
    let email = text("client_email");
    checked(
        email.ends_with(".gserviceaccount.com") && email.len() <= 200,
        "Service-account e-mail missing",
    )?;
    let pem = text("private_key");
    let body = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .collect::<String>();
    checked(
        pem.contains("-----BEGIN PRIVATE KEY-----"),
        "Service-account private key missing",
    )?;
    let der = STANDARD
        .decode(body.trim())
        .map_err(|_| Error::Invalid("Service-account private key unreadable"))?;
    RsaKeyPair::from_pkcs8(&der)
        .map_err(|_| Error::Invalid("Service-account private key unreadable"))?;
    Ok(ServiceAccount {
        client_email: email,
        private_key: der,
    })
}

/// The signed assertion for the token endpoint `audience`, valid for one hour from `now`.
pub fn assertion(account: &ServiceAccount, audience: &str, now: u64) -> Result<String> {
    let encode = |v: &Value| URL_SAFE_NO_PAD.encode(v.to_string());
    let header = encode(&json!({"alg":"RS256","typ":"JWT"}));
    let claims = encode(&json!({
        "iss": account.client_email, "scope": SCOPE, "aud": audience, "iat": now, "exp": now + 3600,
    }));
    let input = format!("{header}.{claims}");
    let key = RsaKeyPair::from_pkcs8(&account.private_key)
        .map_err(|_| Error::Invalid("Service-account private key unreadable"))?;
    let mut signature = vec![0; key.public().modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        input.as_bytes(),
        &mut signature,
    )
    .map_err(|_| Error::Invalid("Service-account signature failed"))?;
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature)))
}

/// Exchanges the service-account key for an access token at Google's token endpoint.
pub async fn access_token(raw: &str) -> Result<String> {
    let account = service_account(raw)?;
    let audience = network::endpoint("google_token")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| Error::Invalid("Clock unavailable"))?
        .as_secs();
    let jwt = assertion(&account, "https://oauth2.googleapis.com/token", now)?;
    let answer = network::request(
        &audience,
        Some(&json!({"grant_type":"urn:ietf:params:oauth:grant-type:jwt-bearer","assertion":jwt})),
        None,
        true,
    )
    .await?;
    answer
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty() && t.len() <= 4000)
        .map(str::to_owned)
        .ok_or(Error::Invalid("Google did not issue an access token"))
}

#[cfg(test)]
mod tests {
    use super::service_account;

    #[test]
    fn only_service_account_keys_are_accepted() {
        assert!(service_account("not json").is_err());
        assert!(service_account(r#"{"type":"authorized_user"}"#).is_err());
        assert!(
            service_account(r#"{"type":"service_account","client_email":"a@b.iam.gserviceaccount.com","private_key":"-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n"}"#)
                .is_err()
        );
    }
}
