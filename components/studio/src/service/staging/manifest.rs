//! What a live shop consists of, recorded with every release: each unit with its digest, the software that ran and the capabilities its models need, in one unbroken history. `docs/model-digests.md` states the digest rule and the shape.
use super::snapshot::{Tx, snapshot};
use crate::domain::staging_access as access;
use crate::ports::ReleaseHost;
use crate::store::{release_manifests as db, staging_clone as clone};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use veyndo_core::shop_scope::header;
use veyndo_core::store::history_context::context;
use veyndo_core::{Error, RequestContext, Result, StatusCode, bad, hash, uid};
use veyndo_identity::permit;
use veyndo_marketing::domain::inputs::lasting;
use veyndo_orders::store::company::lock as lock_company;
use veyndo_runtime::tenant_scope::{Scope, scoped};

/// The shape of the manifest document; a change of its shape raises it.
pub const FORMAT: u32 = 1;

/// One unit of the shop. `kind` is the part of the key before its first colon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Unit {
    pub key: String,
    pub kind: String,
    pub digest: String,
}

/// The manifest before this one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Parent {
    pub id: String,
    pub digest: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub parent: Option<Parent>,
    /// `version` and source `commit` of the server that recorded the shop.
    pub software: Value,
    /// The `capabilities` and `apps` the models need that the settings sell.
    pub requires: Value,
    /// Every unit of the shop, by key.
    pub units: Vec<Unit>,
}

/// Why a manifest exists.
#[derive(Clone, Copy)]
pub enum Origin {
    /// The live shop as it was found, before a release or on request.
    Live,
    /// The live shop a release left behind.
    Release,
}
/// How a manifest names a release as its reason.
pub(super) const RELEASE: &str = "release";
impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Release => RELEASE,
        }
    }
}

/// The kind a unit key names.
pub fn kind(key: &str) -> &str {
    key.split(':').next().unwrap_or(key)
}

/// The units of a snapshot by key, each with the text its digest is taken of. The records stay for good, so an input
/// says of an address or a text only whether the shop has one.
fn units(
    snapshot: &Value,
    canonical: impl Fn(&Value) -> String,
) -> Result<(Vec<Unit>, Vec<String>)> {
    let read = snapshot
        .as_object()
        .ok_or_else(|| bad("Invalid snapshot"))?;
    let read: BTreeMap<_, _> = read.iter().collect();
    read.into_iter()
        .map(|(key, value)| {
            let text = if kind(key) == "input" {
                canonical(&lasting(value)?)
            } else {
                canonical(value)
            };
            let unit = Unit {
                key: key.clone(),
                kind: kind(key).to_owned(),
                digest: hash(&text),
            };
            Ok((unit, text))
        })
        .collect()
}

/// A manifest in the history of the shop.
pub struct Recorded {
    pub id: String,
    pub digest: String,
    pub position: i64,
    pub units: usize,
    /// Whether this call wrote it; otherwise the newest one already states the same shop.
    pub written: bool,
}

/// Appends a manifest of `snapshot` to the history of the shop. The caller holds the lock of its environments, so the
/// newest manifest stays the newest.
async fn append<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    (id, origin, actor): (&str, Origin, &str),
    snapshot: &Value,
    unless_unchanged: bool,
) -> Result<Recorded> {
    let (units, texts) = units(snapshot, |value| host.canonical(value))?;
    let latest = db::latest(tx, t).await?;
    let count = units.len();
    if unless_unchanged && let Some(latest) = &latest {
        let known = decode(&latest.document)?;
        if known.units == units {
            return Ok(Recorded {
                id: latest.id.clone(),
                digest: latest.digest.clone(),
                position: latest.position,
                units: count,
                written: false,
            });
        }
    }
    let position = latest.as_ref().map_or(1, |latest| latest.position + 1);
    let digests: Vec<String> = units.iter().map(|unit| unit.digest.clone()).collect();
    let manifest = Manifest {
        format: FORMAT,
        parent: latest.map(|latest| Parent {
            id: latest.id,
            digest: latest.digest,
        }),
        software: host.software(),
        requires: host.requirements(tx, t, snapshot).await?,
        units,
    };
    let document = host.canonical(&json!(manifest));
    let digest = hash(&document);
    db::insert_values(tx, t, &digests, &texts).await?;
    let new = db::New {
        id,
        position,
        origin: origin.as_str(),
        digest: &digest,
        document: &document,
        actor,
    };
    db::insert(tx, t, &new).await?;
    Ok(Recorded {
        id: id.to_owned(),
        digest,
        position,
        units: count,
        written: true,
    })
}

