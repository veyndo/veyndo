//! A proposed save meets its record as it is now: later edits of a person are merged by the shared document merge,
//! protected parts stay, and without the version the proposal started from a changed record is never written.
use crate::domain::field_values;
use crate::ports::RecordRules;
use crate::store::{locks, records};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_app_model::Entity;
use veyndo_app_model::manifest::Manifest;
use veyndo_core::document_merge::{Conflict, Decided, DocumentKind, Met, Started, meet};
use veyndo_core::{Error, Result, State};

/// A proposed save of one record and the version it started from.
pub struct Proposed<'a> {
    pub id: &'a str,
    pub revision: i64,
    pub fields: &'a Value,
    pub base: Option<&'a Value>,
}

/// The current version of a record: its revision, 0 without a record, and its declared fields.
pub async fn current(
    conn: &mut sqlx::PgConnection,
    t: &str,
    m: &Manifest,
    e: &Entity,
    id: &str,
) -> Result<(i64, Value)> {
    locks::tenant_scope(conn, t).await?;
    let row = records::get(conn, t, &m.id, &e.name, id, false).await?;
    Ok(row.map_or((0, Value::Null), |row| {
        let revision = records::RecordMeta::of(&row).revision.unwrap_or(0);
        let mut fields = records::project(e, &row);
        if let Some(members) = fields.as_object_mut() {
            members.retain(|name, _| e.fields.iter().any(|f| f.name == *name));
        }
        (revision, fields)
    }))
}

/// The fields of an earlier version, if the bounded record history still keeps it.
pub async fn version(
    a: &State,
    t: &str,
    m: &Manifest,
    e: &Entity,
    id: &str,
    revision: i64,
) -> Result<Option<Value>> {
    let mut tx = a.db.begin().await?;
    locks::tenant_scope(&mut tx, t).await?;
    let key = records::key(t, &m.id, &e.name, id);
    let fields = veyndo_app_storage::record_history::fields(&mut tx, key, revision).await?;
    tx.commit().await?;
    Ok(fields)
}

/// Merges a proposal into the record as it is now, together with the record's current fields. A record that
/// nobody changed since takes the proposal as it was reviewed.
pub async fn merge(
    rules: &dyn RecordRules,
    conn: &mut sqlx::PgConnection,
    t: &str,
    (m, e): (&Manifest, &Entity),
    proposed: &Proposed<'_>,
    decided: Option<&Decided>,
) -> Result<(Met, Value)> {
    let (revision, now) = current(conn, t, m, e, proposed.id).await?;
    let kind = rules.document(m, e);
    let mut met = Met {
        key: "app".into(),
        kind: kind.name(),
        id: proposed.id.into(),
        revision,
        started: proposed.revision,
        document: proposed.fields.clone(),
        conflicts: vec![],
        protected: vec![],
        open: false,
    };
    if revision == proposed.revision {
        return Ok((met, now));
    }
    let Some(base) = proposed.base.filter(|_| revision > 0) else {
        return Err(Error::revision(
            revision,
            "App record changed since the proposal, and the version it started from is unknown; prepare it again",
        ));
    };
    let form = |fields: &Value| stored_form(rules, m, proposed.id, fields);
    let merged = merge_fields(
        rules,
        (m, e, kind),
        [&form(base), &form(&now), &form(proposed.fields)],
        revision,
        decided,
    );
    (met.document, met.conflicts, met.open, met.protected) = merged;
    Ok((met, now))
}

/// The form a save stores, without empty members, so that only real changes differ between the versions.
fn stored_form(rules: &dyn RecordRules, m: &Manifest, id: &str, fields: &Value) -> Value {
    let present = |mut fields: Value| {
        if let Some(members) = fields.as_object_mut() {
            members.retain(|_, value| !value.is_null());
        }
        fields
    };
    let input = json!({"id":id,"revision":0,"fields":present(fields.clone())});
    rules.normalize(m, &input).map_or_else(
        |_| present(fields.clone()),
        |saved| present(records::RecordMeta::of(&saved).fields),
    )
}

/// The merged fields, the places both sides changed, whether one is undecided, and the protected parts the
/// proposal wanted to change. Nobody is asked about a protected part: it is the person's by their own mark.
fn merge_fields(
    rules: &dyn RecordRules,
    (m, e, kind): (&Manifest, &Entity, DocumentKind),
    [base, now, wanted]: [&Value; 3],
    revision: i64,
    decided: Option<&Decided>,
) -> (Value, Vec<Conflict>, bool, Vec<String>) {
    let shape = kind.shape();
    let valid = |fields: &Value| {
        rules.check(m, e, fields).is_ok() && field_values::validate(e, fields).is_ok()
    };
    let against = |wanted: &Value, decided: Option<&Decided>| {
        let started = Started {
            base,
            proposed: wanted,
        };
        meet(shape, started, now, revision, decided, valid)
    };
    let mut admitted = wanted.clone();
    let guarded: BTreeSet<String> = rules
        .keep_protected(m, now, &mut admitted)
        .into_iter()
        .collect();
    let (mut document, conflicts, open) = against(&admitted, decided);
    rules.keep_protected(m, now, &mut document);
    if guarded.is_empty() {
        return (document, conflicts, open, vec![]);
    }
    // Which of the protected parts the proposal itself would have changed: where its own change had landed, or
    // where it had met the person's.
    let (mut unguarded, contested, _) = against(wanted, None);
    let landed = rules.keep_protected(m, now, &mut unguarded);
    let protected = guarded
        .into_iter()
        .filter(|name| {
            landed.contains(name)
                || contested
                    .iter()
                    .any(|c| c.pointer.split('/').any(|part| part == name))
        })
        .collect();
    (document, conflicts, open, protected)
}
