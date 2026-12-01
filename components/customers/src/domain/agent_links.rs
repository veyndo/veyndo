//! Rules of personal-agent links, free of I/O: consent scopes, OAuth redirect and PKCE checks, link token formats and the spending verdict (limits per order and period, approval mode). A verdict narrows a purchase; it never grants a right.
use serde::{Deserialize, Serialize};
pub use veyndo_core::agent_purchase::LINK_SCOPES as SCOPES;
use veyndo_identity::domain::jwk::sha256_b64url;

/// Prefix of a link access token; the server recognises it before any merchant credential check.
pub const ACCESS_PREFIX: &str = "val_";
/// Prefix of a link refresh token.
pub const REFRESH_PREFIX: &str = "valr_";
/// Prefix of a one-time authorization code.
pub const CODE_PREFIX: &str = "valc_";
/// Access tokens live an hour; refresh tokens rotate on use.
pub const ACCESS_TTL_SECONDS: i64 = 3600;
/// An authorization request waits ten minutes for the shopper's consent; a code lives one minute.
pub const REQUEST_TTL_SECONDS: i64 = 600;
pub const CODE_TTL_SECONDS: i64 = 60;

/// The approval modes a shopper chooses for a link.
pub const MODES: &[&str] = &["always", "over_limit", "never"];
/// The spending periods of a link limit.
pub const PERIODS: &[&str] = &["day", "week", "month"];

/// Parses a space-separated OAuth scope; unknown or empty scopes are refused, duplicates collapse and `purchase` counts only alongside `cart`.
pub fn scopes(value: &str) -> Result<Vec<String>, &'static str> {
    let mut out: Vec<String> = vec![];
    for scope in value.split_whitespace() {
        if !SCOPES.contains(&scope) {
            return Err("invalid_scope");
        }
        if !out.iter().any(|s| s == scope) {
            out.push(scope.to_string());
        }
    }
    let out = normalized(out);
    if out.is_empty() {
        return Err("invalid_scope");
    }
    Ok(out)
}

/// Scopes in the canonical order, with `purchase` only alongside `cart`.
pub fn normalized(scopes: Vec<String>) -> Vec<String> {
    let has = |s: &str| scopes.iter().any(|x| x == s);
    SCOPES
        .iter()
        .filter(|s| has(s) && (**s != "purchase" || has("cart")))
        .map(|s| s.to_string())
        .collect()
}

/// The granted scopes are a subset of the requested ones.
pub fn grantable(requested: &[String], granted: &[String]) -> bool {
    !granted.is_empty() && granted.iter().all(|g| requested.contains(g))
}

/// A redirect URI is registered exactly (no prefix or wildcard match) and is HTTPS, or loopback HTTP for native clients.
pub fn redirect_allowed(registered: &[String], uri: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(uri) else {
        return false;
    };
    let secure = url.scheme() == "https"
        || url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    secure && url.fragment().is_none() && registered.iter().any(|r| r == uri)
}

/// PKCE S256: the verifier's SHA-256 digest, base64url, equals the stored challenge.
pub fn pkce_matches(challenge: &str, verifier: &str) -> bool {
    let valid = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b));
    valid && sha256_b64url(verifier.as_bytes()) == challenge
}

/// A PKCE challenge is a base64url SHA-256 digest (43 characters).
pub fn challenge_valid(challenge: &str) -> bool {
    challenge.len() == 43
        && challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A fresh random secret with its prefix; only its digest is stored.
pub fn secret(prefix: &str) -> String {
    format!("{prefix}{}{}", veyndo_core::uid(), veyndo_core::uid())
}

/// The shopper's spending controls of a link.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Controls {
    pub order_limit_minor: Option<i64>,
    pub period: String,
    pub period_limit_minor: Option<i64>,
    pub currency: Option<String>,
    pub approval_mode: String,
}

impl Controls {
    /// Valid controls: a known mode and period, non-negative limits and a currency whenever a limit is set.
    pub fn check(&self) -> Result<(), &'static str> {
        if !MODES.contains(&self.approval_mode.as_str()) {
            return Err("Unknown approval mode");
        }
        if !PERIODS.contains(&self.period.as_str()) {
            return Err("Unknown spending period");
        }
        if self.order_limit_minor.is_some_and(|v| v < 0)
            || self.period_limit_minor.is_some_and(|v| v < 0)
        {
            return Err("Limits cannot be negative");
        }
        let limited = self.order_limit_minor.is_some() || self.period_limit_minor.is_some();
        if limited
            && !self
                .currency
                .as_deref()
                .is_some_and(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
        {
            return Err("A limit needs its currency");
        }
        Ok(())
    }
}

/// The purchase a link verdict judges.
pub struct Purchase<'a> {
    pub amount_minor: i64,
    pub currency: &'a str,
    /// What purchases under this link already reserved or placed in the current period, in the link currency.
    pub spent_minor: i64,
}

