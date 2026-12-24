//! Portable handover of a business without the fields that are named like a secret: signed export of models, offers, evaluators, pools and experiences,
//! and the import that rebuilds the experiences for the receiving shop.
use crate::foundation::{App, merchant};
use crate::glass_ops::{enforce_operator_role, glass_signing_secret};
use crate::glass_ops_build::{
    BuildScope, SOURCES_LIMIT, build_context, bundle_from_row, queue_derived,
};
use crate::glass_ops_checks::{ImportNote, RunChecks};
use crate::glass_ops_quality::within_reach;
use axum::extract::{DefaultBodyLimit, State};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use veyndo_core::{RequestContext, Result, bad};
use veyndo_host::glass::{
    PortableHandoverBundle, build_signed_handover_bundle, synthesize_experience_bundle,
    verify_signed_handover_bundle,
};
use veyndo_identity::route_policy::SecureRoutes;
use veyndo_kernel::eis::register_wasm_evaluator_persistent;
use veyndo_kernel::traits::KernelRegistry;
use veyndo_studio::store::glass::{
    GlassArtifactRow, GlassDeploymentRow, list_active_deployments, list_artifacts,
};
use veyndo_studio::store::glass_quality::PromotionBlock;

async fn export_http(
    State(a): State<App>,
    h: RequestContext,
    Json(_): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();
    let project_lock = crate::modular_commerce::host_project_lock(registry);

    let model_locks = store
        .list_model_locks(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let offers = store
        .list_offers(&t, None)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let evaluators = store
        .list_evaluators(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;
    let pools = store
        .list_resource_pools(&t)
        .await
        .map_err(crate::modular_commerce::map_kernel_err)?;

    let mut tx = a.core.db.begin().await?;
    let artifacts = list_artifacts(&mut tx, &t).await?;
    let deployments = list_active_deployments(&mut tx, &t).await?;
    tx.commit().await?;

    let secret = glass_signing_secret(&a)?;
    let bundle = build_signed_handover_bundle(
        serde_json::to_value(&project_lock).unwrap_or(Value::Null),
        model_locks
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        offers
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        evaluators
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        pools
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        artifacts
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        deployments
            .into_iter()
            .filter_map(|v| serde_json::to_value(v).ok())
            .collect(),
        &secret,
    )
    .map_err(bad)?;

    Ok(Json(
        serde_json::to_value(bundle).map_err(|e| bad(e.to_string()))?,
    ))
}

/// Registers the shop's own price rules of a bundle. A rule of an app arrives with its app, whose package is
/// reviewed and approved in the target shop; the second answer names those.
async fn import_handover_evaluators(
    store: &veyndo_kernel::store::PgKernelStore,
    registry: &std::sync::Arc<std::sync::RwLock<KernelRegistry>>,
    tenant: &str,
    evaluators: &[Value],
) -> Result<(usize, Vec<String>)> {
    let mut count = 0usize;
    let mut of_apps = Vec::new();
    for ev_val in evaluators {
        let obj = ev_val.as_object();
        let port_id = obj
            .and_then(|m| m.get("portId"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let version = obj
            .and_then(|m| m.get("version"))
            .and_then(Value::as_str)
            .unwrap_or("1.0.0");
        let runtime_kind = obj
            .and_then(|m| m.get("runtimeKind"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let unit_schema = obj
            .and_then(|m| m.get("unitSchema"))
            .cloned()
            .unwrap_or_else(|| json!({}));
        let source_wat = obj
            .and_then(|m| m.get("metadata"))
            .and_then(Value::as_object)
            .and_then(|m| m.get("sourceWat"))
            .and_then(Value::as_str);
        if runtime_kind == "wasm"
            && let Some(wat) = source_wat
        {
            if crate::apps::price_rules::free_name(port_id).is_err() {
                of_apps.push(format!("{port_id}@{version}"));
                continue;
            }
            register_wasm_evaluator_persistent(
                store,
                registry,
                tenant,
                port_id,
                version,
                wat,
                unit_schema,
            )
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
            count += 1;
        }
    }
    Ok((count, of_apps))
}

async fn import_http(
    State(a): State<App>,
    h: RequestContext,
    Json(bundle): Json<PortableHandoverBundle>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    enforce_operator_role(&h, None)?;
    let secret = glass_signing_secret(&a)?;
    verify_signed_handover_bundle(&bundle, &secret).map_err(bad)?;

    let store = crate::modular_commerce::kernel_store_for_app(&a);
    let registry = crate::modular_commerce::host_kernel_registry();

    let (imported_evaluators, rules_of_apps) =
        import_handover_evaluators(&store, registry, &t, &bundle.evaluators).await?;

    let mut imported_pools = 0usize;
    for pool_val in &bundle.pools {
        let mut pool: veyndo_kernel::allocation::ResourcePool =
            serde_json::from_value(pool_val.clone()).map_err(|e| bad(e.to_string()))?;
        pool.tenant = t.clone();
        store
            .upsert_resource_pool(&pool)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_pools += 1;
    }

    let mut imported_models = 0usize;
    for m_val in &bundle.model_locks {
        let lock: veyndo_kernel::binding::ModelLock =
            serde_json::from_value(m_val.clone()).map_err(|e| bad(e.to_string()))?;
        store
            .publish_model_lock(&t, &lock)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_models += 1;
    }

    let mut imported_offers = 0usize;
    for o_val in &bundle.offers {
        let mut offer: veyndo_kernel::binding::OfferVersion =
            serde_json::from_value(o_val.clone()).map_err(|e| bad(e.to_string()))?;
        offer.tenant = t.clone();
        store
            .publish_offer(&offer)
            .await
            .map_err(crate::modular_commerce::map_kernel_err)?;
        imported_offers += 1;
    }

    let models = bundle
        .model_locks
        .iter()
        .map(|lock| ModelName::deserialize(lock).map(|m| (m.digest, m.id)))
        .collect::<std::result::Result<BTreeMap<_, _>, _>>()
        .map_err(|e| bad(e.to_string()))?;
    let experiences = import_experiences(
        &a,
        &h,
        &t,
        Experiences {
            source: bundle.bundle_digest.clone(),
            models,
            artifacts: &bundle.experience_artifacts,
            deployments: &bundle.active_deployments,
        },
    )
    .await?;

    Ok(Json(json!({
        "imported": true,
        "tenant": t,
        "bundleDigest": bundle.bundle_digest,
        "counts": {
            "evaluators": imported_evaluators,
            "pools": imported_pools,
            "modelLocks": imported_models,
            "offers": imported_offers,
            "experienceArtifacts": experiences.digests.len(),
            "deployments": 0,
        },
        "experienceDigests": experiences.digests,
        "pendingDeployments": experiences.pending,
        "refusedExperiences": experiences.refused,
        "priceRulesOfApps": rules_of_apps,
        "requiresRuntimeLlm": false,
    })))
}

/// Name and digest of a business model in a bundle.
#[derive(Deserialize)]
struct ModelName {
    id: String,
    digest: String,
}

/// Generated pages of another installation: what they come from, the business models here by digest, and the rows of the pages and of what was live.
pub(crate) struct Experiences<'a> {
    pub source: String,
    pub models: BTreeMap<String, String>,
    pub artifacts: &'a [Value],
    pub deployments: &'a [Value],
}

/// What became of them.
pub(crate) struct ImportedExperiences {
    /// New digest by the digest at the source. Digests name the shop, so they change with it.
    pub digests: BTreeMap<String, String>,
    /// Experiences that were live at the source and may go live here after their own audit.
    pub pending: Vec<Value>,
    pub refused: Vec<Value>,
}

/// Builds every experience again for this shop and queues it for measurement. Nothing goes live on the word of another installation.
pub(crate) async fn import_experiences(
    a: &App,
    h: &RequestContext,
    tenant: &str,
    from: Experiences<'_>,
) -> Result<ImportedExperiences> {
    let mut out = ImportedExperiences {
        digests: BTreeMap::new(),
        pending: Vec::new(),
        refused: Vec::new(),
    };
    let secret = glass_signing_secret(a)?;
    for value in from.artifacts {
        let row: GlassArtifactRow =
            serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
        let source = bundle_from_row(&row)?;
        let mut refuse = |reason: String| {
            out.refused.push(
                json!({ "sourceDigest": row.digest, "surface": row.surface, "reason": reason }),
            );
        };
        if let Err(refused) = within_reach(h, &row.surface) {
            refuse(refused.1);
            continue;
        }
        let Some(model_lock_id) = from.models.get(row.model_lock_digest.as_str()) else {
            refuse("the business model of this experience is not here".into());
            continue;
        };
        let context = build_context(
            a,
            h,
            BuildScope {
                tenant,
                model_lock_id,
                surface: &row.surface,
                principal: None,
                agreement: None,
            },
        )
        .await?;
        let input = context.input_like(tenant, &source, None);
        match synthesize_experience_bundle(&input, &secret) {
            Ok(built) => {
                let checks = RunChecks {
                    imported_from: Some(ImportNote {
                        bundle: from.source.clone(),
                        digest: row.digest.clone(),
                    }),
                    ..RunChecks::default()
                };
                queue_derived(a, tenant, &context, &input, &built, checks).await?;
                out.digests.insert(row.digest, built.digest);
            }
            Err(reason) => refuse(reason),
        }
    }
    for value in from.deployments {
        let live: GlassDeploymentRow =
            serde_json::from_value(value.clone()).map_err(|e| bad(e.to_string()))?;
        out.pending.push(json!({
            "surface": live.surface,
            "sourceDigest": live.active_digest,
            "candidateDigest": out.digests.get(&live.active_digest),
            "reason": PromotionBlock::AuditMissing,
        }));
    }
    Ok(out)
}

pub(crate) fn router() -> Router<App> {
    Router::new()
        .secure_route(
            "/api/merchant/commerce/glass/handover/export",
            &[("POST", "settings.read")],
            post(export_http),
        )
        .secure_route(
            "/api/merchant/commerce/glass/handover/import",
            &[("POST", "settings.write")],
            post(import_http).layer(DefaultBodyLimit::max(SOURCES_LIMIT)),
        )
}
