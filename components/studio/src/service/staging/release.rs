//! Selected units publish in one transaction with staged digests and live baseline conflict checks. What a signed package brings into a sandbox goes through the same writers.
use super::meet::{How, Outcome, Place, Sides, place};
use super::origins;
use super::snapshot::{Tx, live_asset_urls, snapshot};
use super::{Baseline, live, owned};
use super::{final_config, manifest, products};
use crate::domain::staging_access as access;
use crate::ports::{ReleaseHost, ReleasePath, SoldBefore, Source};
use crate::store::{
    staging_assets as assets, staging_categories as categories, staging_documents as documents,
};
use crate::store::{staging_clone as clone, staging_release as db};
use crate::types::events::ReleasePublished;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::consent::actor_permissions;
use veyndo_app_platform::domain::core_extensions::configuration;
use veyndo_app_platform::domain::entity_access::entity_access;
use veyndo_app_platform::domain::package_contract::Contract;
use veyndo_app_platform::domain::service_endpoint;
use veyndo_app_platform::service::release_reviews;
use veyndo_app_platform::store::package_contracts;
use veyndo_app_platform::store::records::{get as get_record, lock_key};
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::document_merge::Decided;
use veyndo_core::document_release::child;
use veyndo_core::shop_scope::header;
use veyndo_core::store::history_context::context;
use veyndo_core::{Error, RequestContext, Result, bad, conflict, hash, process_config, uid};
use veyndo_identity::permit;
use veyndo_marketing::types::promotion::preserve_import;
use veyndo_orders::domain::order_machine::{OrderMachine, OrderMachineValidation};
use veyndo_orders::store::company::{
    lock as lock_company, validate_release as validate_company_release,
};
use veyndo_orders::store::company_release as company;
use veyndo_shop::service::settings_writes::{publish_scope, validate_settings_release};
/// How many reviewed changes one release may publish. The release holds the locks of the shop until its last unit is
/// written: 2,000 products take about 25 seconds in a development build.
pub const LIMIT: usize = 2000;
/// The size of a request that selects that many: a digest and a key of up to 200 characters each.
pub const REQUEST: usize = LIMIT * 320;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    key: String,
    /// The content of the sandbox the person reviewed.
    digest: String,
    /// The content of the live shop they saw beside it. Without it the live shop has to be as the sandbox knew it.
    live: Option<String>,
    /// The side they chose at each place both shops changed.
    decisions: Option<Decided>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Release {
    approve: bool,
    selections: Vec<Selection>,
}
/// A service package goes live only after its service did: the operator approved exactly this package for the live
/// endpoint. As with a direct installation, that takes the right to manage the team.
fn deployed(h: &RequestContext, m: &Manifest) -> Result<()> {
    if m.runtime == "declarative" {
        return Ok(());
    }
    let live = service_endpoint::report(m, &process_config::get().services)
        .is_some_and(|service| service.live.approved);
    if !live {
        return Err(bad("External services need a separate deployment"));
    }
    permit(h, "users")
}
/// A channel unit's operational kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ChannelUnit {
    #[serde(deserialize_with = "lenient")]
    kind: Option<String>,
}
/// An app package unit.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct AppUnit {
    manifest: Value,
    #[serde(deserialize_with = "lenient")]
    pub(super) active: Option<bool>,
    contract: Option<Value>,
}
impl AppUnit {
    /// The contract the version was installed with. It states ports, tool facts and views and grants no right.
    pub(super) fn contract(&self) -> Result<Option<Contract>> {
        let contract = self.contract.clone().map(serde_json::from_value);
        contract
            .transpose()
            .map_err(|_| bad("Invalid contract of an app"))
    }
}
/// A record's revision.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Revisioned {
    #[serde(deserialize_with = "lenient")]
    revision: Option<i64>,
}
/// A rule unit.
#[derive(Deserialize, Default)]
#[serde(default)]
struct RuleUnit {
    name: Value,
    condition: Value,
    #[serde(deserialize_with = "lenient")]
    active: Option<bool>,
}
/// Takes every lock of a release in the order native writers take them.
pub(super) async fn lock_units<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    id: &str,
    keys: &[String],
) -> Result<()> {
    host.settings_guards().lock(tx, t).await?;
    lock_company(tx, t).await?;
    lock_company(tx, id).await?;
    clone::lock_environments(tx, t).await?;
    db::lock_configuration(tx, t).await?;
    // The package fence precedes record locks, exactly as in native app writes.
    // Otherwise a concurrent save could hold package SHARE while release holds its record.
    let mut package_locks = std::collections::BTreeSet::new();
    for key in keys {
        let app = if let Some(app) = key.strip_prefix("app:") {
            Some(app)
        } else {
            key.strip_prefix("appdata:")
                .and_then(|tail| tail.split(':').next())
        };
        if let Some(app) = app {
            package_locks.insert(format!("{t}:{app}"));
            package_locks.insert(format!("{id}:{app}"));
        }
    }
    // Both shops' installations wait here, as they take this fence before a single package's.
    db::lock_packages(tx, t).await?;
    db::lock_packages(tx, id).await?;
    for lock in package_locks {
        db::lock_package(tx, &lock).await?;
    }
    for key in keys.iter().filter(|k| k.starts_with("appdata:")) {
        let parts = key.splitn(4, ':').collect::<Vec<_>>();
        if parts.len() != 4 {
            return Err(bad("Invalid app data selection"));
        }
        db::lock_record(tx, &lock_key(t, parts[1], parts[2], parts[3])).await?;
    }
    Ok(())
}
/// A selection must still be what the person reviewed, in the sandbox and in the live shop.
fn admit_selections<H: ReleaseHost>(
    host: &H,
    selections: &[Selection],
    current: &Value,
    actual: &Value,
    input: &Baseline,
) -> Result<()> {
    for s in selections {
        let value = current.get(&s.key).ok_or(bad("Unknown change"))?;
        if hash(&host.canonical(value)) != s.digest
            || !input.changed(&s.key, value, actual.get(&s.key))
        {
            return Err(conflict("Staged change changed or was already published"));
        }
        let there = actual.get(&s.key);
        let seen = match &s.live {
            Some(seen) => *seen == live_digest(host, there),
            None => there == input.live.get(&s.key),
        };
        if !seen {
            return Err(Error::conflict_at(
                &child("/release/live", &s.key),
                "Live content changed; resolve before release".into(),
            ));
        }
    }
    Ok(())
}
/// Which content the live shop has for a unit; one it does not have reads as nothing.
pub(super) fn live_digest<H: ReleaseHost>(host: &H, there: Option<&Value>) -> String {
    hash(&host.canonical(there.unwrap_or(&Value::Null)))
}
/// Validate against the current live operational type before it can be overwritten.
/// The complete aggregate (including jointly selected categories/settings) is checked after the units are written.
pub(super) fn admit_channels(keys: &[String], values: &Value, actual: &Value) -> Result<()> {
    for key in keys.iter().filter(|k| k.starts_with("channel:")) {
        let old = actual.get(key).and_then(|v| view::<ChannelUnit>(v).kind);
        let new = values.get(key).and_then(|v| view::<ChannelUnit>(v).kind);
        let (old, new) = (old.as_deref(), new.as_deref());
        if old.is_some_and(|old| {
            (old == "pos") != (new == Some("pos"))
                || (old == "marketplace") != (new == Some("marketplace"))
        }) {
            return Err(conflict(
                "Operational channel type cannot be changed; create a new channel",
            ));
        }
    }
    Ok(())
}
/// What a sandbox wants of one unit, merged into what stands in the live shop. Both sides started from what the sandbox
/// last released or was copied from. A price the live shop left as the sandbox knew it is the releaser's own reviewed
/// change; on a unit somebody changed there meanwhile it waits.
pub(super) fn onto_live<H: ReleaseHost>(
    host: &H,
    t: &str,
    key: &str,
    (current, actual): (&Value, &Value),
    base: &Baseline,
    decided: Option<&Decided>,
) -> Place {
    let own = actual.get(key);
    let there = |value: &Value| {
        let mut value = value.clone();
        live_asset_urls(&mut value, t);
        value
    };
    let known = base.live.get(key);
    let started = base.stage.get(key).map(there);
    // A unit the live shop made by itself after the release of another one is known only from there.
    let started = started.or_else(|| known.filter(|known| Some(*known) == own).cloned());
    let wanted = current.get(key).map(there);
    let sides = Sides {
        base: started.as_ref(),
        new: wanted.as_ref(),
        own,
    };
    let how = How {
        decided,
        terms_wait: own != known,
        packages: Some(current),
    };
    place(host, key, sides, how)
}
/// The values a release writes and the units it has to write for them: what the live shop holds already is left alone.
fn merged<H: ReleaseHost>(
    host: &H,
    h: &RequestContext,
    t: &str,
    selections: &[Selection],
    (current, actual): (&Value, &Value),
    base: &Baseline,
) -> Result<(Value, Vec<String>)> {
    let (mut values, mut written, mut open) = (Vec::new(), Vec::new(), Vec::new());
    for s in selections {
        let key = &s.key;
        let own = actual.get(key);
        let met = onto_live(host, t, key, (current, actual), base, s.decisions.as_ref());
        if met.outcome == Outcome::Waits {
            if !access::sees_both(h, key, current, actual)? {
                return Err(conflict("Live content changed; resolve before release"));
            }
            open.extend(met.met);
            continue;
        }
        let Some(mut value) = met.result else {
            continue;
        };
        let stays = matches!(met.outcome, Outcome::Same | Outcome::Kept);
        if manifest::kind(key) == "offer"
            && !stays
            && let Some(own) = own
        {
            value = next_number(host, value, own)?;
        }
        if !stays {
            written.push(key.clone());
        }
        values.push((key.clone(), value));
    }
    if !open.is_empty() {
        return Err(Error::merge(open));
    }
    written.sort();
    let mut all = current.clone();
    if let Some(all) = all.as_object_mut() {
        all.extend(values);
    }
    Ok((all, written))
}
/// The number of an offer.
fn number(offer: &Value) -> Option<i64> {
    offer.get("version")?.as_i64()
}
/// An offer as it can follow the one the shop has: a number that was published already says something else.
pub(super) fn next_number<H: ReleaseHost>(host: &H, offer: Value, own: &Value) -> Result<Value> {
    if number(own) >= number(&offer) {
        host.next_offer(&offer, own)
    } else {
        Ok(offer)
    }
}
/// The products of a shop by their number, which only one of them may have.
pub(super) fn numbers(shop: &Value) -> BTreeMap<&str, &str> {
    let units = shop.as_object().into_iter().flatten();
    units
        .filter(|(key, _)| key.starts_with("product:"))
        .filter_map(|(key, product)| Some((product_number(product)?, key.as_str())))
        .collect()
}
pub(super) fn product_number(product: &Value) -> Option<&str> {
    product.get("product_number")?.as_str()
}
/// Refuses a product that would come live with the number of another one, and names both.
pub(super) fn admit_numbers(keys: &[String], values: &Value, actual: &Value) -> Result<()> {
    let mut held = numbers(actual);
    held.retain(|_, key| {
        keys.binary_search_by(|written| written.as_str().cmp(key))
            .is_err()
    });
    for key in keys.iter().filter(|key| key.starts_with("product:")) {
        let Some(number) = product_number(&values[key]) else {
            continue;
        };
        if let Some(other) = held.insert(number, key) {
            return Err(Error::conflict_at(
                &child("/release/number", key),
                format!(
                    "{key} has the product number {number}, which {other} of the live shop has already"
                ),
            ));
        }
    }
    Ok(())
}
/// Who writes a release.
pub(super) fn actor(h: &RequestContext) -> &str {
    header(h, "x-rac-user").unwrap_or("unknown")
}
/// Publishes the package of an app with its switch.
async fn publish_app<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    shops: ReleasePath<'_>,
    app: &str,
    value: &Value,
) -> Result<()> {
    let t = shops.live;
    let mut unit: AppUnit = view(value);
    // A version keeps the contract the live shop published it with, also where the sandbox knows of none.
    if unit.contract.is_none()
        && let Some(version) = unit.manifest.get("version").and_then(Value::as_str)
    {
        unit.contract = package_contracts::published(tx, t, app, version).await?;
    }
    // An app that goes back runs a version its reviewers released once, or only its switch changes.
    let back = matches!(shops.from, Source::History);
    let runs = back && db::manifest(tx, t, app).await?.as_ref() == Some(&unit.manifest);
    let contract = unit.contract()?;
    let m: Manifest =
        serde_json::from_value(unit.manifest).map_err(|_| bad("Invalid app package"))?;
    if !runs {
        deployed(h, &m)?;
        actor_permissions(h, &m)?;
    }
    if back && !runs {
        host.restore_app(tx, t, m).await?;
    } else if !back {
        release_reviews::admit(tx, t, &m).await?;
        host.install_app(tx, t, m, contract).await?;
    }
    db::set_app_active(tx, t, app, unit.active).await?;
    host.settle_app(tx, t, app).await?;
    Ok(())
}
/// Publishes a configuration record of an app through the contract of its entity.
async fn publish_record<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    t: &str,
    key: &str,
    value: &Value,
) -> Result<()> {
    let parts = key.splitn(4, ':').collect::<Vec<_>>();
    let manifest = db::manifest(tx, t, parts[1])
        .await?
        .ok_or(bad("Publish the app package before its data"))?;
    let m: Manifest = serde_json::from_value(manifest).map_err(|_| bad("Invalid app"))?;
    let e = m
        .entities
        .iter()
        .find(|e| e.name == parts[2])
        .ok_or(bad("App entity missing"))?;
    if !configuration(e) {
        return Err(bad(
            "Operational customer/order extension records are never release units",
        ));
    }
    let revision = get_record(tx, t, &m.id, &e.name, parts[3], false)
        .await?
        .and_then(|r| view::<Revisioned>(&r).revision)
        .unwrap_or(0);
    let mut fields = value.clone();
    fields.as_object_mut().unwrap().remove("id");
    assets::validate_page_media(tx, t, &fields).await?;
    entity_access(&m, e, h, "save")?;
    host.save_record(
        tx,
        t,
        &m,
        e,
        &json!({"id":parts[3],"revision":revision,"fields":fields}),
    )
    .await?;
    Ok(())
}
/// Publishes one selected unit through its native writer.
async fn publish_unit<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    shops: ReleasePath<'_>,
    (key, value): (&str, &Value),
    actual: &Value,
) -> Result<()> {
    let t = shops.live;
    // Files, documents and the company need bytes a package does not carry.
    if matches!(shops.from, Source::Package)
        && [
            "company",
            "company-channel",
            "asset",
            "sitemedia",
            "document",
            "business",
        ]
        .contains(&manifest::kind(key))
    {
        return Err(bad("Unsupported release unit"));
    }
    if let Some(channel) = key.strip_prefix("settings-channel:") {
        permit(h, "settings.write")?;
        publish_scope(host.settings_guards(), tx, t, channel, value).await?;
    } else if key == "company" || key.starts_with("company-channel:") {
        company::publish(tx, t, shops.stage(), key, value).await?;
    } else if [
        "b2b-company",
        "b2b-unit",
        "model",
        "offer",
        "pool",
        "price-rule",
    ]
    .contains(&manifest::kind(key))
    {
        // Purchasing rules and the business model publish below through their native writers.
    } else if key.starts_with(origins::KEY) {
        origins::release(host, tx, shops, value, actor(h)).await?;
    } else if key.starts_with("category:") {
        // Category units were published above in parent-first dependency order.
    } else if key == "order-workflow" {
        permit(h, "settings.write")?;
        let m: OrderMachine =
            serde_json::from_value(value.clone()).map_err(|_| bad("Invalid workflow"))?;
        m.validate()?;
        let ids = m.states.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let stranded = db::stranded_orders(tx, t, ids).await?;
        if stranded {
            return Err(conflict("Workflow removes an active order state"));
        }
        crate::store::order_workflow::save(tx, t, value).await?;
    } else if let Some(asset) = key.strip_prefix("asset:") {
        assets::publish_asset(tx, shops, asset, value).await?;
    } else if let Some(media) = key.strip_prefix("sitemedia:") {
        permit(h, "channels.manage")?;
        assets::publish_page_media(tx, shops, media).await?;
    } else if let Some(experiment) = key.strip_prefix("experiment:") {
        permit(h, "settings.write")?;
        if value.is_null() {
            return Err(bad(
                "A release never removes a live experiment; stop it in the live shop",
            ));
        }
        let design = veyndo_intelligence::store::experiment_release::design(value)?;
        experiment_pages(tx, t, &design).await?;
        veyndo_intelligence::store::experiment_release::publish(
            tx,
            t,
            experiment,
            &design,
            actor(h),
        )
        .await?;
    } else if let Some(document) = key.strip_prefix("document:") {
        documents::publish(tx, shops, document, value).await?;
    } else if key.starts_with("product:") {
        // Product parents and content were published above, before dependent assets.
    } else if let Some(app) = key.strip_prefix("app:") {
        publish_app(host, tx, h, shops, app, value).await?;
    } else if key.starts_with("appdata:") {
        publish_record(host, tx, h, t, key, value).await?;
    } else if let Some((kind, unit)) = key.split_once(':') {
        let table = match kind {
            "rule" => "commerce_rules",
            "promotion" => "commerce_promotions",
            "flow" => "commerce_flows",
            "input" => "automation_inputs",
            "channel" => "sales_channels",
            _ => return Err(bad("Unsupported release unit")),
        };
        if kind == "promotion" {
            preserve_import(&actual[key], value)?;
        }
        if kind == "rule" {
            let rule: RuleUnit = view(value);
            db::upsert_rule(tx, t, unit, &rule.name, &rule.condition, rule.active).await?;
        } else {
            let data = if kind == "flow" {
                let mut flow = value.clone();
                merge(&mut flow, json!({ "actor": actor(h) }))?;
                flow
            } else {
                value.clone()
            };
            db::upsert_unit(tx, table, t, unit, &data).await?;
        }
    } else {
        let table = match key {
            "settings" => "commerce_settings",
            "experience" => "experiences",
            _ => return Err(bad("Unsupported release unit")),
        };
        db::replace_document(tx, table, t, value).await?;
    }
    Ok(())
}
/// The page record fields the A/B release check reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PageFacts {
    #[serde(deserialize_with = "lenient")]
    slug: Option<String>,
    #[serde(deserialize_with = "lenient")]
    status: Option<String>,
    #[serde(deserialize_with = "lenient")]
    channel: Option<String>,
}
/// A page A/B test needs both of its pages published for its channel in the live shop.
async fn experiment_pages(
    tx: &mut Tx<'_>,
    t: &str,
    design: &veyndo_intelligence::domain::experiment_model::Design,
) -> Result<()> {
    let (control, treatment) = design.pages().ok_or(bad("Page experiment required"))?;
    let manifest = db::manifest(tx, t, "site_builder").await?.ok_or(conflict(
        "Publish both pages of the A/B test with the same release",
    ))?;
    let m: Manifest = serde_json::from_value(manifest).map_err(|_| bad("Invalid app"))?;
    let e = m
        .entities
        .iter()
        .find(|e| e.name == "pages")
        .ok_or(bad("App entity missing"))?;
    let pages = veyndo_app_platform::store::records::rows(tx, t, &m.id, e, 1001).await?;
    for slug in [control, treatment] {
        let live = pages.iter().map(view::<PageFacts>).any(|p| {
            p.slug.as_deref() == Some(slug)
                && p.status.as_deref() == Some("published")
                && matches!(p.channel.as_deref(), Some(c) if c == design.channel || c == "*")
        });
        if !live {
            return Err(conflict(
                "Publish both pages of the A/B test with the same release",
            ));
        }
    }
    Ok(())
}
/// A refusal of one unit of a release that is taken back names it, so that a person can leave the unit as it is.
pub(super) fn named(refusal: Error, shops: ReleasePath<'_>, key: &str) -> Error {
    let refusal = refusal.about(key);
    if matches!(shops.from, Source::History) {
        refusal.or_at(|| child("/release/unit", key))
    } else {
        refusal
    }
}
/// Writes the chosen units of `current` into a shop that consisted of `actual`, each through its native writer, and
/// refuses what would leave a shop that cannot sell or run what it has.
pub(super) async fn write<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    shops: ReleasePath<'_>,
    keys: &[String],
    (current, actual): (&Value, &Value),
    base: &mut Baseline,
) -> Result<()> {
    let t = shops.live;
    // Another version of an app may not stop a model the shop sells today.
    let running = if keys.iter().any(|key| key.starts_with("app:")) {
        host.running_models(&mut *tx, h, t, actual).await?
    } else {
        BTreeSet::new()
    };
    categories::publish(&mut *tx, t, current, keys).await?;
    products::publish(&mut *tx, t, current, keys).await?;
    // App records validate current native references (languages, channels, packages).
    // Apply all selected configuration before its dependent records in this same
    // transaction. Missing dependencies still fail and roll back the whole release.
    let configuration = keys
        .iter()
        .filter(|key| !key.starts_with("appdata:") && !key.starts_with("experiment:"));
    let records = keys.iter().filter(|key| key.starts_with("appdata:"));
    // Page experiments last: both of their pages must be live after this release.
    let experiments = keys.iter().filter(|key| key.starts_with("experiment:"));
    for key in configuration.chain(records).chain(experiments) {
        publish_unit(host, &mut *tx, h, shops, (key, &current[key]), actual)
            .await
            .map_err(|refusal| named(refusal, shops, key))?;
    }
    assets::validate_product_media(&mut *tx, t, current, keys).await?;
    host.publish_configuration(&mut *tx, shops, keys, current)
        .await?;
    final_config::validate(host, &mut *tx, shops, h, keys, (current, actual), base).await?;
    let before = SoldBefore {
        units: actual,
        running: &running,
    };
    host.admit_configuration(&mut *tx, h, t, keys, current, before)
        .await?;
    validate_settings_release(
        host.settings_guards(),
        &mut *tx,
        t,
        actual.get("settings").unwrap_or(&Value::Null),
    )
    .await
    .map_err(|refusal| {
        if keys.iter().any(|key| key == "settings") {
            named(refusal, shops, "settings")
        } else {
            refusal
        }
    })?;
    validate_company_release(&mut *tx, t).await
}
/// Publishes the selected, approved sandbox units to the live shop in one transaction.
pub async fn release<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    v: Value,
) -> Result<Value> {
    let a = host.core();
    permit(&h, "environments.manage")?;
    let t = live(a, &h).await?;
    owned(a, &t, &id).await?;
    let req: Release = serde_json::from_value(v).map_err(|_| bad("Invalid release"))?;
    if !req.approve || req.selections.is_empty() {
        return Err(bad(
            "Select the reviewed changes to release and approve them",
        ));
    }
    if req.selections.len() > LIMIT {
        let size = format!("/release/size/{}", req.selections.len());
        return Err(Error::validation(
            &size,
            format!(
                "A release publishes at most {LIMIT} changes and this one selects {}. Release the catalogue in parts and everything that belongs together, such as a business model with its offers and settings, in one release",
                req.selections.len()
            ),
        ));
    }
    let mut keys = req
        .selections
        .iter()
        .map(|s| s.key.clone())
        .collect::<Vec<_>>();
    keys.sort();
    keys.dedup();
    if keys.len() != req.selections.len() {
        return Err(bad("Duplicate selection"));
    }
    access::permit(&h, &keys)?;
    if !host.module_installed(&t, "b2b") && keys.iter().any(|key| key.starts_with("b2b-")) {
        return Err(bad("B2B is not installed in the target project"));
    }
    let mut tx = a.db.begin().await?;
    context(&mut tx, &h, "staging.release").await?;
    lock_units(host, &mut tx, &t, &id, &keys).await?;
    let mut base: Baseline = view(&db::baseline(&mut tx, &id, &t).await?);
    let current = snapshot(host, &mut tx, &id).await?;
    let actual = snapshot(host, &mut tx, &t).await?;
    admit_selections(host, &req.selections, &current, &actual, &base)?;
    let shown = (&current, &actual);
    let (values, written) = merged(host, &h, &t, &req.selections, shown, &base)?;
    for key in keys.iter().filter(|k| k.starts_with("flow:")) {
        host.authorize_flow(&h, &values[key])?;
    }
    admit_channels(&written, &values, &actual)?;
    admit_numbers(&written, &values, &actual)?;
    let changed = |key: &str| {
        let there = actual.get(key);
        current
            .get(key)
            .is_some_and(|unit| there != Some(unit) && base.changed(key, unit, there))
    };
    origins::complete(&keys, &values, &actual, changed)?;
    if !host.module_installed(&t, "pos")
        && written
            .iter()
            .filter(|k| k.starts_with("channel:"))
            .filter_map(|k| values.get(k))
            .any(|v| view::<ChannelUnit>(v).kind.as_deref() == Some("pos"))
    {
        return Err(bad("POS is not installed in the target project"));
    }
    // The history of the shop starts with what this release changes, and has no gap where the shop was edited directly.
    let actor = actor(&h);
    manifest::record_live(host, &mut tx, &t, &actual, actor).await?;
    let shops = ReleasePath {
        live: &t,
        from: Source::Sandbox(&id),
    };
    write(
        host,
        &mut tx,
        &h,
        shops,
        &written,
        (&values, &actual),
        &mut base,
    )
    .await?;
    // The manifest and the baseline state what the live shop holds now, not what was sent to it.
    let published = snapshot(host, &mut tx, &t).await?;
    for key in &keys {
        // A unit a person kept away from the live shop stays missing there.
        base.record(key, Some(current[key].clone()), published.get(key).cloned())?;
    }
    let release = uid();
    let selected = json!(keys);
    clone::set_baseline(&mut tx, &id, &json!(base)).await?;
    db::insert_release(&mut tx, &release, &t, &id, &selected, actor).await?;
    let manifest =
        manifest::record_release(host, &mut tx, &t, (&release, actor), &published).await?;
    let event = ReleasePublished {
        release_id: &release,
        selections: &keys,
    };
    veyndo_core::events::emit(&mut *tx, &t, &event).await?;
    tx.commit().await?;
    Ok(json!({"id":release,"published":selected,"digest":manifest.digest}))
}
