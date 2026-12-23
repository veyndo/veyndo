//! The Stripe side of the manifest's payment methods: which payment method types a PaymentIntent offers, which support manual capture and which account capability enables them.

/// One manifest method of the Stripe app.
#[derive(Debug, PartialEq, Eq)]
pub struct Method {
    /// The manifest method id.
    pub id: &'static str,
    /// Explicit `payment_method_types`; empty means `automatic_payment_methods[enabled]=true`.
    pub types: &'static [&'static str],
    /// Whether every type supports `capture_method=manual` (authorize intent, void, multicapture).
    pub manual_capture: bool,
    /// Whether the card network supports multicapture and incremental authorization requests.
    pub card: bool,
    /// Whether the method requires a Stripe Customer (bank transfers, saved methods).
    pub needs_customer: bool,
    /// The account capability that must be active for the method.
    pub capability: &'static str,
}

pub const METHODS: &[Method] = &[
    Method {
        id: "checkout",
        types: &[],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "card_payments",
    },
    Method {
        id: "card",
        types: &["card"],
        manual_capture: true,
        card: true,
        needs_customer: false,
        capability: "card_payments",
    },
    Method {
        id: "link",
        types: &["link", "card"],
        manual_capture: true,
        card: true,
        needs_customer: false,
        capability: "link_payments",
    },
    Method {
        id: "sepa_debit",
        types: &["sepa_debit"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "sepa_debit_payments",
    },
    Method {
        id: "ideal",
        types: &["ideal"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "ideal_payments",
    },
    Method {
        id: "bancontact",
        types: &["bancontact"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "bancontact_payments",
    },
    Method {
        id: "eps",
        types: &["eps"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "eps_payments",
    },
    Method {
        id: "p24",
        types: &["p24"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "p24_payments",
    },
    Method {
        id: "blik",
        types: &["blik"],
        manual_capture: false,
        card: false,
        needs_customer: false,
        capability: "blik_payments",
    },
    Method {
        id: "klarna",
        types: &["klarna"],
        manual_capture: true,
        card: false,
        needs_customer: false,
        capability: "klarna_payments",
    },
    Method {
        id: "affirm",
        types: &["affirm"],
        manual_capture: true,
        card: false,
        needs_customer: false,
        capability: "affirm_payments",
    },
    Method {
        id: "afterpay_clearpay",
        types: &["afterpay_clearpay"],
        manual_capture: true,
        card: false,
        needs_customer: false,
        capability: "afterpay_clearpay_payments",
    },
    Method {
        id: "bank_transfer",
        types: &["customer_balance"],
        manual_capture: false,
        card: false,
        needs_customer: true,
        capability: "bank_transfer_payments",
    },
    Method {
        id: "terminal",
        types: &["card_present"],
        manual_capture: true,
        card: false,
        needs_customer: false,
        capability: "card_payments",
    },
];

/// The method ids the package a shop installed declares; an account never reports a method that version lacks.
pub fn declared(version: &str) -> Vec<String> {
    let manifest = match version {
        "1.0.0" => include_str!("../manifest-1.0.0.json"),
        _ => include_str!("../manifest.json"),
    };
    let manifest: serde_json::Value = serde_json::from_str(manifest).unwrap_or_default();
    manifest["paymentProvider"]["methods"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|m| m["id"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The method of a manifest method id (the core sends the manifest id, never the checkout id).
pub fn find(id: &str) -> Option<&'static Method> {
    METHODS.iter().find(|m| m.id == id)
}

/// The method ids an account can use given its Stripe capability states, limited to `declared`.
pub fn enabled(capabilities: &serde_json::Value, declared: &[&str]) -> Vec<&'static str> {
    METHODS
        .iter()
        .filter(|m| declared.contains(&m.id))
        .filter(|m| capabilities[m.capability] == "active")
        .map(|m| m.id)
        .collect()
}

/// The capture method of a new PaymentIntent for the attempt's frozen intent.
pub fn capture_method(method: &Method, intent: &str) -> Result<&'static str, &'static str> {
    match (intent, method.manual_capture) {
        ("authorize", true) => Ok("manual"),
        ("authorize", false) => Err("This Stripe method cannot authorize before capture"),
        // Asynchronous capture keeps fees and balance transactions off the confirmation path.
        _ => Ok("automatic_async"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn manifest_and_prefixed_ids_resolve_and_unknown_ids_do_not() {
        assert_eq!(find("card").unwrap().types, &["card"]);
        assert!(find("stripe-sepa-debit").is_none());
        assert!(find("bitcoin").is_none());
        assert!(find("checkout").unwrap().types.is_empty());
    }

    #[test]
    fn every_declared_manifest_method_has_a_stripe_mapping() {
        for (version, count) in [("1.0.0", 13), ("1.1.0", 14)] {
            let declared = declared(version);
            assert_eq!(declared.len(), count, "{version}");
            for id in &declared {
                assert!(find(id).is_some(), "{id}");
            }
        }
        assert!(!declared("1.0.0").contains(&"terminal".to_owned()));
    }

    #[test]
    fn only_active_capabilities_enable_declared_methods() {
        let caps = json!({"card_payments":"active","ideal_payments":"pending","sepa_debit_payments":"active"});
        assert_eq!(
            enabled(&caps, &["card", "checkout", "ideal", "sepa_debit"]),
            vec!["checkout", "card", "sepa_debit"]
        );
        assert!(enabled(&caps, &["klarna"]).is_empty());
    }

    #[test]
    fn authorization_needs_a_manual_capture_method() {
        assert_eq!(
            capture_method(find("card").unwrap(), "authorize"),
            Ok("manual")
        );
        assert_eq!(
            capture_method(find("klarna").unwrap(), "authorize"),
            Ok("manual")
        );
        assert!(capture_method(find("ideal").unwrap(), "authorize").is_err());
        assert_eq!(
            capture_method(find("ideal").unwrap(), "capture"),
            Ok("automatic_async")
        );
    }
}
