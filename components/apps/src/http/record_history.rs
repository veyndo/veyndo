//! Bounded app-record history, current entity rights and restoration through the normal managed save path.
use crate::domain::entity_access::entity_access;
use crate::ports::Platform;
use crate::store::locks;
use crate::store::packages::package;
use crate::store::{named_versions, record_restore, records};
use axum::Json;
use axum::extract::{Path, State as Shared};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_storage::record_history as shared;
use veyndo_core::document::{lenient, view};
use veyndo_core::store::history_context::context;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad};
use veyndo_identity::store::shop_reads::actor_names;
use veyndo_identity::{merchant, permit};

fn entity<'a>(m: &'a Manifest, name: &str, h: &RequestContext, write: bool) -> Result<&'a Entity> {
    let e = m
        .entities
        .iter()
        .find(|e| e.name == name)
        .ok_or(bad("Unknown app entity"))?;
    permit(h, if write { "apps.manage" } else { "apps.read" })?;
    permit(h, "catalog.read")?;
    entity_access(m, e, h, "list")?;
    if write {
        if !m
            .actions
            .iter()
            .any(|a| a.entity.as_deref() == Some(e.name.as_str()) && a.handler == "save")
        {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "This entity has no restorable save action".into(),
            ));
        }
        entity_access(m, e, h, "save")?;
    }
    Ok(e)
}
/// The stored versions of one record, with the fields the reader may see today.
pub async fn list(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path((app, name, id)): Path<(String, String, String)>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    let m = package(&a, &t, &app, true).await?;
    let e = entity(&m, &name, &h, false)?;
    let mut tx = a.db.begin().await?;
    locks::tenant_scope(&mut tx, &t).await?;
    let key = records::key(&t, &app, &name, &id);
    let reader = record_restore::Current(&h);
    let recent = shared::list(&mut tx, key, &reader).await?;
    // Named versions are copies, so they stay listed after the recent history moved past them.
    let named = named_versions::list(&mut tx, key, &reader).await?;
    let actors: Vec<String> = (recent.iter())
        .filter_map(|r| r.get("actor"))
        .chain(named.iter().filter_map(|n| n.actor.clone()))
        .collect();
    tx.commit().await?;
    let names = actor_names(&a, &t, &actors).await?;
    let shown = |revision: i64,
                 fields: &Value,
                 actor: Option<String>,
                 source: String,
                 label: Option<String>,
                 created: String| {
        json!({"revision":revision,"fields":e.fields.iter().map(|f|(f.name.clone(),fields[&f.name].clone())).collect::<serde_json::Map<String,Value>>(),"actorName":actor.as_ref().and_then(|a|names.get(a)),"actor":actor,"source":source,"label":label,"createdAt":created})
    };
    let label = |revision: i64| {
        named
            .iter()
            .find(|n| n.revision == revision)
            .map(|n| n.label.clone())
    };
    let mut versions = recent
        .iter()
        .map(|r| {
            let revision = r.get::<i64, _>("revision");
            (
                revision,
                shown(
                    revision,
                    &r.get::<Value, _>("fields"),
                    r.get("actor"),
                    r.get("source"),
                    label(revision),
                    r.get("created_at"),
                ),
            )
        })
        .collect::<Vec<_>>();
    // Named versions are copies, so they stay listed after the recent history moved past them.
    for n in &named {
        if !versions.iter().any(|(revision, _)| *revision == n.revision) {
            versions.push((
                n.revision,
                shown(
                    n.revision,
                    &n.fields,
                    n.actor.clone(),
                    n.source.clone(),
                    Some(n.label.clone()),
                    n.created_at.clone(),
                ),
            ));
        }
    }
    versions.sort_by_key(|(revision, _)| std::cmp::Reverse(*revision));
    Ok(Json(
        json!({"versions":versions.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),"canRestore":entity(&m,&e.name,&h,true).is_ok()}),
    ))
}
/// The JSON fields `restore` reads, typed as it reads them.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RestoreInput {
    #[serde(deserialize_with = "lenient")]
    approve: Option<bool>,
    revision: Value,
}

