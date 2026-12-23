//! Where a business of a shop came from, as a release unit: the head its publisher signed, with the values of the units it names. They go with the business from the sandbox it was imported into to the live shop and into every later sandbox, so the next package of the same business finds the state this one left from.
use super::snapshot::Tx;
use crate::ports::{ReleaseHost, ReleasePath};
use crate::store::business_origins::{self as db, Origin};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use veyndo_core::document::view;
use veyndo_core::document_release::child;
use veyndo_core::{Error, Result, bad, hash};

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

/// Where a business came from is true of the live shop only together with what came: refuses an origin while a part of
/// the business that the sandbox still has is neither live nor released with it. The origin is also what the next version is
/// compared with, so a part the sandbox changed goes along: left behind, it would look like the wish of this shop.
pub(super) fn complete(
    keys: &[String],
    current: &Value,
    actual: &Value,
    changed: impl Fn(&str) -> bool,
) -> Result<()> {
    for origin in keys.iter().filter(|key| key.starts_with(KEY)) {
        let units = current.get(origin).map(named).unwrap_or_default();
        let mut left = units
            .into_iter()
            .filter(|unit| current.get(&unit.key).is_some() && !keys.contains(&unit.key));
        let missing = |unit: &Named| actual.get(&unit.key).is_none();
        if let Some(unit) = left.find(|unit| missing(unit) || changed(&unit.key)) {
            return Err(if missing(&unit) {
                Error::conflict_at(
                    &child("/release/origin", &unit.key),
                    format!(
                        "{origin} says where {} came from, which is neither live nor part of this release",
                        unit.key
                    ),
                )
            } else {
                Error::conflict_at(
                    &child("/release/business", &unit.key),
                    format!(
                        "{origin} covers {}, which the sandbox changed and this release leaves out",
                        unit.key
                    ),
                )
            });
        }
    }
    Ok(())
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

/// Keeps the origin of a released business in the shop. A sandbox lends the text its digest was taken of with the values
/// of its units. The history of the shop holds the value, whose text has to give the digest again, and still has the values.
pub(super) async fn release<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    shops: ReleasePath<'_>,
    value: &Value,
    actor: &str,
) -> Result<()> {
    if let Some(stage) = shops.stage() {
        return publish(tx, shops.live, stage, value, actor).await;
    }
    let signed: Signed =
        serde_json::from_value(value.clone()).map_err(|_| bad("Invalid business"))?;
    let head = host.canonical(value.get("head").unwrap_or(&Value::Null));
    if hash(&head) != signed.digest {
        return Err(bad("Invalid business"));
    }
    let origin = Origin {
        publisher: signed.publisher,
        name: signed.name,
        version: signed.version,
        digest: signed.digest,
        head,
        signature: signed.signature,
    };
    db::keep(tx, shops.live, &origin, actor).await
}

/// Forgets where a business came from. What it brought stays, and the note stays in the history of the shop.
pub(super) async fn forget(tx: &mut Tx<'_>, t: &str, key: &str) -> Result<()> {
    let name = key
        .strip_prefix(KEY)
        .and_then(|name| name.split_once('/'))
        .ok_or_else(|| bad("Invalid business"))?;
    db::remove(tx, t, name.0, name.1).await
}

/// Gives a new sandbox the origins of the shop it is a copy of.
pub(super) async fn copy(tx: &mut Tx<'_>, t: &str, id: &str, actor: &str) -> Result<()> {
    for origin in db::list(tx, t).await? {
        let (_, value) = unit(&origin)?;
        publish(tx, id, t, &value, actor).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! What has to go live together with the origin of a business.
    use super::{complete, json};

    #[test]
    fn an_origin_goes_live_with_every_part_of_the_business_the_sandbox_has() {
        let origin = json!({"head": {"units": [
            {"key": "rule:big", "digest": "1"}, {"key": "offer:a/b@1.0.0", "digest": "2"}, {"key": "flow:gone", "digest": "3"},
        ]}});
        let sandbox =
            json!({"business:werkstatt/day": origin, "rule:big": {}, "offer:a/b@1.0.0": {}});
        let keys = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
        let asked = |chosen: &[&str], live| complete(&keys(chosen), &sandbox, &live, |_| false);
        let refused = asked(&["business:werkstatt/day", "rule:big"], json!({})).unwrap_err();
        assert_eq!(refused.0, veyndo_core::StatusCode::CONFLICT);
        assert!(refused.1.contains("offer:a/b@1.0.0"), "{}", refused.1);
        // A part the shop has already, or took out of the sandbox, is not missing.
        let live = json!({"offer:a/b@1.0.0": {}});
        assert!(asked(&["business:werkstatt/day", "rule:big"], live).is_ok());
        assert!(asked(&["rule:big"], json!({})).is_ok());
        // One the sandbox changed is, because the next version would find the old one here.
        let live = json!({"rule:big": {}, "offer:a/b@1.0.0": {}});
        let changed = |key: &str| key == "rule:big";
        let left = |chosen: &[&str]| complete(&keys(chosen), &sandbox, &live, changed);
        let refused = left(&["business:werkstatt/day"]).unwrap_err();
        assert!(refused.1.contains("covers rule:big"), "{}", refused.1);
        assert!(left(&["business:werkstatt/day", "rule:big"]).is_ok());
    }
}
