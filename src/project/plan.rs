//! Offline resolution of native project profiles. Planning never installs providers or grants access.
use super::{Binding, Catalog, Check, OperationRef, visit};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectSpec {
    format: u8,
    capabilities: Vec<Requirement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement {
    id: String,
    version: String,
    provider: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Provider<'a> {
    capability: &'a str,
    version: &'a str,
    contract_hash: &'a str,
    bound: BTreeMap<&'a str, Binding>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectLock<'a> {
    format: u8,
    source: &'static str,
    order: Vec<&'a str>,
    providers: BTreeMap<&'a str, Provider<'a>>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Contributions<'a> {
    modules: BTreeSet<&'a str>,
    migration_files: BTreeSet<String>,
    tables: BTreeSet<&'a str>,
    operations: BTreeSet<&'a str>,
    permission_requirements: BTreeSet<&'a str>,
    routes: BTreeSet<&'a str>,
    studio: BTreeSet<&'a str>,
    surfaces: BTreeSet<String>,
    event_contracts: BTreeSet<&'a str>,
}

impl<'a> Contributions<'a> {
    fn difference(&self, before: &Self) -> Self {
        Self {
            modules: &self.modules - &before.modules,
            migration_files: &self.migration_files - &before.migration_files,
            tables: &self.tables - &before.tables,
            operations: &self.operations - &before.operations,
            permission_requirements: &self.permission_requirements
                - &before.permission_requirements,
            routes: &self.routes - &before.routes,
            studio: &self.studio - &before.studio,
            surfaces: &self.surfaces - &before.surfaces,
            event_contracts: &self.event_contracts - &before.event_contracts,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview<'a> {
    mode: &'static str,
    lock: ProjectLock<'a>,
    lock_sha256: String,
    added: Contributions<'a>,
    removed: Contributions<'a>,
    missing_prerequisites: BTreeMap<&'a str, Vec<&'a str>>,
    missing_output_schemas: BTreeSet<&'a str>,
}

fn resolve<'a>(catalog: &'a Catalog, spec: ProjectSpec) -> Check<ProjectLock<'a>> {
    if spec.format != 1 || spec.capabilities.is_empty() {
        return Err("expected format 1 with at least one capability".into());
    }
    let mut requested = BTreeSet::new();
    for req in spec.capabilities {
        let (name, module) = catalog
            .iter()
            .find(|(_, m)| m.id == req.id)
            .ok_or_else(|| format!("unknown capability {}", req.id))?;
        if !requested.insert(name.as_str()) {
            return Err(format!("duplicate capability {}", req.id));
        }
        if let Some(provider) = req.provider
            && provider != *name
        {
            return Err(format!(
                "{}: unavailable provider {provider}, expected {name}",
                req.id
            ));
        }
        let range = VersionReq::parse(&req.version)
            .map_err(|e| format!("{}: invalid requirement {} ({e})", req.id, req.version))?;
        let version = Version::parse(&module.version).map_err(|e| e.to_string())?;
        if !range.matches(&version) {
            return Err(format!(
                "{}: {} does not satisfy {}",
                req.id, version, req.version
            ));
        }
    }
    let mut order = Vec::new();
    for name in requested {
        visit(catalog, name, &mut BTreeSet::new(), &mut order)?;
    }
    let mut providers = BTreeMap::new();
    for &name in &order {
        let module = &catalog[name];
        let bound = module
            .bindings
            .iter()
            .filter(|(provider, _)| order.contains(&provider.as_str()))
            .map(|(provider, kind)| (provider.as_str(), *kind))
            .collect();
        providers.insert(
            name,
            Provider {
                capability: &module.id,
                version: &module.version,
                contract_hash: &module.contract_hash,
                bound,
            },
        );
    }
    Ok(ProjectLock {
        format: 1,
        source: "compiled-native-catalog",
        order,
        providers,
    })
}

type Missing<'a> = BTreeMap<&'a str, Vec<&'a str>>;

/// A missing prerequisite can invalidate further operations in another component.
fn prerequisites<'a>(ops: &BTreeMap<&'a str, &'a OperationRef>) -> Missing<'a> {
    let mut missing = BTreeMap::new();
    loop {
        let count = missing.len();
        for (&name, op) in ops {
            let unavailable: Vec<_> = op
                .requires
                .iter()
                .map(String::as_str)
                .filter(|dep| !ops.contains_key(dep) || missing.contains_key(dep))
                .collect();
            if !unavailable.is_empty() {
                missing.insert(name, unavailable);
            }
        }
        if missing.len() == count {
            return missing;
        }
    }
}

fn describe<'a>(
    catalog: &'a Catalog,
    lock: &ProjectLock<'a>,
) -> (Contributions<'a>, Missing<'a>, BTreeSet<&'a str>) {
    let mut view = Contributions::default();
    let mut operations = BTreeMap::new();
    for &name in &lock.order {
        let m = &catalog[name];
        view.modules.insert(name);
        view.migration_files.extend(m.migrations.iter().cloned());
        view.tables.extend(m.tables.iter().map(String::as_str));
        view.routes.extend(m.routes.iter().map(String::as_str));
        view.studio.extend(m.studio.iter().map(String::as_str));
        view.surfaces
            .extend(m.surfaces.iter().map(|s| format!("{name}/{s}")));
        view.event_contracts
            .extend(m.events.iter().map(String::as_str));
        operations.extend(m.operations.iter().map(|(k, v)| (k.as_str(), v)));
    }
    let missing = prerequisites(&operations);
    let mut untyped = BTreeSet::new();
    for (name, op) in operations {
        if !missing.contains_key(name) {
            view.operations.insert(name);
            view.permission_requirements
                .extend(op.permissions.iter().map(String::as_str));
            if !op.has_output {
                untyped.insert(name);
            }
        }
    }
    (view, missing, untyped)
}

fn preview(
    catalog: &Catalog,
    desired: ProjectSpec,
    prior: Option<ProjectSpec>,
) -> Check<Preview<'_>> {
    let lock = resolve(catalog, desired)?;
    let bytes = serde_json::to_vec(&lock).map_err(|e| e.to_string())?;
    let (after, missing_prerequisites, missing_output_schemas) = describe(catalog, &lock);
    let before = match prior {
        Some(spec) => describe(catalog, &resolve(catalog, spec)?).0,
        None => Contributions::default(),
    };
    Ok(Preview {
        mode: "native-preview-only",
        lock,
        lock_sha256: format!("{:x}", Sha256::digest(bytes)),
        added: after.difference(&before),
        removed: before.difference(&after),
        missing_prerequisites,
        missing_output_schemas,
    })
}

