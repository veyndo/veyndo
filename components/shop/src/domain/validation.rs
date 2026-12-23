//! Configuration validation and required availability invariants.
use crate::domain::customer_groups::validate_groups;
use crate::domain::geography;
use crate::domain::tax_rules;
use crate::types::legal;
use crate::types::settings::{BusinessModelRef, MAX_NET_DAYS, Settings};
use serde_json::Value;
use veyndo_app_model::declarations::identifier;
use veyndo_core::localized::{valid_locale_key, validate_texts};
use veyndo_core::{Result, bad};

/// Checks a rule condition attached to settings; the rule engine provides it.
pub type Conditions<'a> = &'a dyn Fn(&Value) -> Result<()>;

/// Bounded references to distinct business models; whether a model exists is checked when it is activated.
fn business_models(models: &[BusinessModelRef]) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    let word = |v: &str, max: usize| {
        !v.is_empty()
            && v.len() <= max
            && v.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.+".contains(&c))
    };
    if models.len() > 32
        || !models
            .iter()
            .all(|m| word(&m.id, 128) && word(&m.version, 64) && seen.insert(&m.id))
    {
        return Err(bad("Invalid active business models"));
    }
    Ok(())
}

/// Every invariant of shop settings: bounded lists, known identifiers, and a delivery and consumer payment method for each enabled country.
pub fn validate(s: &Settings, conditions: Conditions<'_>) -> Result<()> {
    s.currencies.validate()?;
    s.ai_policy.validate(&s.currencies)?;
    s.supply.validate()?;
    validate_groups(s)?;
    legal::validate(&s.legal, s.languages())?;
    business_models(&s.active_business_models)?;
    fn ids<'a>(v: impl Iterator<Item = &'a str>) -> bool {
        let mut seen = std::collections::HashSet::new();
        v.into_iter().all(|v| {
            !v.is_empty()
                && v.len() <= 50
                && v.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
                && seen.insert(v)
        })
    }
    if s.countries.is_empty()
        || s.countries.len() > 300
        || !ids(s.countries.iter().map(String::as_str))
        || s.countries.iter().any(|v| v.len() != 2)
    {
        return Err(bad("Invalid country list"));
    }
    geography::validate(&s.country_definitions, &s.countries)?;
    if s.locales.is_empty()
        || s.locales.len() > 100
        || !s.locales.contains(&s.main_locale)
        || s.locales.iter().any(|l| !valid_locale_key(l))
    {
        return Err(bad("Invalid content languages"));
    }
    let unique_locales: std::collections::HashSet<_> = s.locales.iter().collect();
    if unique_locales.len() != s.locales.len() {
        return Err(bad("Duplicate content language"));
    }
    if s.taxes.is_empty()
        || s.taxes.len() > 100
        || !ids(s.taxes.iter().map(|t| t.id.as_str()))
        || !s.taxes.iter().any(|t| t.id == "standard")
        || !s.taxes.iter().any(|t| t.id == "reduced")
    {
        return Err(bad("Standard and reduced tax classes required"));
    }
    for t in &s.taxes {
        tax_rules::validate(t, s, conditions)?;
        validate_texts(&t.translations, &s.locales)?;
        if t.rates.values().any(|r| !tax_rules::percentage(*r)) {
            return Err(bad("Tax rates must be 0..100"));
        }
        for c in &s.countries {
            let r = t
                .rates
                .get(c)
                .or(t.default_rate.as_ref())
                .ok_or(bad("Missing country rate"))?;
            if !tax_rules::percentage(*r) {
                return Err(bad("Tax rates must be 0..100"));
            }
        }
    }
    if s.shipping.is_empty()
        || s.shipping.len() > 100
        || !ids(s.shipping.iter().map(|v| v.id.as_str()))
        || s.payments.is_empty()
        || s.payments.len() > 100
        || !ids(s.payments.iter().map(|v| v.id.as_str()))
    {
        return Err(bad("Invalid shipping/payment IDs"));
    }
    for v in &s.shipping {
        validate_texts(&v.translations, &s.locales)?;
        if !v.price.is_finite()
            || !(0. ..=1000.).contains(&v.price)
            || v.free_above
                .is_some_and(|v| !v.is_finite() || !(0. ..=100000.).contains(&v))
            || v.min_days < 0
            || v.max_days < v.min_days
            || v.max_days > 365
            || !["highest", "proportional"].contains(&v.tax_type.as_str())
            || v.name.len() > 200
            || v.countries.iter().any(|v| !s.countries.contains(v))
        {
            return Err(bad("Invalid shipping configuration"));
        }
    }
    for country in &s.countries {
        if !s
            .shipping
            .iter()
            .any(|v| v.active && v.countries.contains(country))
        {
            return Err(bad("Every enabled country needs an active shipping method"));
        }
    }
    for c in &s.countries {
        if !s
            .payments
            .iter()
            .any(|v| v.active && !v.business_only && v.available_in(c))
        {
            return Err(bad("Every enabled country needs a consumer payment method"));
        }
    }
    if !s.payments.iter().any(|v| v.active && !v.business_only) {
        return Err(bad(
            "At least one consumer payment method must remain active",
        ));
    }
    for v in &s.payments {
        validate_texts(&v.translations, &s.locales)?;
        if v.capture_mode.as_deref().is_some_and(|mode| {
            !["capture", "authorize"].contains(&mode) || v.mode != "app" || v.provider.is_none()
        }) {
            return Err(bad("Invalid payment capture mode"));
        }
        if v.countries.iter().any(|c| !s.countries.contains(c)) {
            return Err(bad("Invalid payment countries"));
        }
        if !["manual", "simulated", "app", "cash"].contains(&v.mode.as_str())
            || v.name.len() > 200
            || (v.mode == "app"
                && !["paypal-sandbox", "paypal-live"].contains(&v.id.as_str())
                && (v.provider.as_deref().is_none_or(|p| !identifier(p))
                    || v.provider_method.as_deref().is_none_or(|p| !identifier(p))))
        {
            return Err(bad("Unsupported payment mode"));
        }
        // Whoever pays now, or through a provider that sets its own date, has no payment term of the shop.
        if v.net_days
            .is_some_and(|days| v.mode != "manual" || !(1..=MAX_NET_DAYS).contains(&days))
        {
            return Err(bad(
                "A payment term is 1 to 365 days and belongs to a payment method the shop confirms itself",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate;
    use crate::types::settings::{BusinessModelRef, Settings};
    use veyndo_core::Result;
    fn validate_config(s: &Settings) -> Result<()> {
        validate(s, &|_| Ok(()))
    }
    fn template() -> Settings {
        serde_json::from_str(include_str!("../../../../fixtures/demo-settings.json")).unwrap()
    }
    #[test]
    fn valid_configuration_and_unavailable_countries() {
        let mut s = template();
        assert!(validate_config(&s).is_ok());
        s.countries.push("IT".into());
        assert!(validate_config(&s).is_err());
        let mut s = template();
        s.shipping.iter_mut().for_each(|v| v.active = false);
        assert!(validate_config(&s).is_err());
    }
    #[test]
    fn clearing_restricted_payment_countries_never_expands_availability() {
        let mut s = template();
        s.payments[0].restricted_countries = true;
        assert!(!s.payments[0].available_in("DE"));
        s.payments
            .iter_mut()
            .for_each(|p| p.restricted_countries = true);
        assert!(validate_config(&s).is_err());
        s.payments[0].countries = vec!["DE".into()];
        assert!(s.payments[0].available_in("DE"));
        assert!(!s.payments[0].available_in("ES"));
        s.payments[0].restricted_countries = false;
        assert!(!s.payments[0].available_in("ES"));
        s.payments[0].countries.clear();
        assert!(s.payments[0].available_in("ES"));
    }
    #[test]
    fn a_payment_term_belongs_to_a_method_the_shop_confirms_itself() {
        let with = |mode: &str, days: Option<u16>| {
            let mut s = template();
            let method = s.payments.iter_mut().find(|p| p.mode != "app").unwrap();
            (method.mode, method.net_days) = (mode.into(), days);
            validate_config(&s)
        };
        for days in [None, Some(1), Some(30), Some(365)] {
            assert!(with("manual", days).is_ok(), "{days:?}");
        }
        assert!(with("manual", Some(0)).is_err());
        assert!(with("manual", Some(366)).is_err());
        assert!(with("simulated", Some(30)).is_err());
    }
    #[test]
    fn active_business_models_are_distinct_bounded_references() {
        let model = |id: &str, version: &str| BusinessModelRef {
            id: id.into(),
            version: version.into(),
        };
        let mut s = template();
        s.active_business_models = vec![model("rental", "1.0.0"), model("usage-billing", "1.0.0")];
        assert!(validate_config(&s).is_ok());
        for refused in [
            vec![model("rental", "1.0.0"), model("rental", "2.0.0")],
            vec![model("", "1.0.0")],
            vec![model("rental", "")],
            vec![model("rental fleet", "1.0.0")],
            (0..33).map(|i| model(&format!("m{i}"), "1.0.0")).collect(),
        ] {
            s.active_business_models = refused;
            assert!(validate_config(&s).is_err());
        }
    }
    #[test]
    fn a_shop_without_active_models_stores_no_field_an_older_release_refuses() {
        let mut s = template();
        assert!(
            serde_json::to_value(&s)
                .unwrap()
                .get("activeBusinessModels")
                .is_none()
        );
        s.active_business_models = vec![BusinessModelRef {
            id: "rental".into(),
            version: "1.0.0".into(),
        }];
        assert_eq!(
            serde_json::to_value(&s).unwrap()["activeBusinessModels"],
            serde_json::json!([{"id":"rental","version":"1.0.0"}])
        );
    }
    #[test]
    fn unsafe_payment_and_invalid_tax_or_delivery_are_rejected() {
        let mut s = template();
        s.payments[0].mode = "live-charge".into();
        assert!(validate_config(&s).is_err());
        let mut s = template();
        s.taxes[0]
            .rates
            .insert("DE".into(), veyndo_pricing::decimal::Decimal::integer(-1));
        assert!(validate_config(&s).is_err());
        let mut s = template();
        s.shipping[0].max_days = -1;
        assert!(validate_config(&s).is_err());
        let mut s = template();
        s.shipping.push(s.shipping[0].clone());
        assert!(validate_config(&s).is_err());
    }
}
