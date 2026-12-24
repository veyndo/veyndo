//! What the shop that built a capability does: look at every field that would leave, have a flow or a model reviewed,
//! offer the exact version it looked at, and withdraw it. A person decides; no key and no agent offers anything.
use super::{own_values, sources};
use crate::auth;
use crate::commerce;
use crate::foundation::App;
use crate::modular_commerce::sharing::facts;
use crate::staging;
use axum::Json;
use axum::extract::{Path, State};
use serde::Deserialize;
use serde_json::{Value, json};
use veyndo_app_platform::domain::shared_review;
use veyndo_app_platform::domain::sharing::{Card, Prepared, Source, prepare};
use veyndo_app_platform::service::shared_capabilities as catalogue;
use veyndo_app_platform::store::shared_capabilities as rows;
use veyndo_core::document_release::{Decision, Kind};
use veyndo_core::shop_scope::header;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, conflict};

/// One version of a document in the shop of the request.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Version {
    kind: Kind,
    /// The build of an app, the flow or the model.
    id: String,
    version: String,
}

/// What the owner looks at and, with the digest of what they saw, decides.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Asked {
    kind: Kind,
    id: String,
    version: String,
    card: Card,
    #[serde(default)]
    decisions: Vec<Decision>,
    #[serde(default)]
    offer_digest: Option<String>,
    #[serde(default)]
    approve: bool,
}

/// The right to change the document an offer is made from; nobody shares what they may not even edit. Other kinds leave
/// in the package of a whole business only and are refused where the document is read.
fn right(kind: Kind) -> &'static str {
    match kind {
        Kind::Flow => "automation.manage",
        Kind::Model => "settings.write",
        _ => "developer.manage",
    }
}

/// The live shop of a person who may manage its apps and this kind of document. The check of the texts names customers
/// it finds, so it also needs the right to read them.
async fn owner(a: &App, h: &RequestContext, kind: Kind) -> Result<String> {
    auth::permit(h, "apps.manage")?;
    auth::permit(h, "customers.read")?;
    auth::permit(h, right(kind))?;
    staging::live(a, h).await
}
fn actor(h: &RequestContext) -> &str {
    header(h, "x-rac-user").unwrap_or("credential")
}
fn personal(h: &RequestContext) -> Result<()> {
    if h.principal.personal_session || actor(h) == "bootstrap" {
        return Ok(());
    }
    Err(Error(
        StatusCode::FORBIDDEN,
        "Only a signed-in person decides what leaves the shop".into(),
    ))
}

async fn prepared(a: &App, t: &str, asked: Asked) -> Result<Prepared> {
    let source = sources::read(a, t, asked.kind, &asked.id, &asked.version).await?;
    let card = json!(asked.card);
    let own = own_values::of(a, t, &[&source.document, &card]).await?;
    let main = commerce::config(a, t).await?.0.main_locale.clone();
    prepare(source, asked.card, asked.decisions, &main, &own)
}

/// Everything that would leave the shop, everything that holds it back, and where the five reviews stand.
pub(super) async fn preview(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Asked>,
) -> Result<Json<Value>> {
    let t = owner(&a, &h, asked.kind).await?;
    let prepared = prepared(&a, &t, asked).await?;
    let mut tx = a.core.db.begin().await?;
    let reviews = catalogue::reviews(&mut tx, &t, &prepared.source).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"offer": prepared.preview(), "reviews": reviews}),
    ))
}

/// Runs the five reviews of a flow or a model over exactly the stored version.
pub(super) async fn review(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Version>,
) -> Result<Json<Value>> {
    let t = owner(&a, &h, asked.kind).await?;
    let source = sources::read(&a, &t, asked.kind, &asked.id, &asked.version).await?;
    let concluded = concluded(&a, &h, &t, &source).await?;
    let mut tx = a.core.db.begin().await?;
    catalogue::record(&mut tx, &t, &source, &concluded, actor(&h)).await?;
    let reviews = catalogue::reviews(&mut tx, &t, &source).await?;
    tx.commit().await?;
    Ok(Json(json!(reviews)))
}
async fn concluded(
    a: &App,
    h: &RequestContext,
    t: &str,
    source: &Source,
) -> Result<
    Vec<(
        veyndo_app_platform::domain::release_review::Role,
        veyndo_app_platform::domain::release_review::Conclusion,
    )>,
> {
    match source.kind {
        Kind::Flow => Ok(shared_review::flow(&source.id, &source.document)),
        Kind::Model => {
            let found = facts(a, h, t, &source.document).await?;
            Ok(shared_review::model(&source.id, &source.document, &found))
        }
        _ => Err(bad(
            "The reviews of an app belong to its build; run them in App Studio",
        )),
    }
}

/// Offers the version the owner looked at. Anything that changed since then needs another look.
pub(super) async fn offer(
    State(a): State<App>,
    h: RequestContext,
    Json(asked): Json<Asked>,
) -> Result<Json<Value>> {
    personal(&h)?;
    if !asked.approve {
        return Err(bad("Approve the fields that leave the shop first"));
    }
    let seen = asked
        .offer_digest
        .clone()
        .ok_or_else(|| bad("Name the digest of the offer you looked at"))?;
    let t = owner(&a, &h, asked.kind).await?;
    if asked.kind == Kind::Model {
        let known = catalogue::taken(&a.core, &t).await?;
        if sources::parts(&a, &known).await?.contains(&asked.id) {
            return Err(catalogue::from_outside());
        }
    }
    let prepared = prepared(&a, &t, asked).await?;
    prepared.admit()?;
    if prepared.offer_digest() != seen {
        return Err(conflict(
            "The version, its card or the shop changed since you looked at it; look at it again",
        ));
    }
    let mut tx = a.core.db.begin().await?;
    let id = catalogue::offer(&mut tx, &t, &prepared, actor(&h)).await?;
    tx.commit().await?;
    Ok(Json(
        json!({"id": id, "digest": prepared.digest, "state": "shared"}),
    ))
}

/// The offers of this shop and what it took over from others.
pub(super) async fn list(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    auth::permit(&h, "apps.read")?;
    let t = staging::live(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    let offers = rows::of_shop(&mut tx, &t).await?;
    tx.commit().await?;
    let taken = catalogue::taken(&a.core, &t).await?;
    Ok(Json(json!({"offers": offers, "taken": taken})))
}

/// What this shop could offer, for the kinds of documents the person may change.
pub(super) async fn sources(State(a): State<App>, h: RequestContext) -> Result<Json<Value>> {
    auth::permit(&h, "apps.manage")?;
    let t = staging::live(&a, &h).await?;
    let own = sources::own(&a, &t, |kind| auth::permit(&h, right(kind)).is_ok()).await?;
    Ok(Json(json!({"sources": own})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Approval {
    approve: bool,
}
/// Ends an offer. Whoever took the version keeps it and sees that it was withdrawn.
pub(super) async fn withdraw(
    State(a): State<App>,
    h: RequestContext,
    Path(id): Path<String>,
    Json(asked): Json<Approval>,
) -> Result<Json<Value>> {
    personal(&h)?;
    if !asked.approve {
        return Err(bad("Approve the withdrawal first"));
    }
    auth::permit(&h, "apps.manage")?;
    let t = staging::live(&a, &h).await?;
    let mut tx = a.core.db.begin().await?;
    catalogue::withdraw(&mut tx, &t, &id, actor(&h)).await?;
    tx.commit().await?;
    Ok(Json(json!({"id": id, "state": "withdrawn"})))
}