pub(super) fn run(catalog: &Catalog, files: Vec<String>) -> Check<String> {
    if !(1..=2).contains(&files.len()) {
        return Err("usage: veyndo --project-plan desired.json [previous.json]".into());
    }
    let read = |file: &String| -> Check<ProjectSpec> {
        let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        serde_json::from_slice(&data).map_err(|e| format!("{file}: {e}"))
    };
    let result = preview(
        catalog,
        read(&files[0])?,
        files.get(1).map(read).transpose()?,
    )?;
    serde_json::to_string_pretty(&result).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{ProjectSpec, Requirement, preview, resolve};
    use crate::project::{Binding, COMPILED};

    fn spec(ids: &[&str]) -> ProjectSpec {
        ProjectSpec {
            format: 1,
            capabilities: ids
                .iter()
                .map(|id| Requirement {
                    id: id.to_string(),
                    version: "^1".into(),
                    provider: None,
                })
                .collect(),
        }
    }

    #[test]
    fn equivalent_projects_are_identical_and_required_providers_come_first() {
        let ids = ["checkout.purchase", "customers.accounts"];
        let left = preview(&COMPILED, spec(&ids), None).unwrap();
        let right = preview(&COMPILED, spec(&[ids[1], ids[0]]), None).unwrap();
        assert_eq!(
            serde_json::to_vec(&left).unwrap(),
            serde_json::to_vec(&right).unwrap()
        );
        for (i, name) in left.lock.order.iter().enumerate() {
            for (provider, binding) in &COMPILED[*name].bindings {
                if *binding == Binding::Required {
                    assert!(left.lock.order[..i].contains(&provider.as_str()));
                }
            }
        }
        assert!(!left.lock.providers.contains_key("payments"));
        assert!(!left.lock.providers.contains_key("inventory"));
        assert!(
            left.lock.providers["checkout"]
                .bound
                .contains_key("customers")
        );
        assert!(left.added.operations.contains("checkout.complete"));
        assert!(
            left.added
                .migration_files
                .contains("components/checkout/migrations/0001-baseline.sql")
        );
        assert!(left.missing_output_schemas.contains("checkout.complete"));
    }

    #[test]
    fn selected_contracts_only_affect_their_own_lock_and_removals_recompute_contributions() {
        let ids = ["checkout.purchase", "customers.accounts"];
        let hash =
            |catalog: &super::Catalog| preview(catalog, spec(&ids), None).unwrap().lock_sha256;
        let mut catalog = COMPILED.clone();
        let before = hash(&catalog);
        catalog.get_mut("payments").unwrap().contract_hash = "changed".into();
        assert_eq!(hash(&catalog), before);
        catalog.get_mut("checkout").unwrap().contract_hash = "changed".into();
        assert_ne!(hash(&catalog), before);
        let removed = preview(&COMPILED, spec(&ids[1..]), Some(spec(&ids))).unwrap();
        assert!(removed.removed.operations.contains("account.reorder"));
        assert!(!removed.removed.operations.contains("account.orders"));
        assert!(removed.removed.tables.contains("carts"));
        assert!(!removed.removed.modules.contains("customers"));
        assert_eq!(
            removed.missing_prerequisites["account.reorder"],
            ["cart.create"]
        );
        let restored = preview(&COMPILED, spec(&ids), Some(spec(&ids[1..]))).unwrap();
        assert!(restored.added.operations.contains("account.reorder"));
        assert!(restored.removed.modules.is_empty());
    }

    #[test]
    fn missing_prerequisites_propagate_across_multiple_steps() {
        let mut catalog = COMPILED.clone();
        let ops = &mut catalog.get_mut("customers").unwrap().operations;
        ops.get_mut("account.orders").unwrap().requires = vec!["merchant.order".into()];
        let plan = preview(&catalog, spec(&["customers.accounts"]), None).unwrap();
        assert!(plan.missing_prerequisites["account.reorder"].contains(&"account.orders"));
        assert!(!plan.added.operations.contains("account.orders"));
    }

    #[test]
    fn invalid_formats_providers_versions_and_ambiguous_requests_fail_closed() {
        let id = "checkout.purchase";
        let invalid = |s| assert!(resolve(&COMPILED, s).is_err());
        invalid(spec(&[]));
        invalid(spec(&["unknown.module"]));
        invalid(spec(&[id, id]));
        for version in [">=2", "latest"] {
            let mut s = spec(&[id]);
            s.capabilities[0].version = version.into();
            invalid(s);
        }
        let mut s = spec(&[id]);
        s.capabilities[0].provider = Some("payments".into());
        invalid(s);
        let mut s = spec(&[id]);
        s.format = 2;
        invalid(s);
        assert!(
            serde_json::from_str::<ProjectSpec>(r#"{"format":1,"capabilities":[],"install":true}"#)
                .is_err()
        );
    }
}
