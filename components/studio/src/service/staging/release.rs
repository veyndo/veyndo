//! Selected units publish in one transaction with staged digests and live baseline conflict checks.
use super::snapshot::{Tx, snapshot};
use super::{Baseline, live, owned};
use super::{final_config, products};
use crate::domain::staging_access as access;
use crate::ports::ReleaseHost;
use crate::store::{
    staging_assets as assets, staging_categories as categories, staging_documents as documents,
};
use crate::store::{staging_clone as clone, staging_release as db};
use crate::types::events::ReleasePublished;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::consent::actor_permissions;
use veyndo_app_platform::domain::core_extensions::configuration;
use veyndo_app_platform::domain::entity_access::entity_access;
use veyndo_app_platform::store::records::{get as get_record, lock_key};
use veyndo_b2b::store::staging as b2b;
use veyndo_core::document::{lenient, merge, view};
use veyndo_core::shop_scope::header;
use veyndo_core::store::history_context::context;
use veyndo_core::{RequestContext, Result, bad, conflict, uid};
use veyndo_identity::permit;
use veyndo_marketing::types::promotion::preserve_import;
use veyndo_orders::domain::order_machine::{OrderMachine, OrderMachineValidation};
use veyndo_orders::store::company::{
    lock as lock_company, validate_release as validate_company_release,
};
use veyndo_orders::store::company_release as company;
use veyndo_shop::service::settings_writes::{publish_scope, validate_settings_release};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reviewed {
    approve: bool,
    comparison: super::comparison::Choice,
}
#[derive(Clone, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    pub(super) key: String,
    pub(super) digest: String,
    #[serde(default, rename = "revertId", skip_serializing_if = "Option::is_none")]
    pub(super) revert: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Release {
    approve: bool,
    #[serde(default)]
    revision: Option<String>,
    selections: Vec<Selection>,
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
struct AppUnit {
    manifest: Value,
    #[serde(deserialize_with = "lenient")]
    active: Option<bool>,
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
/// Recompute each reviewed target under the native locks. Keep the original
/// stage separately so a later publication cannot replay unedited stale fields.
fn admit_selections(
    request: &Release,
    keys: &[String],
    current: &mut Value,
    fork: &super::versions::Fork<'_>,
    h: &RequestContext,
) -> Result<Value> {
    let actual = fork.actual;
    let mut staged = json!({});
    if let Some(revision) = &request.revision
        && super::review(fork, current, h)?
            .pointer("/lock/revision")
            .and_then(Value::as_str)
            != Some(revision.as_str())
    {
        return Err(conflict("Shop revision changed. Review the diff again"));
    }
    for s in &request.selections {
        if !access::can_read_unit(h, &s.key, current)? {
            return Err(veyndo_core::Error(
                veyndo_core::StatusCode::FORBIDDEN,
                "The selected resource is no longer readable".into(),
            ));
        }
        let value = current.get(&s.key).ok_or(bad("Unknown change"))?;
        let target = fork.selected(&s.key, value, s.revert.as_deref(), &s.digest)?;
        if s.revert.is_none() {
            merge(&mut staged, json!({&s.key:value}))?;
        }
        merge(current, json!({&s.key:target}))?;
    }
    // Validate against the current live operational type before it can be overwritten.
    // The complete aggregate (including jointly selected categories/settings) is checked below.
    for key in keys.iter().filter(|k| k.starts_with("channel:")) {
        let old = actual.get(key).and_then(|v| view::<ChannelUnit>(v).kind);
        let new = current.get(key).and_then(|v| view::<ChannelUnit>(v).kind);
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
    Ok(staged)
}
/// Publishes one selected unit through its native writer.
async fn publish_unit<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (t, id): (&str, &str),
    (key, value): (&str, &Value),
    actual: &Value,
) -> Result<()> {
    if let Some(channel) = key.strip_prefix("settings-channel:") {
        permit(h, "settings.write")?;
        publish_scope(host.settings_guards(), tx, t, channel, value).await?;
    } else if key == "company" || key.starts_with("company-channel:") {
        company::publish(tx, t, id, key, value).await?;
    } else if key.starts_with("b2b-company:") || key.starts_with("b2b-unit:") {
        // Policy/catalog units publish below through their shared native writers.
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
        assets::publish_asset(tx, t, id, asset).await?;
    } else if let Some(media) = key.strip_prefix("sitemedia:") {
        permit(h, "channels.manage")?;
        assets::publish_page_media(tx, t, id, media).await?;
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
            header(h, "x-rac-user").unwrap_or("unknown"),
        )
        .await?;
    } else if let Some(document) = key.strip_prefix("document:") {
        documents::publish(tx, t, id, document, value).await?;
    } else if key.starts_with("product:") {
        // Product parents and content were published above, before dependent assets.
    } else if let Some(app) = key.strip_prefix("app:") {
        let unit: AppUnit = view(value);
        let m: Manifest =
            serde_json::from_value(unit.manifest).map_err(|_| bad("Invalid app package"))?;
        if m.runtime != "declarative" {
            return Err(bad("External services need a separate deployment"));
        }
        actor_permissions(h, &m)?;
        host.install_app(tx, t, m).await?;
        db::set_app_active(tx, t, app, unit.active).await?;
    } else if key.starts_with("appdata:") {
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
    } else if let Some((kind, unit)) = key.split_once(':') {
        let table = match kind {
            "rule" => "commerce_rules",
            "promotion" => "commerce_promotions",
            "flow" => "commerce_flows",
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
                merge(
                    &mut flow,
                    json!({ "actor": header(h, "x-rac-user").unwrap_or("unknown") }),
                )?;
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
/// What the live shop holds for a unit after its publication.
async fn live_value(tx: &mut Tx<'_>, t: &str, key: &str, value: &Value) -> Result<Value> {
    Ok(if let Some(product) = key.strip_prefix("product:") {
        super::snapshot::product_snapshot(tx, t, product).await?
    } else if key == "company" || key.starts_with("company-channel:") {
        company::live_value(tx, t, key).await?
    } else if let Some(flow) = key.strip_prefix("flow:") {
        db::flow(tx, t, flow).await?
    } else {
        value.clone()
    })
}
/// Publishes the selected, approved sandbox units to the live shop in one transaction.
pub async fn release<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    v: Value,
) -> Result<Value> {
    // These comparison units only write through the transaction and its outbox.
    // Retry the entire admission on a fresh snapshot, never a partial write or
    // an uncertain commit. Manual releases may include other kinds of effects.
    if v.get("comparison").is_some() {
        for _ in 0..2 {
            match release_once(host, h.clone(), id.clone(), v.clone()).await {
                Err(e) if e.serialization_aborted() => continue,
                outcome => return outcome,
            }
        }
    }
    release_once(host, h, id, v).await
}

async fn release_once<H: ReleaseHost>(
    host: &H,
    h: RequestContext,
    id: String,
    v: Value,
) -> Result<Value> {
    let a = host.core();
    permit(&h, "environments.manage")?;
    let t = live(a, &h).await?;
    owned(a, &t, &id).await?;
    let (req, decision) = if v.get("comparison").is_some() {
        let request: Reviewed =
            serde_json::from_value(v).map_err(|_| bad("Invalid decision approval"))?;
        let decision = super::comparison::Decision::select(&h, &t, &id, request.comparison)?;
        (
            Release {
                approve: request.approve,
                revision: None,
                selections: decision.selections(),
            },
            Some(decision),
        )
    } else {
        (
            serde_json::from_value::<Release>(v).map_err(|_| bad("Invalid release"))?,
            None,
        )
    };
    if !req.approve || req.selections.is_empty() || req.selections.len() > 50 {
        return Err(bad("Select 1..50 reviewed changes and approve"));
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
    let mut tx = if decision.is_some() {
        a.db.begin_locked_snapshot().await?
    } else {
        a.db.begin().await?
    };
    context(&mut tx, &h, "staging.release").await?;
    lock_units(host, &mut tx, &t, &id, &keys).await?;
    let mut base: Baseline = view(&db::baseline(&mut tx, &id, &t).await?);
    let mut current = snapshot(&mut tx, &id).await?;
    let actual = snapshot(&mut tx, &t).await?;
    if let Some(d) = &decision {
        d.guard(
            &mut tx,
            &h,
            super::versions::Fork {
                live_id: &t,
                stage_id: &id,
                base: &base,
                actual: &actual,
            },
            &current,
        )
        .await?;
    }
    let staged = admit_selections(
        &req,
        &keys,
        &mut current,
        &super::versions::Fork {
            live_id: &t,
            stage_id: &id,
            base: &base,
            actual: &actual,
        },
        &h,
    )?;
    for key in keys.iter().filter(|k| k.starts_with("flow:")) {
        host.authorize_flow(&h, &current[key])?;
    }
    let release = uid();
    categories::publish(&mut tx, &t, &current, &keys).await?;
    products::publish(&mut tx, &t, &current, &keys).await?;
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
        let value = &current[key];
        publish_unit(host, &mut tx, &h, (&t, &id), (key, value), &actual).await?;
        let live = live_value(&mut tx, &t, key, value).await?;
        base.record(key, staged.get(key).cloned(), Some(live))?;
        base.remember(&release, key, actual.get(key))?;
    }
    assets::validate_product_media(&mut tx, &t, &keys).await?;
    b2b::publish_configuration(&mut tx, &t, &keys, &current).await?;
    final_config::validate(host, &mut tx, &t, &h, &keys, (&current, &actual), &mut base).await?;
    let selected = json!(keys);
    clone::set_baseline(&mut tx, &id, &json!(base)).await?;
    db::insert_release(
        &mut tx,
        &release,
        &t,
        &id,
        &selected,
        header(&h, "x-rac-user").unwrap_or("unknown"),
    )
    .await?;
    let published = ReleasePublished {
        release_id: &release,
        selections: &keys,
    };
    veyndo_core::events::emit(&mut *tx, &t, &published).await?;
    validate_settings_release(
        host.settings_guards(),
        &mut tx,
        &t,
        actual.get("settings").unwrap_or(&Value::Null),
    )
    .await?;
    validate_company_release(&mut tx, &t).await?;
    let mut response = json!({"id":release,"published":selected});
    if let Some(d) = decision {
        merge(
            &mut response,
            json!({"comparison":d.verify(&mut tx,&t).await?}),
        )?;
    }
    tx.commit().await?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::super::{Baseline, review, versions::Fork};
    use super::{Release, RequestContext, admit_selections, json};

    #[test]
    fn locked_publication_reconstructs_the_permission_filtered_review() {
        let mut h = RequestContext::new();
        h.insert("x-rac-role", "viewer".parse().unwrap());
        h.insert(
            "x-rac-permissions",
            r#"["catalog.read","catalog.write"]"#.parse().unwrap(),
        );
        let key = "product:tea";
        let initial = json!({key:{"name":"Tea","translations":[],"price_decimal":10},
           "product:milk":{"name":"Milk","translations":[]},"app:private":{"manifest":{"version":"1"}}});
        let base = Baseline {
            stage: initial.clone(),
            live: initial.clone(),
            ..Default::default()
        };
        let mut current = initial.clone();
        let mut actual = initial.clone();
        current[key]["name"] = json!("Black tea");
        current["app:private"]["manifest"]["version"] = json!("2");
        actual[key]["price_decimal"] = json!(11);
        let fork = Fork {
            live_id: "shop",
            stage_id: "draft",
            base: &base,
            actual: &actual,
        };
        let plan = review(&fork, &current, &h).unwrap();
        assert_eq!(plan["changes"].as_array().unwrap().len(), 1);
        assert!(plan["lock"]["units"].get("app:private").is_none());
        let req: Release =
            serde_json::from_value(json!({"approve":true,"revision":plan["lock"]["revision"],
          "selections":[{"key":key,"digest":plan["changes"][0]["digest"]}]}))
            .unwrap();
        let keys = [key.to_string()];
        let mut proposed = current.clone();
        let original = admit_selections(&req, &keys, &mut proposed, &fork, &h).unwrap();
        assert_eq!(original[key]["price_decimal"], 10);
        assert_eq!(proposed[key]["price_decimal"], 11);
        assert_eq!(proposed[key]["name"], "Black tea");
        current["product:milk"]["name"] = json!("Oat milk");
        assert!(admit_selections(&req, &keys, &mut current, &fork, &h).is_err());
    }
}
