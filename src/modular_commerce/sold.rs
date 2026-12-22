//! Which published version of a business model a shop sells. Its settings name it; of a model they do not name, the newest one.
use super::{
    BusinessModelProfile, BusinessModelRef, Result, build_custom_profile_version, conflict,
    order_store,
};
use sqlx::PgConnection;
use std::collections::BTreeMap;
use veyndo_shop::store::settings;

/// What a buyer reads whose cart holds an offer from before the shop switched to another version.
const CHANGED: &str =
    "This offer has changed since it was put in the cart; take it out and add it again";

/// The version the settings name.
fn named<'a>(active: &'a [BusinessModelRef], model: &str) -> Option<&'a str> {
    let named = active.iter().find(|sold| sold.id == model);
    named.map(|sold| sold.version.as_str())
}

/// The version on sale by model, for the ones the settings name.
pub(super) fn versions(active: &[BusinessModelRef]) -> BTreeMap<String, String> {
    active
        .iter()
        .map(|sold| (sold.id.clone(), sold.version.clone()))
        .collect()
}

/// The highest version the shop published.
pub(super) fn newest(defs: &[order_store::StoredModelDefinition], model: &str) -> Option<String> {
    defs.iter()
        .filter(|def| def.model_id == model)
        .filter_map(|def| semver::Version::parse(&def.version).ok())
        .max()
        .map(|version| version.to_string())
}

/// The profile of the version on sale; none for a model the shop did not publish itself.
pub(super) fn profile(
    defs: &[order_store::StoredModelDefinition],
    active: &[BusinessModelRef],
    model: &str,
) -> Result<Option<BusinessModelProfile>> {
    let exact = named(active, model)
        .filter(|version| {
            let published = |d: &order_store::StoredModelDefinition| {
                d.model_id == model && d.version == *version
            };
            defs.iter().any(published)
        })
        .map(|version| format!("={version}"));
    build_custom_profile_version(defs, model, exact.as_deref().unwrap_or("*"))
}

/// Refuse an order of a version the shop replaced. The settings stay locked, so a release waits for the order or the
/// order sees what the release put on sale.
pub(super) async fn admit(
    conn: &mut PgConnection,
    tenant: &str,
    model: &str,
    version: &str,
) -> Result<()> {
    let settings = settings::shared(conn, tenant).await?;
    match named(&settings.active_business_models, model) {
        Some(sold) if sold != version => Err(conflict(CHANGED)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_name_the_version_on_sale() {
        let active = [BusinessModelRef {
            id: "fleet".into(),
            version: "1.0.0".into(),
        }];
        assert_eq!(named(&active, "fleet"), Some("1.0.0"));
        assert_eq!(named(&active, "rental"), None);
    }

    #[test]
    fn the_newest_version_is_the_highest_one_and_not_the_last_text() {
        let published = |model: &str, version: &str| order_store::StoredModelDefinition {
            model_id: model.into(),
            version: version.into(),
            compiled_digest: String::new(),
            definition: serde_json::Value::Null,
            published_at: Default::default(),
        };
        let defs = [
            published("fleet", "10.0.0"),
            published("fleet", "9.0.0"),
            published("rental", "11.0.0"),
        ];
        assert_eq!(newest(&defs, "fleet").as_deref(), Some("10.0.0"));
        assert_eq!(newest(&defs, "booking"), None);
    }
}
