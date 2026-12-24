//! Shared managed app records: typed writes, optimistic revisions, bounded reads and local RLS context.
use crate::domain::{core_extensions, field_values, ontology, persistence};
use crate::ports::{Platform, RecordRules};
use crate::service::configuration_runtime::validate_fee;
use crate::store::asset_references::references;
use crate::store::core_references::validate_references;
use crate::store::languages::validate_languages;
use crate::store::package_fence::lock_package_write;
use crate::store::{locks, record_merge, record_write, records};
use serde_json::Value;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document::view;
use veyndo_core::store::history_context::context;
use veyndo_core::{Error, RequestContext, Result, State, StatusCode, bad, conflict};

/// The ontology projection a record page carries.
#[derive(serde::Serialize)]
struct Ontology {
    ontology: Value,
}

/// Keyset pages and indexed equality filters never hydrate an app's entire table.
pub async fn list_page(
    a: &State,
    t: &str,
    m: &Manifest,
    e: &Entity,
    input: &Value,
) -> Result<Value> {
    list_scoped(a, t, m, e, input, None).await
}
/// One bounded page of an entity; a public reader sees only records of its sales channel.
pub async fn list_scoped(
    a: &State,
    t: &str,
    m: &Manifest,
    e: &Entity,
    input: &Value,
    public_channel: Option<&str>,
) -> Result<Value> {
    if !m.permissions.contains(&"data.read".into()) {
        return Err(Error(StatusCode::FORBIDDEN, "App needs data.read".into()));
    }
    let plan = veyndo_app_storage::record_query::prepare(&m.permissions, e, input, public_channel)
        .map_err(persistence::error)?;
    let mut tx = a.db.begin().await?;
    locks::tenant_scope(&mut tx, t).await?;
    let page = veyndo_app_storage::queries::list(
        &mut tx,
        veyndo_app_storage::Scope {
            tenant: t,
            app: &m.id,
        },
        &e.name,
        &plan.query(),
    )
    .await
    .map_err(persistence::error)?;
    tx.commit().await?;
    let mut result = veyndo_app_storage::record_query::response(e, plan.limit, page);
    let page: records::RecordPage = view(&result);
    if let Some(graph) = ontology::project(t, m, e, &page.elements) {
        veyndo_core::document::merge(&mut result, Ontology { ontology: graph })?;
    }
    Ok(result)
}
/// One indexed record as saved, including records beyond the first page.
async fn saved(a: &State, t: &str, m: &Manifest, e: &Entity, id: &str) -> Result<Option<Value>> {
    if !m.permissions.contains(&"data.read".into()) {
        return Err(Error(StatusCode::FORBIDDEN, "App needs data.read".into()));
    }
    let mut tx = a.db.begin().await?;
    locks::tenant_scope(&mut tx, t).await?;
    let row = records::get(&mut tx, t, &m.id, &e.name, id, false).await?;
    tx.commit().await?;
    Ok(row)
}
fn revision(row: Option<&Value>) -> i64 {
    row.and_then(|row| records::RecordMeta::of(row).revision)
        .unwrap_or(0)
}
/// The current version of a record a proposal may be based on: its revision, 0 without a record, and its fields.
pub async fn readable(
    a: &State,
    t: &str,
    m: &Manifest,
    e: &Entity,
    id: &str,
) -> Result<(i64, Value)> {
    if !m.permissions.contains(&"data.read".into()) {
        return Err(Error(StatusCode::FORBIDDEN, "App needs data.read".into()));
    }
    let mut tx = a.db.begin().await?;
    let now = record_merge::current(&mut tx, t, m, e, id).await?;
    tx.commit().await?;
    Ok(now)
}
/// Prepares a machine-written save of one record: puts back in `fields` what a person protected and names it.
/// The returned revision is the one the comparison used, so a save bound to it cannot meet another state.
pub async fn keep_protected(
    a: &Platform,
    t: &str,
    m: &Manifest,
    e: &Entity,
    id: &str,
    fields: &mut Value,
) -> Result<(i64, Vec<String>)> {
    let row = saved(a, t, m, e, id).await?;
    let names = a
        .rules
        .keep_protected(m, row.as_ref().unwrap_or(&Value::Null), fields);
    Ok((revision(row.as_ref()), names))
}
/// Saves one record an agent or integration sent. Unlike a proposal nobody reviews this write, so a change to
/// a protected part is refused and named instead of being put back silently.
pub async fn save_by_machine(
    a: &Platform,
    t: &str,
    m: &Manifest,
    e: &Entity,
    v: &Value,
    h: &RequestContext,
) -> Result<Value> {
    let mut input = v.clone();
    if let (Some(id), Some(fields)) = (
        records::RecordMeta::of(v).id.as_str(),
        input.get_mut("fields"),
    ) {
        let (_, names) = keep_protected(a, t, m, e, id, fields).await?;
        if !names.is_empty() {
            return Err(conflict(&format!(
                "Only a person may change protected parts of this record: {}",
                names.join(", ")
            )));
        }
    }
    save(a, t, m, e, &input, h).await
}
/// Saves one record for an actor with the rights of its entity and records who did it.
pub async fn save(
    a: &Platform,
    t: &str,
    m: &Manifest,
    e: &Entity,
    v: &Value,
    h: &RequestContext,
) -> Result<Value> {
    core_extensions::access(e, h, true)?;
    let mut tx = a.db.begin().await?;
    context(&mut tx, h, "app.save").await?;
    let result = save_tx(a.rules, &mut tx, t, m, e, v).await?;
    tx.commit().await?;
    Ok(result)
}
/// Saves one record inside the transaction of the caller.
pub async fn save_tx(
    rules: &dyn RecordRules,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    m: &Manifest,
    e: &Entity,
    v: &Value,
) -> Result<Value> {
    write_tx(rules, tx, t, m, e, v, false).await
}
/// Replayable native imports preserve the ordinary package -> route -> record lock order and all field validators.
pub async fn import_tx(
    rules: &dyn RecordRules,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    m: &Manifest,
    e: &Entity,
    v: &Value,
) -> Result<Value> {
    write_tx(rules, tx, t, m, e, v, true).await
}
async fn write_tx(
    rules: &dyn RecordRules,
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    t: &str,
    m: &Manifest,
    e: &Entity,
    v: &Value,
    replay: bool,
) -> Result<Value> {
    if !m.permissions.contains(&"data.write".into()) {
        return Err(Error(StatusCode::FORBIDDEN, "App needs data.write".into()));
    }
    lock_package_write(tx, t, m).await?;
    let normalized = rules.normalize(m, v)?;
    let v = &normalized;
    let meta = records::RecordMeta::of(v);
    field_values::validate(e, &meta.fields)?;
    rules.validate(tx, t, m, e, v).await?;
    validate_references(tx, t, e, &meta.fields).await?;
    references(tx, t, e, &meta.fields).await?;
    if e.fields
        .iter()
        .any(|f| f.translatable || f.kind == "richtext")
    {
        validate_languages(tx, t, e, &meta.fields).await?;
    }
    if let Some(c) = &m.configuration
        && c.entity == e.name
        && let Some(fee) = meta.fields[&c.price_field].as_i64()
    {
        validate_fee(c, fee).await?;
    }

    let id = meta
        .id
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 100)
        .ok_or(bad("Record id required"))?;
    locks::tenant_scope(tx, t).await?;
    record_write::apply(tx, t, m, e, id, v, replay).await
}
