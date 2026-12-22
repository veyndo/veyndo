//! A person's unsaved draft meets a page saved in the meantime: the server merges both and names the places both sides changed; nothing is written here, the person saves the result.
use crate::{SiteState, normalize, validate};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::store::packages::package;
use veyndo_app_platform::store::record_merge::current;
use veyndo_core::document_merge::{DocumentKind, Met, Started, meet};
use veyndo_core::request_context::RequestContext;
use veyndo_core::{Result, bad};
use veyndo_identity::{merchant, permit};
use veyndo_studio::domain::decisions::decisions;

/// The page version a draft started from.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Base {
    revision: i64,
    fields: Value,
}
/// An unsaved draft: its page, the version it started from, its fields and the decisions made so far.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Draft {
    id: String,
    base: Option<Base>,
    fields: Value,
    #[serde(default)]
    merge: Value,
}

/// The saved page is the document, the draft the proposal: `mine` keeps what is saved, `ai` takes the draft.
pub(super) async fn merge_route(
    State(SiteState(site)): State<SiteState>,
    h: RequestContext,
    Json(v): Json<Value>,
) -> Result<Json<Value>> {
    let t = merchant(&h)?;
    permit(&h, "channels.manage")?;
    let draft: Draft = serde_json::from_value(v)
        .map_err(|_| bad("Send the page, the version the draft started from and its fields"))?;
    let base = draft.base.ok_or(bad(
        "The version the draft started from is needed to merge it",
    ))?;
    let decided = decisions(&h, &draft.merge)?;
    let a = site.core();
    let m = package(a, &t, "site_builder", true).await?;
    let entity = m
        .entities
        .iter()
        .find(|e| e.name == "pages")
        .ok_or(bad("Pages unavailable"))?;
    let mut tx = a.db.begin().await?;
    let (revision, saved) = current(&mut tx, &t, &m, entity, &draft.id).await?;
    tx.commit().await?;
    let wanted = normalize(&draft.fields)?;
    let mut met = Met {
        key: "draft".into(),
        kind: DocumentKind::Page.name(),
        id: draft.id,
        revision,
        started: base.revision,
        document: wanted.clone(),
        conflicts: vec![],
        protected: vec![],
        open: false,
    };
    // A page nobody saved, or that was deleted, has nothing to merge with.
    if revision != base.revision && revision > 0 {
        let started = Started {
            base: &normalize(&base.fields)?,
            proposed: &wanted,
        };
        (met.document, met.conflicts, met.open) = meet(
            DocumentKind::Page.shape(),
            started,
            &normalize(&saved)?,
            revision,
            decided.get("draft"),
            |fields| validate("pages", fields).is_ok(),
        );
    }
    Ok(Json(json!(met)))
}