/// Records the live shop as it is, unless the newest manifest already states exactly this shop.
pub async fn record_live<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    snapshot: &Value,
    actor: &str,
) -> Result<Recorded> {
    append(host, tx, t, (&uid(), Origin::Live, actor), snapshot, true).await
}

/// Records the shop a release left behind under the id of the release.
pub async fn record_release<H: ReleaseHost>(
    host: &H,
    tx: &mut Tx<'_>,
    t: &str,
    (release, actor): (&str, &str),
    snapshot: &Value,
) -> Result<Recorded> {
    append(
        host,
        tx,
        t,
        (release, Origin::Release, actor),
        snapshot,
        false,
    )
    .await
}

/// `POST /api/releases`: records the live shop on request.
pub async fn record<H: ReleaseHost>(host: &H, h: RequestContext) -> Result<Value> {
    let a = host.core();
    permit(&h, "environments.manage")?;
    let t = super::live(a, &h).await?;
    let mut tx = a.db.begin().await?;
    context(&mut tx, &h, "staging.record").await?;
    // The same order in which a release takes these locks.
    host.settings_guards().lock(&mut tx, &t).await?;
    lock_company(&mut tx, &t).await?;
    clone::lock_environments(&mut tx, &t).await?;
    let current = snapshot(host, &mut tx, &t).await?;
    let actor = header(&h, "x-rac-user").unwrap_or("unknown");
    let recorded = record_live(host, &mut tx, &t, &current, actor).await?;
    tx.commit().await?;
    Ok(json!({
        "id": recorded.id,
        "digest": recorded.digest,
        "position": recorded.position,
        "units": recorded.units,
        "written": recorded.written,
    }))
}

pub(super) fn decode(document: &str) -> Result<Manifest> {
    serde_json::from_str(document).map_err(|_| {
        Error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "A release manifest cannot be read".into(),
        )
    })
}

/// How a unit differs from the manifest before.
fn change(before: Option<&BTreeMap<String, Unit>>, unit: &Unit) -> Option<&'static str> {
    match before?.get(&unit.key) {
        None => Some("added"),
        Some(old) if old.digest != unit.digest => Some("changed"),
        Some(_) => None,
    }
}

