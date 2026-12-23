//! Operator service authority is bound to immutable package content, never to a merchant-chosen ID.
use crate::domain::service_endpoint::{Audience, entry};
use serde::Deserialize;
use serde_json::Value;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document::view;
use veyndo_core::{Error, Result, StatusCode};

/// The first-party packages this server bundles, by app ID.
const BUNDLED: &[(&str, &str)] = &[
    (
        "site_builder",
        include_str!("../../../../extensions/apps/site-builder/manifest.json"),
    ),
    (
        "site_forms",
        include_str!("../../../../extensions/apps/site-forms/manifest.json"),
    ),
    (
        "migration",
        include_str!("../../../../extensions/apps/migration/manifest.json"),
    ),
    (
        "marketplaces",
        include_str!("../../../../extensions/apps/marketplaces/manifest.json"),
    ),
    (
        "engraving",
        include_str!("../../../../extensions/apps/engraving/manifest.json"),
    ),
    (
        "storyfront",
        include_str!("../../../../extensions/apps/storyfront/manifest.json"),
    ),
    (
        "paypal",
        include_str!("../../../../extensions/apps/paypal/manifest.json"),
    ),
    (
        "shopware_payments",
        include_str!("../../../../extensions/apps/shopware-payments/manifest.json"),
    ),
    (
        "stripe",
        include_str!("../../../../extensions/apps/stripe/manifest.json"),
    ),
    (
        "google_analytics",
        include_str!("../../../../extensions/apps/google-analytics/manifest.json"),
    ),
    (
        "gmail",
        include_str!("../../../../extensions/apps/gmail/manifest.json"),
    ),
    (
        "email",
        include_str!("../../../../extensions/apps/email/manifest.json"),
    ),
    (
        "slack",
        include_str!("../../../../extensions/apps/slack/manifest.json"),
    ),
    (
        "vercel",
        include_str!("../../../../extensions/apps/vercel/manifest.json"),
    ),
    (
        "klaviyo",
        include_str!("../../../../extensions/apps/klaviyo/manifest.json"),
    ),
    (
        "hubspot",
        include_str!("../../../../extensions/apps/hubspot/manifest.json"),
    ),
    (
        "contentful",
        include_str!("../../../../extensions/apps/contentful/manifest.json"),
    ),
    (
        "algolia",
        include_str!("../../../../extensions/apps/algolia/manifest.json"),
    ),
    (
        "google_merchant",
        include_str!("../../../../extensions/apps/google-merchant/manifest.json"),
    ),
    (
        "meta_catalog",
        include_str!("../../../../extensions/apps/meta-catalog/manifest.json"),
    ),
    (
        "openai_feed",
        include_str!("../../../../extensions/apps/openai-feed/manifest.json"),
    ),
];
/// The bundled manifest of a first-party app.
pub fn built_in(id: &str) -> Option<&'static str> {
    BUNDLED.iter().find(|(app, _)| *app == id).map(|(_, m)| *m)
}
/// The identifiers of the bundled first-party packages.
pub fn bundled_ids() -> impl Iterator<Item = &'static str> {
    BUNDLED.iter().map(|(app, _)| *app)
}
/// Every bundled first-party package, which a shop can install without a download.
pub fn bundled() -> impl Iterator<Item = &'static str> {
    BUNDLED.iter().map(|(_, manifest)| *manifest)
}
/// The manifest a first-party app shipped with before it moved into its package folder.
pub fn legacy_built_in(id: &str) -> Option<&'static str> {
    match id {
        "engraving" => Some(include_str!(
            "../../../../reference/app-manifests/engraving.json"
        )),
        "storyfront" => Some(include_str!(
            "../../../../reference/app-manifests/storyfront.json"
        )),
        "paypal" => Some(include_str!(
            "../../../../reference/app-manifests/paypal.json"
        )),
        "shopware_payments" => Some(include_str!(
            "../../../../reference/app-manifests/shopware-payments.json"
        )),
        "google_analytics" => Some(include_str!(
            "../../../../reference/app-manifests/google-analytics.json"
        )),
        "gmail" => Some(include_str!(
            "../../../../reference/app-manifests/gmail.json"
        )),
        "email" => Some(include_str!(
            "../../../../reference/app-manifests/email.json"
        )),
        "slack" => Some(include_str!(
            "../../../../reference/app-manifests/slack.json"
        )),
        _ => None,
    }
}
/// The digest of the canonical package content.
pub fn canonical_digest(m: &Manifest) -> String {
    veyndo_app_model::manifest::canonical_digest(m)
}
/// The JSON fields `pinned` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ApprovedInput {
    approved_digests: Value,
}

