//! Delegated payment credentials: the constraints Core checks before a credential reaches a provider, the evidence the provider RPC carries and the exact echo a financial receipt must return. Pure.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use veyndo_core::agent_purchase::{AgentIdentity, CREDENTIAL_KINDS, DelegatedCredential};

/// The refusal codes of a credential, shared by Core and providers.
pub const REFUSALS: &[&str] = &[
    "credential_expired",
    "credential_amount_exceeded",
    "credential_seller_mismatch",
    "credential_already_used",
    "credential_currency_mismatch",
    "credential_declined",
    "credential_unsupported",
    "credential_session_mismatch",
];

/// `sha256:<hex>` of the token bytes; the only form of the token Core keeps after use.
pub fn digest(token: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(token.as_bytes()))
}

/// The purchase a credential is checked against.
pub struct Charge<'a> {
    pub tenant: &'a str,
    /// The provider merchant account of the attempt; an allowance may name it as the seller.
    pub account_ref: Option<&'a str>,
    pub cart_id: &'a str,
    pub amount_minor: i64,
    pub currency: &'a str,
    pub now: i64,
}

/// Checks a credential's own constraints against the purchase; the first violated constraint is the refusal.
pub fn admit(c: &DelegatedCredential, charge: &Charge<'_>) -> Result<(), &'static str> {
    let k = &c.constraints;
    if !CREDENTIAL_KINDS.contains(&c.kind.as_str())
        || c.token.is_empty()
        || c.token.len() > 8192
        || c.scheme.is_empty()
        || c.scheme.len() > 60
    {
        return Err("credential_unsupported");
    }
    if k.expires_at <= charge.now {
        return Err("credential_expired");
    }
    if k.seller != charge.tenant && Some(k.seller.as_str()) != charge.account_ref {
        return Err("credential_seller_mismatch");
    }
    if !k.currency.eq_ignore_ascii_case(charge.currency) {
        return Err("credential_currency_mismatch");
    }
    if k.max_amount_minor < charge.amount_minor || charge.amount_minor <= 0 {
        return Err("credential_amount_exceeded");
    }
    if k.checkout_session_id
        .as_deref()
        .is_some_and(|id| id != charge.cart_id)
    {
        return Err("credential_session_mismatch");
    }
    Ok(())
}

/// The credential evidence frozen on the attempt and sent to the provider as `input.delegatedCredential`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Presented {
    pub credential_id: String,
    pub kind: String,
    pub scheme: String,
    /// Erased once the provider confirmed the outcome; the digest remains.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub token_digest: String,
    pub constraints: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mandates: Option<Value>,
}

impl Presented {
    /// The provider-facing evidence of a credential the agent presented for an attempt.
    pub fn of(
        id: &str,
        c: &DelegatedCredential,
        account_ref: &Value,
        agent: Option<&AgentIdentity>,
        mandates: Option<Value>,
    ) -> Self {
        let mut constraints = serde_json::to_value(&c.constraints).unwrap_or(Value::Null);
        if let Some(o) = constraints.as_object_mut() {
            o.insert("sellerAccountRef".into(), account_ref.clone());
        }
        Presented {
            credential_id: id.into(),
            kind: c.kind.clone(),
            scheme: c.scheme.clone(),
            token: Some(c.token.clone()),
            token_digest: digest(&c.token),
            constraints,
            agent: agent.cloned(),
            mandates,
        }
    }
}

/// The provider's echo of the credential in a receipt.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Echo {
    credential_id: Option<String>,
    token_digest: Option<String>,
    consumed: Option<bool>,
    provider_ref: Option<String>,
    refusal: Option<String>,
}

/// What a receipt says about the credential.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No credential was presented for this attempt.
    None,
    Consumed {
        provider_ref: Option<String>,
    },
    Refused {
        code: String,
    },
}

