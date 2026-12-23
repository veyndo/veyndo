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

/// The receipt of a refused credential: the attempt is over and the credential was not used.
pub fn refused(mut receipt: Value, credential: &Value, refusal: &str) -> Value {
    receipt["status"] = json!("cancelled");
    receipt["confirmed"] = json!(true);
    receipt["delegatedCredential"] = json!({"credentialId":credential["credentialId"],"tokenDigest":credential["tokenDigest"],"consumed":false,"refusal":refusal});
    receipt
}

/// What a receipt says about the credential of its attempt. A payment that waits for its card has not used it; one that
/// ended without a charge refused it.
pub fn echo(receipt: &mut Value, credential: &Value, pi: &Value) {
    let mut echo =
        json!({"credentialId":credential["credentialId"],"tokenDigest":credential["tokenDigest"]});
    match receipt["status"].as_str().unwrap_or("") {
        "cancelled" => {
            let error = &pi["last_payment_error"];
            let text = |field: &str| error[field].as_str().unwrap_or("");
            echo["consumed"] = json!(false);
            echo["refusal"] = json!(refusal(text("code"), text("decline_code")));
        }
        "ready" => echo["consumed"] = json!(false),
        _ => {
            echo["consumed"] = json!(true);
            echo["providerRef"] = pi["id"].clone();
        }
    }
    receipt["delegatedCredential"] = echo;
}

/// The token of a credential that covers the attempt. A request that contradicts itself is invalid; a credential whose
/// limits do not reach is refused with the contract's reason.
pub fn check(inv: &crate::receipts::Invoice, d: &Value, now: i64) -> Outcome<String> {
    let token = d["token"]
        .as_str()
        .filter(|t| !t.is_empty() && t.len() <= 4096)
        .ok_or(Failure::Rejected("Delegated credential token required"))?;
    if d["kind"] != "shared_payment_token" {
        return Err(Failure::Credential("credential_unsupported"));
    }
    if d["tokenDigest"].as_str() != Some(sha256(token).as_str()) {
        return Err(Failure::Rejected("Delegated credential digest mismatch"));
    }
    let k = &d["constraints"];
    let refusal = if k["sellerAccountRef"]
        .as_str()
        .is_some_and(|r| r != inv.account_ref)
        || k["seller"]
            .as_str()
            .is_some_and(|s| s != inv.tenant && s != inv.account_ref)
    {
        "credential_seller_mismatch"
    } else if k["currency"]
        .as_str()
        .is_some_and(|c| !c.eq_ignore_ascii_case(&inv.currency))
    {
        "credential_currency_mismatch"
    } else if k["maxAmountMinor"].as_i64().is_some_and(|m| m < inv.amount) {
        "credential_amount_exceeded"
    } else if k["expiresAt"].as_i64().is_some_and(|e| e <= now) {
        "credential_expired"
    } else {
        return Ok(token.to_owned());
    };
    Err(Failure::Credential(refusal))
}

/// Adds the Stripe confirmation parameters of a credential that covers the attempt at the time `now`.
pub fn apply(c: &Call<'_>, d: &Value, now: i64, f: &mut Form, data: &mut Value) -> Outcome<()> {
    let token = check(&c.inv, d, now)?;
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
    fn a_credential_that_does_not_reach_names_the_reason_and_a_forged_one_is_invalid() {
        let mut forged = credential();
        forged["tokenDigest"] = json!("sha256:00");
        assert!(matches!(
            check(&invoice(), &forged, 1_700_000_000),
            Err(Failure::Rejected(_))
        ));
        let mut other = credential();
        other["kind"] = json!("network_token");
        assert_eq!(
            check(&invoice(), &other, 1_700_000_000),
            Err(Failure::Credential("credential_unsupported"))
        );
        for (key, value, refusal) in [
            (
                "sellerAccountRef",
                json!("sa_other"),
                "credential_seller_mismatch",
            ),
            ("seller", json!("atelier"), "credential_seller_mismatch"),
            ("currency", json!("USD"), "credential_currency_mismatch"),
            ("maxAmountMinor", json!(1000), "credential_amount_exceeded"),
            ("expiresAt", json!(1_600_000_000), "credential_expired"),
        ] {
            let mut d = credential();
            d["constraints"][key] = value;
            assert_eq!(
                check(&invoice(), &d, 1_700_000_000),
                Err(Failure::Credential(refusal)),
                "{key}"
            );
        }
        // The seller may be named by the shop or by its account at the provider.
        let mut account = credential();
        account["constraints"]["seller"] = json!("sa_ref");
        assert!(check(&invoice(), &account, 1_700_000_000).is_ok());
    }

    #[test]
    fn a_receipt_says_whether_the_credential_was_used() {
        let pi = json!({"id":"pi_1","last_payment_error":{"code":"card_declined","decline_code":"generic_decline"}});
        for (status, consumed, refusal) in [
            ("captured", true, None),
            ("authorized", true, None),
            ("pending", true, None),
            ("ready", false, None),
            ("cancelled", false, Some("credential_declined")),
        ] {
            let mut receipt = json!({"status":status});
            echo(&mut receipt, &credential(), &pi);
            let echo = &receipt["delegatedCredential"];
            assert_eq!(echo["consumed"], consumed, "{status}");
            assert_eq!(echo["refusal"].as_str(), refusal, "{status}");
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
