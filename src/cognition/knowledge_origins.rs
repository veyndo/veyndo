//! Keeps the shop's system-owned knowledge in step with its origins: business models (orders), app
//! packages (apps), experiments and agent runs (intelligence). It runs in the cognition outbox lane
//! and reads each foreign origin through the owning component's store in the lane's transaction. An
//! event only says what to look at; the projection always follows the origin's current state, so a
//! replayed, late or repeated event changes nothing.
use crate::apps::capability_contract_bridge::manifest_to_capability_report_with_state;
use serde::Deserialize;
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use std::collections::BTreeSet;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::Result;
use veyndo_core::document::{lenient, view};
use veyndo_intelligence::domain::knowledge_projection::{
    AppCapability, AppFacts, ModelVersion, OriginKind, app, model,
};
use veyndo_intelligence::store::knowledge_projection as store;

/// The outbox kinds this projection follows.
pub(crate) const PROJECTED_KINDS: [&str; 9] = [
    "commerce.model.compiled",
    "app.installed",
    "app.activated",
    "app.deactivated",
    "intelligence.experiment.changed",
    "intelligence.experiment.result",
    "intelligence.run.changed",
    "intelligence.build.failed",
    "projection.knowledge.requested",
];

/// The record an event names.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Named {
    #[serde(deserialize_with = "lenient")]
    model_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    app: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    task_id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    state: Option<String>,
}

/// Brings the projection of the record an event names up to date.
pub(crate) async fn project(
    tx: &mut Transaction<'_, Postgres>,
    t: &str,
    kind: &str,
    data: &Value,
) -> Result<()> {
    if !PROJECTED_KINDS.contains(&kind) {
        return Ok(());
    }
    let named: Named = view(data);
    match kind {
        "commerce.model.compiled" => match named.model_id.as_deref() {
            Some(id) => models(tx, t, Some(id)).await,
            None => Ok(()),
        },
        "app.installed" | "app.activated" | "app.deactivated" => match named.app.as_deref() {
            Some(id) => apps(tx, t, Some(id)).await,
            None => Ok(()),
        },
        "intelligence.experiment.changed" | "intelligence.experiment.result" => {
            match named.id.as_deref() {
                Some(id) => store::experiments(tx, t, Some(id)).await,
                None => Ok(()),
            }
        }
        // A run that is queued, working or paused has not ended in anything yet.
        "intelligence.run.changed" => match (named.task_id.as_deref(), named.state.as_deref()) {
            (_, Some("queued" | "running" | "paused")) | (None, _) => Ok(()),
            (Some(id), _) => store::runs(tx, t, Some(id)).await,
        },
        "intelligence.build.failed" => match named.id.as_deref() {
            Some(id) => store::builds(tx, t, Some(id)).await,
            None => Ok(()),
        },
        _ => {
            models(tx, t, None).await?;
            apps(tx, t, None).await?;
            store::experiments(tx, t, None).await?;
            store::runs(tx, t, None).await?;
            store::builds(tx, t, None).await?;
            store::completed(tx, t).await
        }
    }
}

/// Projects one business model with its versions, or every model of the shop.
async fn models(tx: &mut Transaction<'_, Postgres>, t: &str, only: Option<&str>) -> Result<()> {
    let rows = veyndo_orders::store::commerce_models::model_versions(tx, t, only).await?;
    let mut current = Vec::new();
    for versions in rows.chunk_by(|a, b| a.model_id == b.model_id) {
        let id = &versions[0].model_id;
        let versions = versions
            .iter()
            .map(|v| ModelVersion {
                version: v.version.clone(),
                digest: v.compiled_digest.clone(),
                definition: v.definition.clone(),
            })
            .collect::<Vec<_>>();
        if let Some(projected) = model(id, &versions) {
            store::apply(tx, t, &projected).await?;
            current.push(id.clone());
        }
    }
    store::remainder(tx, t, OriginKind::Model, only, &current).await
}

/// Projects one active app package, or every one of the shop; an inactive package is archived.
async fn apps(tx: &mut Transaction<'_, Postgres>, t: &str, only: Option<&str>) -> Result<()> {
    let rows = veyndo_app_platform::store::app_host_reads::installed(tx, t, only).await?;
    let mut current = Vec::new();
    for row in rows.into_iter().filter(|row| row.active) {
        let manifest: Manifest = match serde_json::from_value(row.manifest) {
            Ok(manifest) => manifest,
            Err(_) => {
                // One unreadable package must not keep the shop's other knowledge from updating.
                eprintln!("knowledge projection tenant={t} app={} unreadable", row.id);
                continue;
            }
        };
        if let Some(projected) = app(&facts(&manifest)) {
            store::apply(tx, t, &projected).await?;
            current.push(row.id);
        }
    }
    store::remainder(tx, t, OriginKind::App, only, &current).await
}

/// The structural facts of a package from its validated contract report; no descriptions.
fn facts(manifest: &Manifest) -> AppFacts {
    let report = manifest_to_capability_report_with_state(manifest, true);
    AppFacts {
        id: report.app_id,
        version: report.version,
        names: manifest.name.clone().into_iter().collect(),
        runtime: report.runtime,
        substrate: report.substrate,
        ring: report.ring,
        permissions: report.permissions,
        events: report.events,
        surfaces: report.surfaces,
        routes: manifest
            .api_routes
            .iter()
            .map(|r| (r.method.clone(), r.path.clone()))
            .collect(),
        dependencies: manifest
            .distribution
            .iter()
            .flat_map(|d| &d.dependencies)
            .map(|d| (d.app.clone(), d.version.clone()))
            .collect(),
        capabilities: report
            .contracts
            .into_iter()
            .map(|c| AppCapability {
                operations: c
                    .transitions
                    .iter()
                    .map(|t| t.operation.clone())
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
                requires: c
                    .dependencies
                    .iter()
                    .map(|d| d.capability_id.clone())
                    .collect(),
                id: c.id,
                version: c.version,
                states: c.states,
                permissions: c.permissions,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::facts;
    use veyndo_app_model::manifest::Manifest;
    use veyndo_intelligence::domain::knowledge_projection::app;

    #[test]
    fn every_bundled_app_projects_its_contracts_within_the_section_bounds() {
        for id in ["site_forms", "marketplaces", "email", "storyfront"] {
            let raw = veyndo_app_platform::domain::approval::built_in(id).unwrap();
            let manifest: Manifest = serde_json::from_str(raw).unwrap();
            let projected = app(&facts(&manifest)).unwrap();
            assert_eq!(projected.origin_id, id);
            assert!(!projected.sections.is_empty());
            assert!(
                projected.sections.iter().all(|s| s.len() <= 900),
                "{id}: {:?}",
                projected.sections.iter().map(String::len).max()
            );
            assert!(
                projected.edges.iter().all(|e| e.source_id == id),
                "{:?}",
                projected.edges
            );
        }
    }
}
