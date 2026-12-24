//! What a signed package brings goes into a private sandbox through the writers of a release. The caller checked the package and states the units as the release chain reads them; the sandbox and its release stay what they are for every other change.
use super::Baseline;
use super::release::{lock_units, write};
use super::snapshot::{Tx, snapshot};
use crate::domain::staging_access as access;
use crate::ports::{ReleaseHost, ReleasePath, Source};
use crate::store::business_origins::{self as db, Origin};
use crate::store::release_manifests::insert_values;
use serde_json::Value;
use veyndo_core::shop_scope::header;
use veyndo_core::store::history_context::context;
use veyndo_core::{RequestContext, Result};

/// Takes the locks of a release for these units and answers with what the sandbox consists of now.
pub async fn open<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    (live, stage): (&str, &str),
    keys: &[String],
) -> Result<Value> {
    access::permit(h, keys)?;
    context(tx, h, "staging.package").await?;
    lock_units(host, tx, live, stage, keys).await?;
    snapshot(host, tx, stage).await
}

/// Writes the units into the sandbox and refuses what it could not sell or run.
pub async fn receive<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    h: &RequestContext,
    stage: &str,
    keys: &[String],
    (units, before): (&Value, &Value),
) -> Result<()> {
    for key in keys.iter().filter(|key| key.starts_with("flow:")) {
        host.authorize_flow(h, &units[key])?;
    }
    let shops = ReleasePath {
        live: stage,
        from: Source::Package,
    };
    // The baseline of the sandbox stays, so everything that arrived is a change a person reviews before its release.
    let mut unused = Baseline::default();
    write(host, tx, h, shops, keys, (units, before), &mut unused).await
}

/// Keeps where the business came from, with the value of every unit its publisher signed.
pub async fn keep(
    tx: &mut Tx<'_>,
    h: &RequestContext,
    stage: &str,
    origin: &Origin,
    (digests, values): (&[String], &[String]),
) -> Result<()> {
    insert_values(tx, stage, digests, values).await?;
    db::keep(
        tx,
        stage,
        origin,
        header(h, "x-rac-user").unwrap_or("unknown"),
    )
    .await
}