/// `GET /api/releases/{id}`: what the live shop consisted of after a release or when it was recorded. It lists every
/// unit the caller may read, and states the content of those that changed since the manifest before.
pub async fn contents(
    axum::extract::State(a): axum::extract::State<veyndo_core::State>,
    h: RequestContext,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<axum::Json<Value>> {
    let t = super::live(&a, &h).await?;
    let mut tx = a.db.begin().await?;
    let missing = || {
        Error(
            StatusCode::NOT_FOUND,
            "No contents are recorded for this release".into(),
        )
    };
    let stored = db::manifest(&mut tx, &t, &id).await?.ok_or_else(missing)?;
    let manifest = decode(&stored.document)?;
    let before = match &manifest.parent {
        Some(parent) => db::manifest(&mut tx, &t, &parent.id).await?,
        None => None,
    };
    let before: Option<BTreeMap<String, Unit>> = before
        .map(|stored| decode(&stored.document))
        .transpose()?
        .map(|m| m.units.into_iter().map(|u| (u.key.clone(), u)).collect());
    let changed: BTreeMap<&str, &'static str> = manifest
        .units
        .iter()
        .filter_map(|unit| Some((unit.key.as_str(), change(before.as_ref(), unit)?)))
        .collect();
    // The packages decide who may read a record of theirs; the settings name the language of names.
    let wanted: Vec<String> = manifest
        .units
        .iter()
        .filter(|unit| {
            unit.kind == "app" || unit.key == "settings" || changed.contains_key(unit.key.as_str())
        })
        .map(|unit| unit.digest.clone())
        .collect();
    let mut values = BTreeMap::new();
    for (digest, text) in db::values(&mut tx, &t, &wanted).await? {
        let value: Value = serde_json::from_str(&text).map_err(|_| bad("Invalid unit"))?;
        values.insert(digest, value);
    }
    let taken_back = super::take_back::taken(&mut tx, &t, &id).await?;
    tx.commit().await?;
    let taken_back = match &taken_back {
        Some(by) => Some(super::take_back::taken_by(&a, &t, by).await?),
        None => None,
    };
    // The register of releases is a system table; this shop's manifest above names the row.
    let release = scoped(Scope::System, async {
        let mut tx = a.db.begin().await?;
        let row = db::release(&mut tx, &t, &id).await?;
        tx.commit().await?;
        Ok::<_, Error>(row)
    })
    .await?;
    let known: Map<String, Value> = manifest
        .units
        .iter()
        .filter_map(|unit| Some((unit.key.clone(), values.get(&unit.digest)?.clone())))
        .collect();
    let known = Value::Object(known);
    let mut listed = Vec::with_capacity(manifest.units.len());
    for unit in &manifest.units {
        if !access::can_read_unit(&h, &unit.key, &known)? {
            continue;
        }
        let change = changed.get(unit.key.as_str());
        let value = change.and_then(|_| known.get(&unit.key));
        listed.push(json!({"key":unit.key,"kind":unit.kind,"digest":unit.digest,"change":change,"value":value}));
    }
    let present: BTreeSet<&str> = manifest.units.iter().map(|u| u.key.as_str()).collect();
    let removed: Vec<_> = before
        .iter()
        .flat_map(BTreeMap::values)
        .filter(|unit| !present.contains(unit.key.as_str()) && access::can_read(&h, &unit.key))
        .map(|unit| json!({"key":unit.key,"kind":unit.kind}))
        .collect();
    let (environment, selections) = release.unzip();
    Ok(axum::Json(json!({
        "id": stored.id,
        "position": stored.position,
        "origin": stored.origin,
        "createdAt": stored.created_at,
        "environment": environment,
        "selections": selections,
        "actor": stored.actor,
        "takesBack": super::take_back::taken_link(&stored.id),
        "takenBack": taken_back,
        "digest": stored.digest,
        "format": manifest.format,
        "parent": manifest.parent,
        "software": manifest.software,
        "requires": manifest.requires,
        "mainLocale": known.get("settings").and_then(|settings| settings.get("mainLocale")),
        "units": listed,
        "removed": removed,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_names_every_unit_by_key_with_the_digest_of_its_content() {
        let shop = json!({"settings":{"a":"é","b":1},"model:plan@1.0.0":{"id":"plan"}});
        let (units, texts) = units(&shop, Value::to_string).unwrap();
        assert_eq!(
            units
                .iter()
                .map(|u| (&*u.key, &*u.kind))
                .collect::<Vec<_>>(),
            [("model:plan@1.0.0", "model"), ("settings", "settings")]
        );
        assert_eq!(texts[1], r#"{"a":"é","b":1}"#);
        assert_eq!(units[1].digest, hash(&texts[1]));
    }

    #[test]
    fn a_unit_is_compared_with_the_manifest_before() {
        let unit = |key: &str, digest: &str| Unit {
            key: key.into(),
            kind: kind(key).into(),
            digest: digest.into(),
        };
        let before = BTreeMap::from([("flow:a".to_owned(), unit("flow:a", "1"))]);
        assert_eq!(change(None, &unit("flow:a", "1")), None);
        assert_eq!(change(Some(&before), &unit("flow:a", "1")), None);
        assert_eq!(change(Some(&before), &unit("flow:a", "2")), Some("changed"));
        assert_eq!(change(Some(&before), &unit("flow:b", "1")), Some("added"));
    }

    #[test]
    fn a_manifest_of_another_shape_is_refused() {
        let manifest = json!({"format":1,"parent":null,"software":{},"requires":{},"units":[]});
        assert!(decode(&manifest.to_string()).is_ok());
        let mut other = manifest;
        other["note"] = json!("x");
        assert!(decode(&other.to_string()).is_err());
    }
}
