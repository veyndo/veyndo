//! A version of an app, a flow or a business model, read from where it already lives. The same read answers the shop
//! that offers it and, under system scope, the shop that takes it over; nothing is copied into the catalogue.
use crate::foundation::App;
use crate::modular_commerce::sharing::{own_models, shared_document};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use veyndo_app_model::manifest::value_digest;
use veyndo_app_platform::domain::package_contract::together;
use veyndo_app_platform::domain::sharing::Source;
use veyndo_app_platform::service::shared_capabilities::{self as catalogue, Taken};
use veyndo_app_platform::store::{developer_builds, package_contracts, shared_capabilities};
use veyndo_core::document::view;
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
    let known = catalogue::taken(&a.core, t).await?;
    let parts = parts(a, &known).await?;
    let outside = |one: &Offerable| {
        let of_kind = |there: &&Taken| there.used.kind == one.kind.name();
        known
            .iter()
            .filter(of_kind)
            .any(|there| [&there.used.name, &there.used.target_id].contains(&&one.name))
            || one.kind == Kind::Model && parts.contains(&one.name)
    };
    found.retain(|one| !outside(one));
    Ok(found)
}

/// The ids of all models that came with what this shop took over. A part arrives with its model and has no record of its
/// own, so it is read where the model was published.
pub(super) async fn parts(a: &App, known: &[Taken]) -> Result<BTreeSet<String>> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Shared {
        definitions: Vec<Part>,
    }
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Part {
        id: String,
    }
    let mut found = BTreeSet::new();
    let mut tx = a.core.db.begin().await?;
    for Taken { used, .. } in known {
        if used.kind != Kind::Model.name() {
            continue;
        }
        let there = shared_document(&mut tx, &used.environment, &used.name, &used.version).await;
        let document = match there {
            Ok(there) => there.map(|(_, document)| document),
            // A later release can bring a built-in model of the same name; nothing of it is offered then.
            Err(refused) if refused.0 == StatusCode::CONFLICT => None,
            Err(refused) => return Err(refused),
        };
        let shared: Shared = view(&document.unwrap_or_default());
        found.extend(shared.definitions.into_iter().map(|part| part.id));
    }
    tx.commit().await?;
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
            let build = build
                .filter(|build| build.version == version)
                .ok_or_else(unavailable)?;
            // App Studio stores a definition. Its contract is the one this shop published the version with.
            let contract = package_contracts::published_with(&mut tx, t, &build.manifest).await?;
            tx.commit().await?;
            let document = together(build.manifest, contract);
            Ok(source(Some(build.app), build.digest, document))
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
        _ => Err(bad("Offer an app version, a flow or a business model")),
    }
}