/// The link's verdict; refusals carry the stable code the agent receives.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Admit,
    Approval(&'static str),
    Refuse(&'static str),
}

/// The first limit the purchase breaks, if any. A purchase in another currency than the limits is never within them.
pub fn breach(c: &Controls, p: &Purchase<'_>) -> Option<&'static str> {
    let limited = c.order_limit_minor.is_some() || c.period_limit_minor.is_some();
    if limited && c.currency.as_deref() != Some(p.currency) {
        return Some("link_currency_mismatch");
    }
    if c.order_limit_minor.is_some_and(|max| p.amount_minor > max) {
        return Some("link_order_limit_exceeded");
    }
    if c.period_limit_minor
        .is_some_and(|max| p.spent_minor.saturating_add(p.amount_minor) > max)
    {
        return Some("link_period_limit_exceeded");
    }
    None
}

/// `always`: every purchase waits for the shopper. `over_limit`: within the limits it proceeds, above them it waits. `never`: within the limits it proceeds, above them it is refused.
pub fn decide(c: &Controls, p: &Purchase<'_>) -> Verdict {
    let breach = breach(c, p);
    match (c.approval_mode.as_str(), breach) {
        ("always", reason) => Verdict::Approval(reason.unwrap_or("link_approval_always")),
        (_, None) => Verdict::Admit,
        ("over_limit", Some(reason)) => Verdict::Approval(reason),
        (_, Some(reason)) => Verdict::Refuse(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn controls(mode: &str) -> Controls {
        Controls {
            order_limit_minor: Some(5000),
            period: "month".into(),
            period_limit_minor: Some(8000),
            currency: Some("EUR".into()),
            approval_mode: mode.into(),
        }
    }

    fn buy(amount: i64, spent: i64) -> Purchase<'static> {
        Purchase {
            amount_minor: amount,
            currency: "EUR",
            spent_minor: spent,
        }
    }

    #[test]
    fn each_mode_turns_a_limit_breach_into_its_verdict() {
        assert_eq!(
            decide(&controls("always"), &buy(100, 0)),
            Verdict::Approval("link_approval_always")
        );
        assert_eq!(
            decide(&controls("over_limit"), &buy(100, 0)),
            Verdict::Admit
        );
        assert_eq!(decide(&controls("never"), &buy(5000, 3000)), Verdict::Admit);
        assert_eq!(
            decide(&controls("over_limit"), &buy(5001, 0)),
            Verdict::Approval("link_order_limit_exceeded")
        );
        assert_eq!(
            decide(&controls("never"), &buy(5001, 0)),
            Verdict::Refuse("link_order_limit_exceeded")
        );
        assert_eq!(
            decide(&controls("never"), &buy(3000, 5001)),
            Verdict::Refuse("link_period_limit_exceeded")
        );
        let usd = Purchase {
            currency: "USD",
            ..buy(1, 0)
        };
        assert_eq!(
            decide(&controls("never"), &usd),
            Verdict::Refuse("link_currency_mismatch")
        );
        let open = Controls {
            period: "day".into(),
            approval_mode: "never".into(),
            ..Controls::default()
        };
        assert_eq!(decide(&open, &usd), Verdict::Admit);
    }

    #[test]
    fn controls_scopes_redirects_and_pkce_are_validated() {
        assert!(controls("never").check().is_ok());
        assert!(
            Controls {
                currency: None,
                ..controls("never")
            }
            .check()
            .is_err()
        );
        assert!(
            Controls {
                approval_mode: "sometimes".into(),
                ..controls("never")
            }
            .check()
            .is_err()
        );
        assert_eq!(
            scopes("orders catalog purchase cart").unwrap(),
            vec!["catalog", "cart", "purchase", "orders"]
        );
        assert!(scopes("purchase").is_err());
        assert!(scopes("catalog admin").is_err());
        assert!(scopes("").is_err());
        assert!(grantable(
            &["catalog".into(), "cart".into()],
            &["cart".into()]
        ));
        assert!(!grantable(&["catalog".into()], &["orders".into()]));
        assert!(!grantable(&["catalog".into()], &[]));
        let registered = vec!["https://agent.example/cb".to_string()];
        assert!(redirect_allowed(&registered, "https://agent.example/cb"));
        assert!(!redirect_allowed(&registered, "https://agent.example/cb/x"));
        assert!(!redirect_allowed(&registered, "https://agent.example/cb#f"));
        assert!(!redirect_allowed(
            &["http://agent.example/cb".to_string()],
            "http://agent.example/cb"
        ));
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(challenge_valid(challenge));
        assert!(pkce_matches(challenge, verifier));
        assert!(!pkce_matches(challenge, &verifier.replace('d', "e")));
        assert!(secret(ACCESS_PREFIX).starts_with("val_") && secret(ACCESS_PREFIX).len() == 68);
    }
}