/// Checks the exact echo: identity and digest must match; financial success requires `consumed:true`; a refusal must name a known code.
pub fn check_echo(
    presented: Option<&Presented>,
    receipt: &Value,
    status: &str,
) -> Result<Outcome, &'static str> {
    let Some(p) = presented else {
        return Ok(Outcome::None);
    };
    let Some(echo) = receipt.get("delegatedCredential") else {
        // Pending/ready receipts before the provider used the credential may omit the echo.
        return if ["pending", "ready"].contains(&status) {
            Ok(Outcome::None)
        } else {
            Err("Delegated credential echo missing")
        };
    };
    let echo: Echo =
        serde_json::from_value(echo.clone()).map_err(|_| "Malformed delegated credential echo")?;
    if echo.credential_id.as_deref() != Some(p.credential_id.as_str())
        || echo.token_digest.as_deref() != Some(p.token_digest.as_str())
    {
        return Err("Delegated credential echo mismatch");
    }
    if echo
        .provider_ref
        .as_deref()
        .is_some_and(|r| r.is_empty() || r.len() > 200)
    {
        return Err("Invalid delegated credential provider reference");
    }
    match (echo.consumed, echo.refusal) {
        (Some(true), None) => Ok(Outcome::Consumed {
            provider_ref: echo.provider_ref,
        }),
        (Some(false), Some(code)) if REFUSALS.contains(&code.as_str()) => {
            if ["authorized", "captured", "partially_captured", "approved"].contains(&status) {
                Err("A refused credential cannot settle a payment")
            } else {
                Ok(Outcome::Refused { code })
            }
        }
        (Some(false), None) if ["pending", "ready"].contains(&status) => Ok(Outcome::None),
        _ => Err("Delegated credential echo inconsistent with the receipt"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Charge, Outcome, Presented, admit, check_echo, digest};
    use serde_json::json;
    use veyndo_core::agent_purchase::{CredentialConstraints, DelegatedCredential};

    fn credential() -> DelegatedCredential {
        DelegatedCredential {
            kind: "shared_payment_token".into(),
            scheme: "stripe".into(),
            token: "spt_123".into(),
            constraints: CredentialConstraints {
                seller: "shop".into(),
                max_amount_minor: 6000,
                currency: "EUR".into(),
                expires_at: 2000,
                single_use: true,
                checkout_session_id: Some("cart-1".into()),
                declared: true,
            },
        }
    }

    fn charge(amount: i64) -> Charge<'static> {
        Charge {
            tenant: "shop",
            account_ref: Some("acct_1"),
            cart_id: "cart-1",
            amount_minor: amount,
            currency: "EUR",
            now: 1000,
        }
    }

    #[test]
    fn every_constraint_refuses_with_its_own_code() {
        assert_eq!(admit(&credential(), &charge(5990)), Ok(()));
        assert_eq!(
            admit(&credential(), &charge(6001)),
            Err("credential_amount_exceeded")
        );
        let mut c = credential();
        c.constraints.seller = "other".into();
        assert_eq!(admit(&c, &charge(10)), Err("credential_seller_mismatch"));
        c.constraints.seller = "acct_1".into();
        assert_eq!(admit(&c, &charge(10)), Ok(()));
        let mut c = credential();
        c.constraints.expires_at = 1000;
        assert_eq!(admit(&c, &charge(10)), Err("credential_expired"));
        let mut c = credential();
        c.constraints.currency = "USD".into();
        assert_eq!(admit(&c, &charge(10)), Err("credential_currency_mismatch"));
        let mut c = credential();
        c.constraints.checkout_session_id = Some("cart-2".into());
        assert_eq!(admit(&c, &charge(10)), Err("credential_session_mismatch"));
        let mut c = credential();
        c.kind = "card_number".into();
        assert_eq!(admit(&c, &charge(10)), Err("credential_unsupported"));
    }

    #[test]
    fn a_receipt_must_echo_the_exact_credential() {
        let p = Presented::of("dcr_1", &credential(), &json!("acct"), None, None);
        assert_eq!(p.token_digest, digest("spt_123"));
        assert_eq!(p.constraints["sellerAccountRef"], "acct");
        let ok = json!({"delegatedCredential":{"credentialId":"dcr_1","tokenDigest":p.token_digest,"consumed":true,"providerRef":"pi_1"}});
        assert_eq!(
            check_echo(Some(&p), &ok, "captured"),
            Ok(Outcome::Consumed {
                provider_ref: Some("pi_1".into())
            })
        );
        assert!(check_echo(Some(&p), &json!({}), "captured").is_err());
        assert_eq!(check_echo(Some(&p), &json!({}), "ready"), Ok(Outcome::None));
        assert_eq!(check_echo(None, &json!({}), "captured"), Ok(Outcome::None));
        let mut wrong = ok.clone();
        wrong["delegatedCredential"]["tokenDigest"] = json!("sha256:00");
        assert!(check_echo(Some(&p), &wrong, "captured").is_err());
        let mut other = ok.clone();
        other["delegatedCredential"]["credentialId"] = json!("dcr_2");
        assert!(check_echo(Some(&p), &other, "authorized").is_err());
        let refused = json!({"delegatedCredential":{"credentialId":"dcr_1","tokenDigest":p.token_digest,"consumed":false,"refusal":"credential_declined"}});
        assert_eq!(
            check_echo(Some(&p), &refused, "cancelled"),
            Ok(Outcome::Refused {
                code: "credential_declined".into()
            })
        );
        assert!(check_echo(Some(&p), &refused, "captured").is_err());
        let mut unknown = refused.clone();
        unknown["delegatedCredential"]["refusal"] = json!("whatever");
        assert!(check_echo(Some(&p), &unknown, "cancelled").is_err());
        let unconsumed = json!({"delegatedCredential":{"credentialId":"dcr_1","tokenDigest":p.token_digest,"consumed":false}});
        assert!(check_echo(Some(&p), &unconsumed, "captured").is_err());
    }
}