/// Restores a stored version through the ordinary save of the entity, after explicit approval.
pub async fn restore(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path((app, name, id, revision)): Path<(String, String, String, i64)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: RestoreInput = view(&v);
    let t = merchant(&h)?;
    let m = package(&a, &t, &app, true).await?;
    let e = entity(&m, &name, &h, true)?;
    if input.approve != Some(true) || input.revision.as_i64().is_none() {
        return Err(bad("Approve restoration with the current revision"));
    }
    let mut tx = a.db.begin().await?;
    context(&mut tx, &h, "app.history.restore").await?;
    locks::tenant_scope(&mut tx, &t).await?;
    let result = shared::restore(
        &mut tx,
        records::key(&t, &app, &name, &id),
        revision,
        &record_restore::Restore {
            rules: a.rules,
            actor: &h,
            manifest: &m,
            entity: e,
            revision: &input.revision,
        },
    )
    .await
    .map_err(record_restore::error)?;
    tx.commit().await?;
    Ok(Json(result))
}

/// The JSON fields `label` reads.
#[derive(Deserialize, Default)]
#[serde(default)]
struct LabelInput {
    label: Value,
}
/// Names or unnames one stored version of a record (1–80 characters, at most 50 named versions).
pub async fn label(
    Shared(a): Shared<Platform>,
    h: RequestContext,
    Path((app, name, id, revision)): Path<(String, String, String, i64)>,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let input: LabelInput = view(&v);
    let t = merchant(&h)?;
    let m = package(&a, &t, &app, true).await?;
    entity(&m, &name, &h, true)?;
    let label = match &input.label {
        Value::Null => None,
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() || s.chars().count() > 80 || s.chars().any(char::is_control) {
                return Err(bad("Name a version with 1–80 characters"));
            }
            Some(s.to_string())
        }
        _ => return Err(bad("Name a version with 1–80 characters")),
    };
    let mut tx = a.db.begin().await?;
    locks::tenant_scope(&mut tx, &t).await?;
    let done = named_versions::name(
        &mut tx,
        records::key(&t, &app, &name, &id),
        revision,
        label.as_deref(),
    )
    .await
    .map_err(|_| bad("Version could not be named"))?;
    if !done {
        return Err(Error(
            StatusCode::CONFLICT,
            "Version unavailable or 50 versions are already named".into(),
        ));
    }
    tx.commit().await?;
    Ok(Json(json!({"revision":revision,"label":label})))
}
/// MCP calls the exact HTTP domain operations, retaining entity and historical read permissions.
pub fn schema(name: &str) -> Option<Value> {
    if !["merchant.app.history", "merchant.app.restore"].contains(&name) {
        return None;
    }
    Some(
        json!({"type":"object","additionalProperties":false,"properties":{"app":{"type":"string"},"entity":{"type":"string"},"id":{"type":"string"},"version":{"type":"integer"},"revision":{"type":"integer"},"approve":{"type":"boolean"}},"required":if name.ends_with("restore"){vec!["app","entity","id","version","revision","approve"]}else{vec!["app","entity","id"]}}),
    )
}
/// The app record and version a history capability names.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RecordHistoryArgs {
    #[serde(deserialize_with = "lenient")]
    app: Option<String>,
    #[serde(deserialize_with = "lenient")]
    entity: Option<String>,
    #[serde(deserialize_with = "lenient")]
    id: Option<String>,
    #[serde(deserialize_with = "lenient")]
    version: Option<i64>,
}

/// Runs a history capability through the same operations as the HTTP routes.
pub async fn invoke(a: &Platform, h: &RequestContext, name: &str, v: &Value) -> Result<Value> {
    let input: RecordHistoryArgs = view(v);
    let app = input.app.as_deref().ok_or(bad("App required"))?.to_owned();
    let entity = input
        .entity
        .as_deref()
        .ok_or(bad("Entity required"))?
        .to_owned();
    let id = input
        .id
        .as_deref()
        .ok_or(bad("Record required"))?
        .to_owned();
    if name == "merchant.app.history" {
        let Json(value) = list(Shared(a.clone()), h.clone(), Path((app, entity, id))).await?;
        return Ok(value);
    }
    if name != "merchant.app.restore" {
        return Err(bad("Unknown app history operation"));
    }
    let Json(value) = restore(
        Shared(a.clone()),
        h.clone(),
        Path((
            app,
            entity,
            id,
            input.version.ok_or(bad("Version required"))?,
        )),
        Json(v.clone()),
    )
    .await?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::schema;

    #[test]
    fn only_the_two_history_capabilities_have_a_schema_and_restore_needs_approval() {
        assert!(schema("merchant.app.other").is_none());
        let history = schema("merchant.app.history").unwrap();
        assert_eq!(history["required"].as_array().unwrap().len(), 3);
        let restore = schema("merchant.app.restore").unwrap();
        let required = restore["required"].as_array().unwrap();
        assert!(required.iter().any(|x| x == "approve"));
        assert!(required.iter().any(|x| x == "revision"));
        assert_eq!(restore["additionalProperties"], false);
    }
}
