//! The business models a shop published, read back with the parts they were published with. Every reader of stored models goes through here, so a part released later changes none of them.
use super::order_store::StoredModelDefinition;
use super::{Result, bad};
use semver::{Version, VersionReq};
use std::collections::BTreeSet;
use veyndo_host::composition::{ModelDefinition, ModelEntry, ModelRegistry};

/// The exact version a stored entry means. A row of an earlier release can hold a range: it names the
/// part published together with the model, otherwise the latest one that existed then.
fn part_version(
    rows: &[StoredModelDefinition],
    owner: &StoredModelDefinition,
    part: &str,
    range: &str,
) -> Option<Version> {
    let range = VersionReq::parse(range).ok()?;
    rows.iter()
        .filter(|row| row.model_id == part)
        .filter_map(|row| Some((row.published_at, Version::parse(&row.version).ok()?)))
        .filter(|(_, version)| range.matches(version))
        .max_by_key(|(at, version)| {
            let (together, before) = (*at == owner.published_at, *at <= owner.published_at);
            (together, before, version.clone())
        })
        .map(|(_, version)| version)
}

/// The definitions of the shop, each nested model in one exact version.
pub(super) fn published_definitions(
    rows: &[StoredModelDefinition],
) -> Result<Vec<ModelDefinition>> {
    rows.iter()
        .map(|row| {
            let mut def: ModelDefinition =
                serde_json::from_value(row.definition.clone()).map_err(|e| bad(e.to_string()))?;
            for entry in &mut def.entries {
                if let ModelEntry::SubModel {
                    model_id, version, ..
                } = entry
                    && let Some(exact) = part_version(rows, row, model_id, version)
                {
                    *version = format!("={exact}");
                }
            }
            Ok(def)
        })
        .collect()
}

pub(super) fn registry_of<'a>(
    definitions: impl IntoIterator<Item = &'a ModelDefinition>,
) -> Result<ModelRegistry> {
    let mut registry = ModelRegistry::default();
    for def in definitions {
        registry.register(def.clone()).map_err(bad)?;
    }
    Ok(registry)
}

/// Whether the version belongs to a built-in model. It counts as published in every shop.
pub(super) fn is_built_in(id: &str, version: &str) -> bool {
    super::load_builtin_profile(id).is_ok_and(|built_in| built_in.version == version)
}

/// Splits off what no other shop can import: a definition an earlier release stored under the version
/// of a built-in model, and everything that contains it. Returns the rest and the names left out.
pub(super) fn portable(
    mut definitions: Vec<ModelDefinition>,
) -> (Vec<ModelDefinition>, BTreeSet<String>) {
    let mut omitted = BTreeSet::new();
    loop {
        let known = omitted.len();
        definitions.retain(|def| {
            let stays = is_built_in(&def.id, &def.version)
                || def.entries.iter().any(|entry| {
                    matches!(entry, ModelEntry::SubModel { model_id, version, .. }
                        if omitted.contains(&format!("{model_id}@{}", version.trim_start_matches('='))))
                });
            if stays {
                omitted.insert(format!("{}@{}", def.id, def.version));
            }
            !stays
        });
        if omitted.len() == known {
            return (definitions, omitted);
        }
    }
}

#[cfg(test)]
#[path = "published_tests.rs"]
mod tests;
