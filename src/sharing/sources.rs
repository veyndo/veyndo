//! A version of an app, a flow or a business model, read from where it already lives. The same read answers the shop
//! that offers it and, under system scope, the shop that takes it over; nothing is copied into the catalogue.
use crate::foundation::App;
use crate::modular_commerce::sharing::shared_document;
use veyndo_app_model::manifest::value_digest;
use veyndo_app_platform::domain::sharing::Source;
use veyndo_app_platform::store::developer_builds;
use veyndo_core::document_release::Kind;
use veyndo_core::{Error, Result, StatusCode, bad};
use veyndo_marketing::store::configuration_writes;
use veyndo_studio::store::history;

/// Recorded versions of a flow that are searched for the revision an offer names.
const HISTORY: i32 = 10_000;

fn unavailable() -> Error {
    Error(
        StatusCode::NOT_FOUND,
        "This version does not exist in this shop".into(),
    )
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
