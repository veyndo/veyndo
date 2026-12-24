//! Validate the final published channel/automation aggregate and initialize native POS defaults.
use super::Baseline;
use super::release::{AppUnit, named};
use super::snapshot::Tx;
use crate::ports::{ReleaseHost, ReleasePath};
use crate::store::staging_release as db;
use serde_json::Value;
use veyndo_app_platform::store::package_contracts;
use veyndo_core::document::view;
use veyndo_core::{RequestContext, Result, bad};
use veyndo_marketing::ports::ConfigurationHost;
use veyndo_marketing::service::configuration_writes::authorize_input;
use veyndo_marketing::store::channel_config::validate_channel_config;
use veyndo_marketing::store::configuration_lifecycle::validate_references;
use veyndo_marketing::store::inputs;
use veyndo_shop::domain::defaults::decode;
/// Validates the final published channel and automation aggregate and initializes native POS defaults.
pub async fn validate<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    shops: ReleasePath<'_>,
    h: &RequestContext,
    keys: &[String],
    (current, actual): (&Value, &Value),
    base: &mut Baseline,
) -> Result<()> {
    let t = shops.live;
    if keys.iter().any(|key| key == "settings") {
        let settings = decode(db::settings(tx, t).await?)?;
        host.settings_guards()
            .locale(tx, t, &settings.main_locale)
            .await?;
    }
    // Validate references against the final aggregate, including jointly selected new rules.
    for key in keys {
        fits(host, &mut *tx, t, h, key, (current, actual), base)
            .await
            .map_err(|refusal| named(refusal, shops, key))?;
    }
    ports(tx, shops, keys, actual).await
}

/// Checks the ports of the apps once every app of the release has its version: one may need what another one brings.
async fn ports(
    tx: &mut Tx<'_>,
    shops: ReleasePath<'_>,
    keys: &[String],
    actual: &Value,
) -> Result<()> {
    let changed: Vec<&str> = keys
        .iter()
        .filter_map(|key| key.strip_prefix("app:"))
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let mut before = Vec::new();
    for (key, unit) in actual.as_object().into_iter().flatten() {
        let Some(app) = key.strip_prefix("app:") else {
            continue;
        };
        let unit: AppUnit = view(unit);
        if unit.active == Some(true)
            && let Some(contract) = unit.contract()?
        {
            before.push((app.to_owned(), contract));
        }
    }
    let wired = package_contracts::admit_together(&mut *tx, shops.live, &changed, &before).await;
    wired.map_err(|refusal| match refusal.unit().map(str::to_owned) {
        Some(unit) => named(refusal, shops, &unit),
        None => refusal,
    })
}

/// Checks one app, channel, rule, promotion, flow or input beside everything it refers to and everything that needs it.
async fn fits<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    h: &RequestContext,
    key: &str,
    (current, actual): (&Value, &Value),
    base: &mut Baseline,
) -> Result<()> {
    let Some((kind, unit)) = key.split_once(':') else {
        return Ok(());
    };
    if ["rule", "promotion", "flow", "channel", "input"].contains(&kind) {
        validate_references(
            tx,
            t,
            if kind == "rule" { "rules" } else { kind },
            unit,
            &current[key],
        )
        .await?;
    }
    if kind == "app" {
        let active = |shop: &Value| view::<AppUnit>(shop.get(key)?).active;
        if let (Some(before), Some(after)) = (active(actual), active(current))
            && before != after
        {
            host.admit_app(tx, t, h, unit, after).await?;
        }
    }
    if kind == "input" {
        authorize_input(tx, t, h, unit).await?;
    }
    if kind == "rule" || kind == "flow" {
        inputs::require(tx, t, &current[key]).await?;
    }
    if kind == "flow" {
        host.validate_flow(tx, t, h, &current[key]).await?;
    }
    if kind == "channel"
        && !matches!(
            current[key]["visibility"].as_str(),
            None | Some("public" | "private")
        )
    {
        return Err(bad("Invalid channel visibility"));
    }
    if kind == "channel" && unit == "default" && current[key]["kind"] != "storefront" {
        return Err(bad("Main channel must remain storefront"));
    }
    if kind == "channel" {
        let settings = decode(db::settings(tx, t).await?)?;
        validate_channel_config(tx, t, unit, &current[key], &settings).await?;
        let configured = db::channel_configured(tx, t, unit).await?;
        host.channel_host()
            .configure_channel(
                tx,
                t,
                h,
                unit,
                &current[key],
                !actual.as_object().unwrap().contains_key(key) && !configured,
            )
            .await?;
        if current[key]["kind"] == "pos" && !configured {
            let patch = db::channel_overrides(tx, t, unit).await?;
            base.record(&format!("settings-channel:{unit}"), None, Some(patch))?;
        }
    }
    Ok(())
}
