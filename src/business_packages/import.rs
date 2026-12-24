//! The shop that takes a business over: into a private sandbox, in one transaction, after a person agreed to every
//! permission, price, address, statement of a contract and source of a page in it and stated every value of their own.
//! The writers are those of a release, so what they refuse here is what a release would refuse, and a refusal leaves no
//! row. The live shop changes only with the release of the sandbox.
use super::review::{Checked, Place, admit, checked, place, refused, standing, stated};
use super::understood;
use super::upgrade::{self, Plan, Said, State as Became};
use crate::foundation::App;
use crate::staging::Releases;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo::tenant_scope::{Scope, scoped};
use veyndo_core::document_merge::{Decisions, Met};
use veyndo_core::process_config;
use veyndo_core::{Error, RequestContext, Result, StatusCode};
use veyndo_host::business_package::{Files, Head};
use veyndo_host::plan::canonical;
use veyndo_studio::service::staging::package;
use veyndo_studio::store::business_origins::Origin;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    files: Files,
    /// The digest of the package the person looked at.
    digest: String,
    approve: bool,
    /// The permissions, prices, addresses, statements of a contract and sources of a page the person agreed to.
    #[serde(default)]
    approved: BTreeSet<String>,
    /// Values of this shop for the inputs of the package.
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    /// The digest of the review, when the shop has something the package meets.
    upgrade: Option<String>,
    /// The side a person chose at each place both sides changed.
    #[serde(default)]
    decisions: Decisions,
    /// Units that stay as they are in this shop.
    #[serde(default)]
    keep: BTreeSet<String>,
}

fn conflicts(reason: &str, name: &str, detail: String) -> Error {
    refused(StatusCode::CONFLICT, reason, name, detail)
}

/// Whether a person agreed to exactly this package.
fn agreed(asked: &Asked, found: &Checked) -> Result<()> {
    if !asked.approve || asked.digest != found.signature.digest {
        let name = &found.signature.digest;
        return Err(conflicts(
            "review",
            name,
            "Review exactly this package and approve it".into(),
        ));
    }
    Ok(())
}

/// Whether a person decided every place, for the shop as it is, and agreed to everything new that acts, charges or calls.
fn decided(asked: &Asked, plan: &mut Plan) -> Result<()> {
    if let Some(step) = plan.waiting().find(|step| step.hidden) {
        let detail = format!(
            "{} waits for the choice of somebody who may read it",
            step.key
        );
        return Err(conflicts("waits", &step.key, detail));
    }
    let waiting = plan.steps.iter_mut();
    let waiting: Vec<Met> = waiting
        .filter(|step| step.state == Became::Waits)
        .filter_map(|step| step.merge.take())
        .collect();
    if !waiting.is_empty() {
        return Err(Error::merge(waiting));
    }
    let shown = asked.upgrade.as_ref();
    if shown.map_or(plan.meets, |shown| *shown != plan.digest) {
        return Err(conflicts(
            "looked",
            "",
            "The sandbox is another one than the review showed; look again".into(),
        ));
    }
    let open = plan
        .asks
        .iter()
        .find(|ask| !asked.approved.contains(&ask.id));
    open.map_or(Ok(()), |ask| {
        let place = format!("{}#{}", ask.unit, ask.pointer);
        let detail = format!("Nobody approved the {} at {place}", ask.kind);
        Err(conflicts(ask.kind, &place, detail))
    })
}

fn origin(head: &Head, found: &Checked) -> Origin {
    Origin {
        publisher: head.publisher.clone(),
        name: head.name.clone(),
        version: head.version.clone(),
        digest: found.signature.digest.clone(),
        head: canonical(head),
        signature: json!(found.signature),
    }
}

pub(super) async fn import_of(
    a: &App,
    h: &RequestContext,
    environment: &str,
    asked: Value,
) -> Result<Value> {
    let t = place(a, h, environment).await?;
    let asked: Asked = understood(asked)?;
    let found = checked(&asked.files, &process_config::get().publishers)?;
    agreed(&asked, &found)?;
    let head = &found.package.head;
    let business = json!({"publisher": head.publisher, "name": head.name, "version": head.version, "digest": found.signature.digest});
    scoped(Scope::System, async {
        let host = Releases(a);
        let mut keys: Vec<String> = found.package.units.keys().cloned().collect();
        keys.extend(head.inputs.keys().map(|name| format!("input:{name}")));
        keys.push(format!("business:{}/{}", head.publisher, head.name));
        if !head.sells.is_empty() {
            keys.push("settings".into());
        }
        let mut tx = a.core.db.begin().await?;
        let shop = package::open(&host, &mut tx, h, (&t, environment), &keys).await?;
        let place = Place { tx: &mut tx, live: &t, stage: environment };
        let standing = standing(h, place, &found, &shop).await?;
        if standing.replayed {
            tx.rollback().await?;
            return Ok(json!({"business": business, "environment": environment, "written": [], "replayed": true, "off": [], "unchecked": [], "pages": []}));
        }
        admit(&standing.against)?;
        let inputs = standing.inputs(&found, &shop, &asked.inputs)?;
        let open = head.inputs.iter().filter(|(name, _)| !inputs.settled.contains_key(*name));
        let open: BTreeMap<String, String> = open.map(|(name, kind)| (name.clone(), kind.clone())).collect();
        let mut values = asked.inputs.clone();
        values.retain(|name, _| !inputs.settled.contains_key(name));
        let unchecked = stated(&mut tx, (environment, &standing.settings), &open, &values).await?;
        let said = Said { decisions: &asked.decisions, keep: &asked.keep };
        let mut plan = upgrade::plan(a, h, &mut tx, (&found, &standing, &inputs), &shop, said).await?;
        admit(&plan.against)?;
        decided(&asked, &mut plan)?;
        let pages: Vec<Value> = plan.pages().collect();
        let written: Vec<String> = plan.units.keys().cloned().collect();
        let units = Value::Object(plan.units);
        package::receive(&host, &mut tx, h, environment, &written, (&units, &shop)).await?;
        let digests: Vec<String> = head.units.iter().map(|unit| unit.digest.clone()).collect();
        let values: Vec<String> = head.units.iter().map(|unit| canonical(&found.package.units[&unit.key])).collect();
        package::keep(&mut tx, h, environment, &origin(head, &found), (&digests, &values)).await?;
        tx.commit().await?;
        Ok(json!({
            "business": business, "environment": environment, "written": written, "replayed": false,
            // What a person still does: switch flows on, look at the values nobody could look up, and have pages built.
            "off": plan.off, "unchecked": unchecked, "pages": pages,
        }))
    })
    .await
}

pub(super) async fn import_http(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(asked): Json<Value>,
) -> Result<Json<Value>> {
    Ok(Json(import_of(&a, &h, &id, asked).await?))
}
