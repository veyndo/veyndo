//! Agent-delegated credentials on a new PaymentIntent: Stripe Shared Payment Tokens are confirmed once with the core's echo identity; the token itself is never stored.
use crate::failure::{Failure, Outcome};
use crate::form::Form;
use crate::intents::Call;
use serde_json::{Value, json};

fn sha256(token: &str) -> String {
    use sha2::Digest;
    format!("sha256:{:x}", sha2::Sha256::digest(token.as_bytes()))
}

/// The refusal code of the delegated credential contract for a Stripe error.
pub fn refusal(code: &str, decline: &str) -> &'static str {
    if code.contains("expired") {
        "credential_expired"
    } else if code.contains("amount") || decline == "amount_too_large" {
        "credential_amount_exceeded"
    } else if code.contains("currency") {
        "credential_currency_mismatch"
    } else if code.contains("already") || code.contains("used") {
        "credential_already_used"
    } else if code.contains("unsupported") || code.contains("payment_method_unactivated") {
        "credential_unsupported"
    } else {
        "credential_declined"
    }
}

/// Checks the credential against the attempt and adds the Stripe confirmation parameters.
pub fn check(inv: &crate::receipts::Invoice, d: &Value, now: i64) -> Outcome<String> {
    let token = d["token"]
        .as_str()
        .filter(|t| !t.is_empty() && t.len() <= 4096)
        .ok_or(Failure::Rejected("Delegated credential token required"))?;
    if d["kind"] != "shared_payment_token" {
        return Err(Failure::Rejected(
            "Only Stripe shared payment tokens are supported",
        ));
    }
    if d["tokenDigest"].as_str() != Some(sha256(token).as_str()) {
        return Err(Failure::Rejected("Delegated credential digest mismatch"));
    }
    let k = &d["constraints"];
    if k["sellerAccountRef"]
        .as_str()
        .is_some_and(|r| r != inv.account_ref)
        || k["seller"].as_str().is_some_and(|s| s != inv.tenant)
        || k["currency"].as_str().is_some_and(|c| c != inv.currency)
        || k["maxAmountMinor"].as_i64().is_some_and(|m| m < inv.amount)
        || k["expiresAt"].as_i64().is_some_and(|e| e <= now)
    {
        return Err(Failure::Rejected(
            "Delegated credential constraints do not cover this attempt",
        ));
    }
    Ok(token.to_owned())
}

pub fn apply(c: &Call<'_>, d: &Value, f: &mut Form, data: &mut Value) -> Outcome<()> {
    let token = check(&c.inv, d, crate::tokens::now())?;
    f.set("payment_method_data[shared_payment_granted_token]", token)
        .set("confirm", "true");
    if c.method.types.is_empty() {
        f.set("automatic_payment_methods[allow_redirects]", "never");
    }
    data["delegated"] =
        json!({"credentialId":d["credentialId"],"tokenDigest":d["tokenDigest"],"kind":d["kind"]});
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receipts::tests::invoice;

    fn credential() -> Value {
        json!({"credentialId":"dcr_1","kind":"shared_payment_token","scheme":"stripe","token":"spt_123","tokenDigest":sha256("spt_123"),"constraints":{"seller":"workshop","sellerAccountRef":"sa_ref","maxAmountMinor":2000,"currency":"EUR","expiresAt":2_000_000_000}})
    }

    #[test]
    fn a_matching_shared_payment_token_is_accepted() {
        assert_eq!(
            check(&invoice(), &credential(), 1_700_000_000).unwrap(),
            "spt_123"
        );
    }

    #[test]
    fn foreign_expired_insufficient_or_forged_credentials_are_refused() {
        for (path, value) in [
            ("tokenDigest", json!("sha256:00")),
            ("kind", json!("network_token")),
        ] {
            let mut d = credential();
            d[path] = value;
            assert!(check(&invoice(), &d, 1_700_000_000).is_err(), "{path}");
        }
        for (key, value) in [
            ("sellerAccountRef", json!("sa_other")),
            ("seller", json!("atelier")),
            ("currency", json!("USD")),
            ("maxAmountMinor", json!(1000)),
            ("expiresAt", json!(1_600_000_000)),
        ] {
            let mut d = credential();
            d["constraints"][key] = value;
            assert!(check(&invoice(), &d, 1_700_000_000).is_err(), "{key}");
        }
    }

    #[test]
    fn stripe_errors_map_to_contract_refusals() {
        assert_eq!(
            refusal("shared_payment_token_expired", ""),
            "credential_expired"
        );
        assert_eq!(
            refusal("card_declined", "generic_decline"),
            "credential_declined"
        );
        assert_eq!(
            refusal("amount_too_large", ""),
            "credential_amount_exceeded"
        );
    }
}
