//! Domain-separated Ed25519 handover. Import replays the native compiler and only creates a private preview.
use super::{
    CompileModelReq, experiences, live_surface, load_builtin_profile, order_store, publish_models,
    resolve_profile_for_tenant,
};
use crate::{
    auth::permit,
    foundation::{App, merchant},
};
use axum::{Json, extract::State};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_core::{RequestContext, Result, bad, conflict};
use veyndo_host::autonomous::{PortableProjectBundle, portable_project, scan_portable};
use veyndo_host::{plan::digest, tasks::SurfaceChannel};
use veyndo_identity::store::integrations;
use veyndo_intelligence::service::fact_signing;
use veyndo_studio::{store::experiences as store, types::experiences::Artifact};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Export {
    profile_id: String,
    /// Explicit opt-in for the active artifact, including editable source.
    artifact_digest: Option<String>,
    #[serde(default)]
    revoke_agent_keys: BTreeSet<String>,
}

fn message(value: &Value) -> String {
    format!("veyndo/handover/v2/{}", digest(value))
}

fn sign(mut value: Value) -> Result<Value> {
    let (key, signature) = fact_signing::sign_bytes(message(&value).as_bytes())?;
    let fields = value.as_object_mut().ok_or(bad("Invalid export"))?;
    fields.insert("keyId".into(), json!(key));
    fields.insert("signature".into(), json!(URL_SAFE_NO_PAD.encode(signature)));
    Ok(value)
}

fn verify(
    h: &RequestContext,
    mut value: Value,
) -> Result<(PortableProjectBundle, Option<Artifact>)> {
    let invalid = || bad("Invalid handover signature or content");
    let fields = value.as_object_mut().ok_or_else(invalid)?;
    let signature = fields.remove("signature").ok_or_else(invalid)?;
    let key = fields.remove("keyId").ok_or_else(invalid)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(signature.as_str().ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    if key.as_str() != fact_signing::key_id().as_deref()
        || !fact_signing::verify(message(&value).as_bytes(), &bytes)?
    {
        return Err(invalid());
    }
    let fields = value.as_object_mut().ok_or_else(invalid)?;
    fields.remove("revokedAgentKeys");
    let experience = serde_json::from_value(fields.remove("experience").ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    let bundle: PortableProjectBundle = serde_json::from_value(value).map_err(|_| invalid())?;
    let expected = portable_project(
        crate::project::host_catalog(),
        &bundle.profile,
        bundle.definitions.clone(),
        Some(crate::project::active_project(h)?),
    )
    .map_err(bad)?;
    if digest(&expected) != digest(&bundle) {
        return Err(invalid());
    }
    Ok((bundle, experience))
}

pub(super) async fn export(
    State(a): State<App>,
    h: RequestContext,
    Json(input): Json<Export>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    experiences::operator(&h)?;
    permit(&h, "settings.write")?;
    let profile = resolve_profile_for_tenant(&a.core.db, &t, &input.profile_id).await?;
    let surface = live_surface(&a, &h, &profile, SurfaceChannel::Storefront)?;
    if !input.revoke_agent_keys.is_empty() {
        permit(&h, "users")?;
        let keys = integrations::list(&a.core, &t).await?;
        if !input.revoke_agent_keys.iter().all(|id| {
            keys.iter().any(|k| {
                k.id == *id && k.agent_budget.is_some() && k.app_id.is_none() && k.expires.is_some()
            })
        }) {
            return Err(bad("Expected short-lived agent keys from this workspace"));
        }
    }
    let mut tx = a.core.db.begin().await?;
    let rows = if let Some(value) = profile.parameters.get("modelLock") {
        let lock: veyndo_host::composition::ModelLock =
            serde_json::from_value(value.clone()).map_err(|_| bad("Invalid model lock"))?;
        let mut pins: Vec<_> = lock.graph.instance_models.values().cloned().collect();
        pins.push(format!("{}@{}", profile.id, profile.version));
        order_store::definitions_for(&mut tx, &t, &pins).await?
    } else {
        Vec::new()
    };
    let all = rows
        .into_iter()
        .map(|row| {
            serde_json::from_value(row.definition).map_err(|_| bad("Invalid stored definition"))
        })
        .collect::<Result<Vec<_>>>()?;
    let bundle = portable_project(
        crate::project::host_catalog(),
        &profile,
        all,
        Some(crate::project::active_project(&h)?),
    )
    .map_err(bad)?;
    let mut value = json!(bundle);
    let fields = value.as_object_mut().ok_or(bad("Invalid bundle"))?;
    let experience = if let Some(expected) = input.artifact_digest {
        permit(&h, "channels.manage")?;
        let art = store::active(&mut tx, &t, &profile.id)
            .await?
            .ok_or(bad("No live artifact"))?;
        if expected != art.artifact_digest || art.model_digest != digest(&(&profile, &surface)) {
            return Err(conflict("Stale experience or model"));
        }
        let document = json!(art);
        scan_portable(&document).map_err(bad)?;
        document
    } else {
        Value::Null
    };
    fields.insert("experience".into(), experience);
    for id in &input.revoke_agent_keys {
        integrations::revoke(&mut tx, &t, id).await?;
    }
    fields.insert(
        "revokedAgentKeys".into(),
        json!(input.revoke_agent_keys.len()),
    );
    let signed = sign(value)?;
    tx.commit().await?;
    Ok(Json(signed))
}

pub(super) async fn import(
    State(a): State<App>,
    h: RequestContext,
    Json(value): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&a, &h)?;
    let operator = experiences::operator(&h)?;
    permit(&h, "settings.write")?;
    let (bundle, experience) = verify(&h, value)?;
    let profile = bundle.profile;
    let surface = live_surface(&a, &h, &profile, SurfaceChannel::Storefront)?;
    if let Some(art) = &experience {
        permit(&h, "channels.manage")?;
        art.check()?;
        if art.profile_id != profile.id || art.model_digest != digest(&(&profile, &surface)) {
            return Err(conflict("Incompatible experience"));
        }
    }
    let count = bundle.definitions.len();
    let mut tx = a.core.db.begin().await?;
    if count == 0 {
        if digest(&load_builtin_profile(&profile.id)?) != digest(&profile)
            || super::quote_store::model(&mut tx, &t, &profile.id, None)
                .await?
                .is_some()
        {
            return Err(conflict("Built-in profile mismatch"));
        }
    } else {
        let req = CompileModelReq {
            root_id: profile.id.clone(),
            version_req: format!("={}", profile.version),
            definitions: bundle.definitions,
        };
        let mut registry = veyndo_host::composition::ModelRegistry::default();
        for definition in &req.definitions {
            registry.register(definition.clone()).map_err(bad)?;
        }
        let graph = registry
            .compile(&req.root_id, &req.version_req)
            .map_err(bad)?;
        let recompiled =
            veyndo_host::composition::compile_model(graph, crate::project::active_project(&h)?)
                .map_err(bad)?;
        if profile.parameters.get("modelLock") != Some(&json!(recompiled)) {
            return Err(conflict(
                "Destination model does not reproduce the signed lock",
            ));
        }
        publish_models(&mut tx, &t, &h, req).await?;
    }
    let preview = if let Some(art) = experience {
        let revision = store::preview(&mut tx, &t, operator, &art).await?;
        Some(experiences::details(&mut tx, &t, &revision, &art).await?)
    } else {
        None
    };
    tx.commit().await?;
    Ok(Json(
        json!({"importedTenant":t,"profileId":profile.id,"importedDefinitions":count,"tasksCount":surface.tasks.len(),"preview":preview,"digest":bundle.digest}),
    ))
}
