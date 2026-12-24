//! The package a business of this shop came in, with the values its publisher signed.
use super::Tx;
use serde_json::Value;
use std::collections::BTreeMap;
use veyndo_core::{Error, Result, StatusCode};
use veyndo_host::business_package::Head;
use veyndo_studio::store::business_origins::{self, Origin};
use veyndo_studio::store::release_manifests;

pub(super) struct Base {
    pub origin: Origin,
    pub head: Head,
    /// The value of every unit by key.
    pub units: BTreeMap<String, Value>,
}

pub(super) fn unreadable() -> Error {
    Error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "The recorded origin of a business cannot be read".into(),
    )
}

/// Every business the shop took over.
pub(super) async fn all(tx: &mut Tx<'_>, t: &str) -> Result<Vec<Origin>> {
    business_origins::list(tx, t).await
}

/// The state the business left its publisher in, if it came in a package.
pub(super) async fn of(
    tx: &mut Tx<'_>,
    t: &str,
    publisher: &str,
    name: &str,
) -> Result<Option<Base>> {
    let mut known = all(tx, t).await?.into_iter();
    let wanted = (publisher, name);
    let Some(origin) =
        known.find(|origin| (origin.publisher.as_str(), origin.name.as_str()) == wanted)
    else {
        return Ok(None);
    };
    let head: Head = serde_json::from_str(&origin.head).map_err(|_| unreadable())?;
    let digests: Vec<String> = head.units.iter().map(|unit| unit.digest.clone()).collect();
    let values: BTreeMap<String, String> = release_manifests::values(tx, t, &digests)
        .await?
        .into_iter()
        .collect();
    let units = head
        .units
        .iter()
        .map(|unit| {
            let text = values.get(&unit.digest).ok_or_else(unreadable)?;
            let value = serde_json::from_str(text).map_err(|_| unreadable())?;
            Ok((unit.key.clone(), value))
        })
        .collect::<Result<_>>()?;
    Ok(Some(Base {
        origin,
        head,
        units,
    }))
}
