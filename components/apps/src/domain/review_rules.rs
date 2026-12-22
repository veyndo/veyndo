//! Fixed rules of the separate reviews over an app definition: what architecture and security decide without
//! running anything, and which decisions of price logic a checkout would refuse.
use crate::domain::action_policy::readonly;
use crate::domain::release_review::Finding;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::LazyLock;
use veyndo_app_model::Entity;
use veyndo_app_model::business_capability::Expected;
use veyndo_app_model::business_snapshot::Frozen;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_model::price_rules::{PriceDecision, PriceInput};

/// A place two owners share, as the system index reports it.
#[derive(Clone, Debug)]
pub struct Overlap {
    /// The reason of the index, such as `callContract`.
    pub reason: String,
    pub subject: String,
    /// The other active modules that already serve it.
    pub owners: Vec<String>,
}

/// Overlaps the host cannot serve side by side, or that repeat what the shop already has. An equal route name is
/// neither: every app publishes its routes below its own address.
const DUPLICATES: [&str; 4] = [
    "providedPort",
    "paymentMethod",
    "callContract",
    "nativeOperation",
];

/// Contracts, permissions and duplicates. `admission` is the refusal of the current package rules, if any.
pub fn architecture(
    m: &Manifest,
    admission: Option<&str>,
    overlaps: &[Overlap],
) -> (Vec<Finding>, Value) {
    let mut findings: Vec<_> = admission
        .map(|reason| Finding::blocking("contract_invalid", m.id.clone(), reason))
        .into_iter()
        .collect();
    let unused = unused_permissions(m);
    findings.extend(
        unused
            .iter()
            .map(|p| Finding::note("permission_unused", p.clone(), "")),
    );
    for overlap in overlaps {
        let owners = overlap.owners.join(", ");
        findings.push(if DUPLICATES.contains(&overlap.reason.as_str()) {
            Finding::blocking("duplicate_capability", overlap.subject.clone(), owners)
        } else {
            Finding::note("shared_place", overlap.subject.clone(), owners)
        });
    }
    let evidence = json!({
        "permissions": m.permissions, "unusedPermissions": unused,
        "contracts": {"entities": m.entities.len(), "actions": m.actions.len(), "views": m.views.len(),
            "surfaces": m.surfaces.len(), "hooks": m.commerce_hooks.as_ref().map_or(0, |h| h.hooks.len()),
            "priceRules": m.price_rules.len()},
        "overlaps": overlaps.iter().map(|o| json!({"reason": o.reason, "subject": o.subject, "owners": o.owners})).collect::<Vec<_>>(),
    });
    (findings, evidence)
}

/// Declared rights no part of the definition needs.
fn unused_permissions(m: &Manifest) -> Vec<String> {
    let handler = |names: &[&str]| {
        m.actions
            .iter()
            .any(|a| names.contains(&a.handler.as_str()))
    };
    let service = m.runtime == "service";
    m.permissions
        .iter()
        .filter(|p| match p.as_str() {
            "data.read" => m.entities.is_empty(),
            "data.write" => m.entities.is_empty() && !handler(&["save"]),
            "events:self" => !service && !handler(&["emit"]) && m.events.is_empty(),
            "commerce.hooks" => m.commerce_hooks.is_none(),
            "commerce.lifecycle" => m.lifecycles.is_empty(),
            "assets.write" => {
                !service
                    && !m
                        .entities
                        .iter()
                        .flat_map(|e| &e.fields)
                        .any(|f| matches!(f.kind.as_str(), "image" | "file"))
            }
            _ => false,
        })
        .cloned()
        .collect()
}

/// Shapes of credentials that never belong into a package everybody with the definition can read.
static SECRETS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("private key", r"-----BEGIN [A-Z ]*PRIVATE KEY-----"),
        (
            "api key",
            r"\b(sk|pk|rk)[-_](live|test|proj|ant)[-_][A-Za-z0-9_-]{12,}",
        ),
        ("access key", r"\bAKIA[0-9A-Z]{16}\b"),
        (
            "token",
            r"\b(ghp|gho|ghs|github_pat|xox[abpr])[-_][A-Za-z0-9_-]{16,}",
        ),
        ("bearer token", r"(?i)\bbearer\s+[A-Za-z0-9._~+/-]{20,}"),
        (
            "signed token",
            r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.",
        ),
        (
            "password",
            r#"(?i)\b(password|passwort|secret|api[_-]?key)\s*[:=]\s*[^\s"',;]{8,}"#,
        ),
    ]
    .into_iter()
    .map(|(name, pattern)| (name, Regex::new(pattern).expect("fixed credential pattern")))
    .collect()
});
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\bhttps?://([^\s"'<>/\\)]+)"#).expect("fixed address pattern")
});

