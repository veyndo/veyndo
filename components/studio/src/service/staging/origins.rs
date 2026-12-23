//! Where a business of a shop came from, as a release unit: the head its publisher signed, with the values of the units it names. They go with the business from the sandbox it was imported into to the live shop and into every later sandbox, so the next package of the same business finds the state this one left from.
use super::snapshot::Tx;
use crate::store::business_origins::{self as db, Origin};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo_core::document::view;
use veyndo_core::{Result, bad, hash};

/// How the key of the unit starts; the publisher and the name of the business follow.
pub const KEY: &str = "business:";

/// The key and the value of the unit of one business.
pub fn unit(origin: &Origin) -> Result<(String, Value)> {
    let head: Value = serde_json::from_str(&origin.head).map_err(|_| bad("Invalid business"))?;
    Ok((
        format!("{KEY}{}/{}", origin.publisher, origin.name),
        json!({
            "publisher": origin.publisher,
            "name": origin.name,
            "version": origin.version,
            "digest": origin.digest,
            "head": head,
            "signature": origin.signature,
        }),
    ))
}

pub(super) async fn snapshot(
    tx: &mut Tx<'_>,
    t: &str,
    result: &mut Map<String, Value>,
) -> Result<()> {
    for origin in db::list(tx, t).await? {
        let (key, value) = unit(&origin)?;
        result.insert(key, value);
    }
    Ok(())
}

/// The value of a unit as the release chain carries it.
#[derive(Deserialize)]
struct Signed {
    publisher: String,
    name: String,
    version: String,
    digest: String,
    signature: Value,
}

/// A unit as a head names it.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Named {
    pub key: String,
    pub digest: String,
}
/// The units the head of an origin names.
pub fn named(origin: &Value) -> Vec<Named> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Unit {
        head: Head,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Head {
        units: Vec<Named>,
    }
    view::<Unit>(origin).head.units
}

/// Keeps the origin of a released business in the shop, with the values of its units from the sandbox.
pub(super) async fn publish(
    tx: &mut Tx<'_>,
    t: &str,
    stage: &str,
    value: &Value,
    actor: &str,
) -> Result<()> {
    let signed: Signed =
        serde_json::from_value(value.clone()).map_err(|_| bad("Invalid business"))?;
    // The sandbox holds the canonical text the digest was taken of; the value read back has to give it again.
    let known = db::list(tx, stage).await?;
    let origin = known
        .into_iter()
        .find(|origin| {
            (
                &origin.publisher,
                &origin.name,
                &origin.version,
                &origin.digest,
            ) == (
                &signed.publisher,
                &signed.name,
                &signed.version,
                &signed.digest,
            ) && origin.signature == signed.signature
                && hash(&origin.head) == signed.digest
        })
        .ok_or_else(|| bad("Invalid business"))?;
    let digests: Vec<String> = named(value).into_iter().map(|unit| unit.digest).collect();
    db::copy_values(tx, stage, t, &digests).await?;
    db::keep(tx, t, &origin, actor).await
}

/// Gives a new sandbox the origins of the shop it is a copy of.
pub(super) async fn copy(tx: &mut Tx<'_>, t: &str, id: &str, actor: &str) -> Result<()> {
    for origin in db::list(tx, t).await? {
        let (_, value) = unit(&origin)?;
        publish(tx, id, t, &value, actor).await?;
    }
    Ok(())
}