/// Whether the operator pinned exactly this package digest for the service.
pub fn pinned(digest: &str, service: &Value) -> bool {
    let input: ApprovedInput = view(service);
    input
        .approved_digests
        .as_array()
        .is_some_and(|pins| pins.iter().any(|p| p.as_str() == Some(digest)))
}
/// Whether exactly this package content is pinned by the operator or bundled with the server.
pub fn approved(m: &Manifest, service: &Value) -> bool {
    let digest = canonical_digest(m);
    let pinned = pinned(&digest, service);
    let previous = (m.id == "email").then_some(include_str!(
        "../../../../extensions/apps/email/manifest-1.2.0.json"
    ));
    let previous_payment = match m.id.as_str() {
        "shopware_payments" => Some(include_str!(
            "../../../../extensions/apps/shopware-payments/manifest-1.5.0.json"
        )),
        "stripe" => Some(include_str!(
            "../../../../extensions/apps/stripe/manifest-1.0.0.json"
        )),
        _ => None,
    };
    let bundled = [
        built_in(&m.id),
        legacy_built_in(&m.id),
        previous,
        previous_payment,
    ]
    .into_iter()
    .flatten()
    .filter_map(|s| serde_json::from_str::<Manifest>(s).ok())
    .any(|original| canonical_digest(&original) == digest);
    veyndo_kernel::verified_kernel::app_package_authorized(pinned, bundled)
}
/// Refuses a package that claims a reserved app ID or an operator service without its approved content. A private
/// stage also takes content the operator approved for the sandbox endpoint only; releasing it needs the live approval.
pub fn installation(m: &Manifest, services: &Value, audience: Audience) -> Result<()> {
    let service = &services[&m.id];
    let accepted = approved(m, service)
        || audience == Audience::Stage && approved(m, &entry(services, &m.id, audience));
    if (built_in(&m.id).is_some() || !service.is_null()) && !accepted {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Package digest is not approved for this service or reserved app ID".into(),
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::{
        approved, built_in, bundled, bundled_ids, canonical_digest, installation, legacy_built_in,
    };
    use crate::domain::service_endpoint::Audience;
    use serde_json::json;
    use veyndo_app_model::manifest::Manifest;
    use veyndo_core::StatusCode;
    #[test]
    fn every_bundled_package_carries_its_own_identifier() {
        for (id, manifest) in bundled_ids().zip(bundled()) {
            let m: Manifest = serde_json::from_str(manifest).unwrap();
            assert_eq!(m.id, id);
            assert_eq!(built_in(id), Some(manifest));
        }
        assert_eq!(built_in("absent"), None);
    }
    #[test]
    fn email_upgrade_keeps_exact_previous_package_without_inheriting_new_consent() {
        let mut m: Manifest = serde_json::from_str(include_str!(
            "../../../../extensions/apps/email/manifest-1.2.0.json"
        ))
        .unwrap();
        assert!(approved(&m, &json!({})));
        assert!(
            !m.permissions
                .iter()
                .any(|p| p == "payments.instructions.read")
        );
        m.permissions.push("payments.instructions.read".into());
        assert!(!approved(&m, &json!({})));
    }
    #[test]
    fn modified_reserved_payment_package_does_not_inherit_operator_authority() {
        let mut m: Manifest = serde_json::from_str(built_in("shopware_payments").unwrap()).unwrap();
        assert!(approved(&m, &json!({})));
        m.actions.clear();
        m.name.insert("en".into(), "Unapproved replacement".into());
        assert!(!approved(&m, &json!({})));
        assert!(approved(
            &m,
            &json!({"approvedDigests":[canonical_digest(&m)]})
        ));
        m.version = "9.0.0".into();
        assert!(!approved(
            &m,
            &json!({"approvedDigests":["not-the-current-digest"]})
        ));
    }
    #[test]
    fn installation_admits_unreserved_apps_and_only_approved_reserved_ones() {
        let mut m: Manifest = serde_json::from_str(built_in("slack").unwrap()).unwrap();
        assert!(installation(&m, &json!({}), Audience::Live).is_ok());
        m.permissions.push("customers.pii".into());
        assert_eq!(
            installation(&m, &json!({}), Audience::Live)
                .err()
                .map(|e| e.0),
            Some(StatusCode::FORBIDDEN)
        );
        m.id = "own_app".into();
        assert!(installation(&m, &json!({}), Audience::Live).is_ok());
        assert!(
            installation(
                &m,
                &json!({"own_app":{"url":"https://service.example"}}),
                Audience::Live
            )
            .is_err()
        );
        let pinned = json!({"own_app":{"approvedDigests":[canonical_digest(&m)]}});
        assert!(installation(&m, &pinned, Audience::Live).is_ok());
        assert!(installation(&m, &pinned, Audience::Stage).is_ok());
        let sandbox_only = json!({"own_app":{"approvedDigests":["other"],
            "sandbox":{"approvedDigests":[canonical_digest(&m)]}}});
        assert!(installation(&m, &sandbox_only, Audience::Stage).is_ok());
        assert!(installation(&m, &sandbox_only, Audience::Live).is_err());
    }
    #[test]
    fn earlier_manifests_are_kept_for_the_apps_that_shipped_them() {
        for id in [
            "engraving",
            "storyfront",
            "paypal",
            "shopware_payments",
            "google_analytics",
            "gmail",
            "email",
            "slack",
        ] {
            let m: Manifest = serde_json::from_str(legacy_built_in(id).unwrap()).unwrap();
            assert_eq!(m.id, id);
            assert!(built_in(id).is_some(), "{id}");
        }
        assert!(legacy_built_in("site_builder").is_none());
        assert!(legacy_built_in("unknown").is_none());
        assert!(built_in("unknown").is_none());
    }
}