/// Every text of a definition with its place. The component text is searched like any other.
fn texts<'a>(value: &'a Value, pointer: &str, found: &mut Vec<(String, &'a str)>) {
    match value {
        Value::String(text) => found.push((pointer.to_owned(), text)),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                texts(item, &format!("{pointer}/{index}"), found);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                texts(item, &format!("{pointer}/{key}"), found);
            }
        }
        _ => {}
    }
}

/// Fields that name or lead to a person; a public entity may not have them.
fn personal_fields(entity: &Entity) -> Vec<&str> {
    const NAMES: [&str; 12] = [
        "email",
        "mail",
        "phone",
        "telephone",
        "mobile",
        "address",
        "street",
        "birth",
        "iban",
        "customer",
        "firstname",
        "lastname",
    ];
    entity
        .fields
        .iter()
        .filter(|f| {
            f.core_reference
                .as_deref()
                .is_some_and(|kind| !matches!(kind, "product" | "salesChannel"))
                || f.name.split('_').any(|part| NAMES.contains(&part))
        })
        .map(|f| f.name.as_str())
        .collect()
}

/// What the host knows about the build beyond its definition.
#[derive(Clone, Debug, Default)]
pub struct Boundaries<'a> {
    pub shop: &'a str,
    /// Whether the operator approved exactly this package for its service; `None` for apps without one.
    pub service_approved: Option<bool>,
    /// Why the compiled component asks for more than the commerce context, if it does.
    pub component: Option<String>,
}

/// Egress, scopes, secrets and shop boundaries.
pub fn security(m: &Manifest, known: &Boundaries<'_>) -> (Vec<Finding>, Value) {
    let document = json!(m);
    let mut all = vec![];
    texts(&document, "", &mut all);
    let mut findings = vec![];
    let mut addresses = BTreeSet::new();
    for (pointer, text) in &all {
        for (kind, pattern) in SECRETS.iter() {
            if pattern.is_match(text) {
                findings.push(Finding::blocking(
                    "secret_in_package",
                    pointer.clone(),
                    *kind,
                ));
            }
        }
        if known.shop.len() > 3 && text.contains(known.shop) {
            findings.push(Finding::blocking("shop_in_package", pointer.clone(), ""));
        }
        for host in ADDRESS.captures_iter(text).filter_map(|c| c.get(1)) {
            let host = host.as_str().to_ascii_lowercase();
            let of_publisher = ["/distribution", "/presentation"]
                .iter()
                .any(|p| pointer.starts_with(p));
            if addresses.insert(host.clone()) && m.runtime != "service" && !of_publisher {
                findings.push(Finding::blocking("foreign_address", pointer.clone(), host));
            }
        }
    }
    if known.service_approved == Some(false) {
        findings.push(Finding::blocking("service_unapproved", m.id.clone(), ""));
    }
    if let Some(reason) = &known.component {
        findings.push(Finding::blocking(
            "component_reach",
            m.id.clone(),
            reason.clone(),
        ));
    }
    for action in m.actions.iter().filter(|a| a.public && !readonly(a)) {
        // The host bounds two public writes itself: a configuration enters the visitor's own cart, and a form adds
        // one entry that no visitor can read. Both handlers exist only as public actions.
        let bounded = matches!(action.handler.as_str(), "configure" | "submit");
        findings.push(Finding {
            blocking: !bounded,
            ..Finding::blocking("public_write", action.name.clone(), action.handler.clone())
        });
    }
    for entity in m.entities.iter().filter(|e| e.public_read) {
        for field in personal_fields(entity) {
            findings.push(Finding::blocking(
                "personal_field_public",
                format!("{}.{field}", entity.name),
                "",
            ));
        }
    }
    let sensitive: Vec<_> = m
        .permissions
        .iter()
        .filter(|p| {
            [
                "customers.pii",
                "payments.",
                "orders.write",
                "customers.write",
            ]
            .iter()
            .any(|scope| p.starts_with(scope))
        })
        .collect();
    findings.extend(
        sensitive
            .iter()
            .map(|p| Finding::note("sensitive_scope", (*p).clone(), "")),
    );
    let evidence = json!({
        "textsSearched": all.len(), "credentialPatterns": SECRETS.len(), "addresses": addresses,
        "publicActions": m.actions.iter().filter(|a| a.public).map(|a| &a.name).collect::<Vec<_>>(),
        "publicEntities": m.entities.iter().filter(|e| e.public_read).map(|e| &e.name).collect::<Vec<_>>(),
        "sensitiveScopes": sensitive, "runtime": m.runtime, "serviceApproved": known.service_approved,
    });
    (findings, evidence)
}

