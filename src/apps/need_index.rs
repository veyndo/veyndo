//! What one caller may answer a need with: the entries of the shop's system index with their availability, plus the
//! bundled packages the shop could still install. It decides nothing; the verdict rules live in the intelligence component.
use super::capability_contract_bridge::package_report;
use super::system_index::{admitted, plannable, summary};
use crate::auth::allowed;
use crate::capabilities::OPERATIONS;
use crate::foundation::App;
use crate::project::{self, Package};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use veyndo_app_model::manifest::Manifest;
use veyndo_app_platform::domain::{approval, consent, package_contract};
use veyndo_core::document::merge;
use veyndo_core::{RequestContext, Result};
use veyndo_intelligence::domain::verdict::{Availability, Entry, NeedIndex};
use veyndo_intelligence::service::navigation::view_of_module;
use veyndo_studio::domain::proposal::NATIVE;

/// The bytes the directory may take in a planning prompt.
const DIRECTORY: usize = 2800;

/// The names a merchant may call an app by: its name in every language of the package, the English one first because the
/// planning prompt is written in English, and its identifier.
fn names(m: &Manifest) -> Vec<String> {
    let english = |language: &str| language.split('-').next() == Some("en");
    let (first, others): (Vec<_>, Vec<_>) = m.name.iter().partition(|(l, _)| english(l));
    let mut names = Vec::new();
    for name in first
        .into_iter()
        .chain(others)
        .map(|(_, name)| name)
        .chain([&m.id])
    {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    names
}
/// The entry of an app or of one of its operations.
fn app_entry(m: &Manifest, id: String, availability: Availability, h: &RequestContext) -> Entry {
    Entry {
        names: if id.ends_with(&m.id) {
            names(m)
        } else {
            vec![]
        },
        id,
        availability,
        app: Some(m.id.clone()),
        view: view_of_module(h, "apps").map(str::to_owned),
        drafted: false,
    }
}
fn native_entry(id: &str, module: &str, h: &RequestContext) -> Entry {
    Entry {
        id: id.into(),
        availability: Availability::Native,
        app: None,
        view: view_of_module(h, module).map(str::to_owned),
        drafted: NATIVE.contains(&id),
        names: vec![],
    }
}
/// The native modules this caller can work with, and the operations they may run.
fn native(shop: &str, h: &RequestContext) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut modules = BTreeSet::new();
    for operation in OPERATIONS.iter().filter(|o| o.admitted_now(h)) {
        let Some((module, _)) = project::module_of(operation.name) else {
            continue;
        };
        modules.insert(module);
        entries.push(native_entry(operation.name, module, h));
    }
    for (name, module) in project::compiled_catalog() {
        if !project::module_for_shop(shop, name) {
            continue;
        }
        if modules.contains(name.as_str()) || view_of_module(h, name).is_some() {
            entries.push(native_entry(name, name, h));
            entries.extend(
                project::native_report(name, module, true)
                    .contracts
                    .iter()
                    .map(|c| native_entry(&c.id, name, h)),
            );
        }
    }
    entries
}
/// Whether the caller may install or activate this package: the same rights the installation review asks for.
fn installable(h: &RequestContext, m: &Manifest) -> bool {
    allowed(h, "apps.manage") && consent::actor_permissions(h, m).is_ok()
}
/// The entries of a shop for one caller. Apps the caller may neither use nor install are withheld by name.
fn build(shop: &str, packages: &[Package], h: &RequestContext) -> NeedIndex {
    let mut index = NeedIndex {
        readable: allowed(h, "apps.read"),
        entries: native(shop, h),
        withheld: vec![],
    };
    if !index.readable {
        return index;
    }
    for package in packages {
        let m = &package.manifest;
        if !package.active {
            if installable(h, m) {
                let id = format!("app.{}", m.id);
                index
                    .entries
                    .push(app_entry(m, id, Availability::Inactive, h));
            } else {
                index.withheld.push(names(m));
            }
            continue;
        }
        let operations = m
            .actions
            .iter()
            .map(|action| package_contract::tool_name(m, action))
            .filter(|name| admitted(h, packages, name))
            .collect::<Vec<_>>();
        // An app whose every action needs another right is not offered to this caller.
        if operations.is_empty() && !m.actions.is_empty() {
            index.withheld.push(names(m));
            continue;
        }
        let report = [package_report(package, packages)];
        let ids = std::iter::once(format!("app.{}", m.id))
            .chain(operations)
            .chain(
                plannable(&report, |name| admitted(h, packages, name))
                    .into_iter()
                    .map(|(contract, _)| contract.id.clone()),
            )
            .collect::<BTreeSet<_>>();
        index.entries.extend(
            ids.into_iter()
                .map(|id| app_entry(m, id, Availability::Active, h)),
        );
    }
    let bundled = approval::bundled().filter_map(|m| serde_json::from_str::<Manifest>(m).ok());
    for m in bundled.filter(|m| packages.iter().all(|p| p.manifest.id != m.id)) {
        if installable(h, &m) {
            let id = format!("app.{}", m.id);
            index
                .entries
                .push(app_entry(&m, id, Availability::Installable, h));
        } else {
            index.withheld.push(names(&m));
        }
    }
    index
}
/// The directory a planner reads, in search order. A list that does not fit says how much is missing.
fn directory(index: &NeedIndex) -> Value {
    let mut left = DIRECTORY;
    let mut truncated = 0usize;
    let mut list = |availability: Availability| {
        index
            .entries
            .iter()
            .filter(|e| e.availability == availability)
            .filter(|e| match &e.app {
                Some(app) => e.id == format!("app.{app}"),
                None => !e.id.contains('.'),
            })
            .filter_map(|e| {
                let listed = match e.names.first() {
                    Some(name) => json!({"id":e.id,"name":name}),
                    None => json!(e.id),
                };
                match left.checked_sub(listed.to_string().len() + 1) {
                    Some(rest) => {
                        left = rest;
                        Some(listed)
                    }
                    None => {
                        truncated += 1;
                        None
                    }
                }
            })
            .collect::<Vec<_>>()
    };
    let [native, active, inactive, installable] = [
        Availability::Native,
        Availability::Active,
        Availability::Inactive,
        Availability::Installable,
    ]
    .map(&mut list);
    json!({
        "native": native,
        "active": active,
        "inactive": inactive,
        "installable": installable,
        "shared": [],
        "restricted": index.withheld.len(),
        "truncated": (truncated > 0).then_some(truncated),
    })
}
/// The index facts of one planning turn: what matches the request, and everything the need may be answered with.
/// Without the right to read apps nothing is disclosed.
pub(crate) async fn for_planner(
    a: &App,
    shop: &str,
    h: &RequestContext,
    query: &str,
) -> Result<Value> {
    if !allowed(h, "apps.read") {
        return Ok(json!({}));
    }
    let packages = project::packages(a, shop).await?;
    let mut facts = summary(&packages, h, query);
    merge(
        &mut facts,
        json!({"directory": directory(&build(shop, &packages, h))}),
    )?;
    Ok(facts)
}
/// The entries a verdict of this caller is checked against. Packages that cannot be read leave the index unreadable, as
/// in the prompt: native entries still count, and nothing is installed or built on that basis.
pub(crate) async fn for_verdict(a: &App, shop: &str, h: &RequestContext) -> Result<NeedIndex> {
    if !allowed(h, "apps.read") {
        return Ok(build(shop, &[], h));
    }
    Ok(match project::packages(a, shop).await {
        Ok(packages) => build(shop, &packages, h),
        Err(_) => NeedIndex {
            readable: false,
            entries: native(shop, h),
            withheld: vec![],
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caller(rights: &[&str]) -> RequestContext {
        let mut h = RequestContext::default();
        h.insert("x-rac-role", "member".parse().unwrap());
        h.insert(
            "x-rac-permissions",
            json!(rights).to_string().parse().unwrap(),
        );
        h
    }
    fn available(index: &NeedIndex, id: &str) -> Option<Availability> {
        index
            .entries
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.availability)
    }

    #[test]
    fn an_app_is_offered_only_to_a_caller_who_may_install_it() {
        let manager = build("shop", &[], &caller(&["apps.read", "apps.manage"]));
        assert_eq!(
            available(&manager, "app.google_analytics"),
            Some(Availability::Installable)
        );
        let reader = build("shop", &[], &caller(&["apps.read"]));
        assert_eq!(available(&reader, "app.google_analytics"), None);
        assert_eq!(
            reader.withheld.len(),
            approval::bundled().count(),
            "nothing is installable without the right"
        );
        let listed = directory(&reader);
        assert_eq!(listed["restricted"], json!(reader.withheld.len()));
        assert!(!listed.to_string().contains("google_analytics"));
        assert!(
            directory(&manager)["installable"]
                .as_array()
                .unwrap()
                .contains(&json!({"id":"app.engraving","name":"Product personalization"}))
        );
        let hidden = build("shop", &[], &caller(&["catalog.read"]));
        assert!(!hidden.readable && hidden.withheld.is_empty());
        assert!(hidden.entries.iter().all(|e| e.app.is_none()));
    }

    #[test]
    fn the_directory_fits_the_prompt_and_says_what_is_missing() {
        let mut index = build("shop", &[], &caller(&["apps.read", "apps.manage"]));
        let listed = directory(&index);
        assert!(listed["truncated"].is_null(), "{listed}");
        assert_eq!(listed["shared"], json!([]));
        for i in 0..200 {
            index.entries.push(Entry {
                id: format!("app.long_{i}"),
                app: Some(format!("long_{i}")),
                names: vec!["An app with a long name".into()],
                ..index.entries[0].clone()
            });
            index.entries.last_mut().unwrap().availability = Availability::Active;
        }
        let listed = directory(&index);
        assert!(listed.to_string().len() < DIRECTORY + 200);
        assert!(listed["truncated"].as_u64().unwrap() > 0);
    }
}
