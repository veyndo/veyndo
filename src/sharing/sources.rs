//! A version of an app, a flow or a business model, read from where it already lives. The same read answers the shop
//! that offers it and, under system scope, the shop that takes it over; nothing is copied into the catalogue.
use crate::foundation::App;
use crate::modular_commerce::sharing::{own_models, shared_document};
use serde::Serialize;
use serde_json::Value;
use veyndo_app_model::manifest::value_digest;
use veyndo_app_platform::domain::sharing::Source;
use veyndo_app_platform::store::{developer_builds, shared_capabilities};
use veyndo_core::document_release::Kind;
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_marketing::store::configuration_writes;
use veyndo_studio::store::history;

/// Recorded versions of a flow that are searched for the revision an offer names.
const HISTORY: i32 = 10_000;
/// Builds the choice of the owner shows.
const LISTED: i64 = 200;

fn unavailable() -> Error {
    Error(
        StatusCode::NOT_FOUND,
        "This version does not exist in this shop".into(),
    )
}

/// A version its shop could offer, by the ids a preview takes.
#[derive(Serialize)]
pub(super) struct Offerable {
    kind: Kind,
    id: String,
    version: String,
    /// The app or the model it is a version of; a flow is its own id.
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<Value>,
}

/// What this shop made itself, for the kinds the person may change. Nothing it took over from another shop is in it.
pub(super) async fn own(a: &App, t: &str, may: impl Fn(Kind) -> bool) -> Result<Vec<Offerable>> {
    let mut found = vec![];
    let mut tx = a.core.db.begin().await?;
    if may(Kind::App) {
        let builds = shared_capabilities::studio_builds(&mut tx, t, LISTED).await?;
        found.extend(builds.into_iter().map(|build| Offerable {
            kind: Kind::App,
            id: build.id,
            version: build.version,
            name: build.app,
            title: build.title,
        }));
    }
    if may(Kind::Model) {
        for (id, version) in own_models(&mut tx, t).await? {
            found.push(Offerable {
                kind: Kind::Model,
                name: id.clone(),
                id,
                version,
                title: None,
            });
        }
    }
    tx.commit().await?;
    if may(Kind::Flow) {
        for flow in configuration_writes::list(&a.core, t, "flows").await? {
            found.push(Offerable {
                kind: Kind::Flow,
                name: flow.id.clone(),
                id: flow.id,
                version: flow.revision.to_string(),
                title: flow.data.get("name").cloned(),
            });
        }
    }
    let mut taken = vec![];
    let mut tx = a.core.db.begin().await?;
    for used in shared_capabilities::uses(&mut tx, t).await? {
        taken.extend([(used.kind.clone(), used.name), (used.kind, used.target_id)]);
    }
    tx.commit().await?;
    let outside = |one: &Offerable| {
        taken
            .iter()
            .any(|(kind, name)| kind == one.kind.name() && *name == one.name)
    };
    found.retain(|one| !outside(one));
    Ok(found)
}

/// One stored version by the ids its own shop uses.
pub(super) async fn read(a: &App, t: &str, kind: Kind, id: &str, version: &str) -> Result<Source> {
    let source = |name: Option<String>, digest, document| Source {
        kind,
        id: id.to_owned(),
        version: version.to_owned(),
        name,
        digest,
        document,
    };
    match kind {
        Kind::App => {
            let mut tx = a.core.db.begin().await?;
            let build = developer_builds::one(&mut tx, t, id).await?;
            tx.commit().await?;
            let build = build
                .filter(|build| build.version == version)
                .ok_or_else(unavailable)?;
            Ok(source(Some(build.app), build.digest, build.manifest))
        }
        Kind::Flow => {
            let revision: i64 = version
                .parse()
                .map_err(|_| bad("The version of a flow is its revision"))?;
            let mut tx = a.core.db.begin().await?;
            let now = configuration_writes::definition(&mut tx, t, "flows", id).await?;
            tx.commit().await?;
            let document = match now {
                Some(row) if row.revision == revision => Some(row.data),
                _ => history::definition(a, t, "flow", id, revision, HISTORY).await?,
            }
            .ok_or_else(unavailable)?;
            Ok(source(None, value_digest(&document), document))
        }
        Kind::Model => {
            let mut tx = a.core.db.begin().await?;
            let found = shared_document(&mut tx, t, id, version).await?;
            tx.commit().await?;
            let (digest, document) = found.ok_or_else(unavailable)?;
            Ok(source(Some(id.to_owned()), digest, document))
        }
        Kind::Card => Err(bad("Offer an app version, a flow or a business model")),
    }
}