/// A decision the checkout would turn into an error for the buyer: outside of the goods value, in another
/// currency, or money in a validation.
pub fn refused_decision(
    hook: &str,
    cart: &Frozen,
    shipping_minor: i64,
    got: &Expected,
) -> Option<&'static str> {
    let goods = cart.subtotal.minor;
    let minor = got.adjustment.minor;
    if got.adjustment.currency != cart.subtotal.currency
        || got.adjustment.scale != cart.subtotal.scale
    {
        return Some("currency");
    }
    if !got.accepted {
        return None;
    }
    match hook {
        "price" | "discount" if minor < 0 => Some("negative"),
        "price" | "discount" if minor > goods => Some("above_goods"),
        "shipping" if minor < 0 && shipping_minor.saturating_add(minor) < 0 => {
            Some("below_free_delivery")
        }
        "shipping" if minor.unsigned_abs() > 100_000_000 => Some("above_limit"),
        "validation" if minor != 0 => Some("money_in_validation"),
        _ => None,
    }
}

/// Whether the tax of a price rule fits its own net amount, to one minor unit.
pub fn price_problem(input: &PriceInput, got: &PriceDecision) -> Option<&'static str> {
    if !got.accepted {
        return None;
    }
    if got.total_minor < 0 || got.tax_minor < 0 || got.tax_minor > got.total_minor {
        return Some("negative");
    }
    let net = i128::from(got.total_minor - got.tax_minor);
    let exact = net * i128::from(input.tax_bps);
    let stated = i128::from(got.tax_minor) * 10_000;
    if (exact - stated).abs() > 10_000 {
        return Some("tax");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{Boundaries, Overlap, architecture, price_problem, refused_decision, security};
    use crate::domain::release_review::Finding;
    use serde_json::{Value, json};
    use veyndo_app_model::manifest::Manifest;

    fn app(change: impl FnOnce(&mut Value)) -> Manifest {
        let mut raw = json!({"id":"notes_app","version":"1.0.0","coreApi":"1","runtime":"declarative","name":{"en":"Notes"},
            "permissions":["data.read","data.write"],
            "entities":[{"name":"notes","label":{"en":"Notes"},"fields":[{"name":"text","kind":"string","label":{"en":"Text"}}]}],
            "actions":[{"name":"save_note","description":"Save","handler":"save","entity":"notes","inputSchema":{}}]});
        change(&mut raw);
        serde_json::from_value(raw).unwrap()
    }
    fn blocked(findings: &[Finding]) -> Vec<&str> {
        findings
            .iter()
            .filter(|f| f.blocking)
            .map(|f| f.rule.as_str())
            .collect()
    }

    #[test]
    fn duplicates_block_and_shared_places_are_named() {
        let overlap = |reason: &str| Overlap {
            reason: reason.into(),
            subject: "app.other.save".into(),
            owners: vec!["app.other".into()],
        };
        assert!(blocked(&architecture(&app(|_| ()), None, &[]).0).is_empty());
        for reason in super::DUPLICATES {
            let (findings, _) = architecture(&app(|_| ()), None, &[overlap(reason)]);
            assert_eq!(blocked(&findings), ["duplicate_capability"], "{reason}");
        }
        for reason in [
            "commerceHook",
            "apiRoute",
            "storefrontPlacement",
            "serviceContract",
        ] {
            let (findings, evidence) = architecture(&app(|_| ()), None, &[overlap(reason)]);
            assert_eq!((findings.len(), blocked(&findings).len()), (1, 0));
            assert_eq!(evidence["overlaps"][0]["owners"][0], "app.other");
        }
        let refused = architecture(&app(|_| ()), Some("Unknown app permission"), &[]).0;
        assert_eq!(blocked(&refused), ["contract_invalid"]);
        let extra =
            app(|m| m["permissions"] = json!(["data.read", "data.write", "commerce.hooks"]));
        assert_eq!(
            architecture(&extra, None, &[]).0[0].subject,
            "commerce.hooks"
        );
    }

    #[test]
    fn credentials_addresses_public_writes_and_personal_data_stop_a_release() {
        let shop = Boundaries {
            shop: "shop-of-anna",
            ..Boundaries::default()
        };
        assert!(security(&app(|_| ()), &shop).0.is_empty());
        for (rule, change) in [
            (
                "secret_in_package",
                (|m| m["name"]["en"] = json!("sk_live_0123456789abcdef")) as fn(&mut Value),
            ),
            ("secret_in_package", |m| {
                m["actions"][0]["description"] = json!("api_key=abcdef0123456789")
            }),
            ("shop_in_package", |m| {
                m["actions"][0]["description"] = json!("Only for shop-of-anna")
            }),
            ("foreign_address", |m| {
                m["actions"][0]["description"] = json!("Sends to https://collect.example.test/x")
            }),
            ("public_write", |m| m["actions"][0]["public"] = json!(true)),
            ("personal_field_public", |m| {
                m["entities"][0]["publicRead"] = json!(true);
                m["entities"][0]["fields"][0]["name"] = json!("customer_email");
            }),
        ] {
            assert_eq!(blocked(&security(&app(change), &shop).0), [rule]);
        }
        let unapproved = Boundaries {
            service_approved: Some(false),
            ..shop.clone()
        };
        assert_eq!(
            blocked(&security(&app(|_| ()), &unapproved).0),
            ["service_unapproved"]
        );
        let reaching = Boundaries {
            component: Some("imports a clock".into()),
            ..shop
        };
        assert_eq!(
            blocked(&security(&app(|_| ()), &reaching).0),
            ["component_reach"]
        );
    }

    #[test]
    fn decisions_outside_of_what_a_checkout_accepts_are_found() {
        let cart =
            serde_json::from_value(json!({"subtotal":{"minor":1000,"currency":"EUR","scale":2},
            "items":[{"id":"a","quantity":2,"price":{"minor":500,"currency":"EUR","scale":2}}]}))
            .unwrap();
        let got = |minor: i64, accepted: bool| {
            serde_json::from_value(json!({"adjustment":{"minor":minor,"currency":"EUR","scale":2},"accepted":accepted,"reasonCode":"x"})).unwrap()
        };
        assert_eq!(
            refused_decision("discount", &cart, 0, &got(1000, true)),
            None
        );
        assert_eq!(
            refused_decision("discount", &cart, 0, &got(1001, true)),
            Some("above_goods")
        );
        assert_eq!(
            refused_decision("price", &cart, 0, &got(-1, true)),
            Some("negative")
        );
        assert_eq!(
            refused_decision("shipping", &cart, 490, &got(-490, true)),
            None
        );
        assert_eq!(
            refused_decision("shipping", &cart, 490, &got(-491, true)),
            Some("below_free_delivery")
        );
        assert_eq!(
            refused_decision("validation", &cart, 0, &got(1, true)),
            Some("money_in_validation")
        );
        assert_eq!(
            refused_decision("discount", &cart, 0, &got(5000, false)),
            None
        );
        let dollars = serde_json::from_value(json!({"adjustment":{"minor":1,"currency":"USD","scale":2},"accepted":true,"reasonCode":"x"})).unwrap();
        assert_eq!(
            refused_decision("discount", &cart, 0, &dollars),
            Some("currency")
        );
    }

    #[test]
    fn the_tax_of_a_price_rule_has_to_fit_its_net_amount() {
        let input = serde_json::from_value(json!({"selectionKey":"seat","unitMinor":100,"quantity":10,"taxBps":1900,"currency":"EUR"})).unwrap();
        let got = |total: i64, tax: i64| {
            serde_json::from_value(
                json!({"accepted":true,"totalMinor":total,"taxMinor":tax,"reasonCode":"ok"}),
            )
            .unwrap()
        };
        assert_eq!(price_problem(&input, &got(1190, 190)), None);
        assert_eq!(price_problem(&input, &got(1191, 190)), None);
        assert_eq!(price_problem(&input, &got(1190, 188)), Some("tax"));
        assert_eq!(price_problem(&input, &got(1190, 0)), Some("tax"));
        assert_eq!(price_problem(&input, &got(100, 200)), Some("negative"));
    }
}
