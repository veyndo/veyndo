//! Validate the compiled module catalog against the canonical operation registry before host startup.
mod installed;
mod web;
use veyndo_host::{Binding, Catalog, Check, Module, OperationRef, plan, visit};
pub(crate) use web::web_root;
mod runtime;
pub(crate) use runtime::{
    event_available, module_available, module_for_shop, operation_available, optional_routers,
    prepare, process_includes, project_access, project_surface, require, route_gate,
};
mod schema;

pub(crate) use installed::{
    Availability, Listed, Package, inspect, packages, packages_in, tenant_catalog,
};
mod native_contracts;
pub(crate) use native_contracts::{
    agreement_verb, declared_contracts, module_of, native_report, shopper_operation,
};
pub(crate) use schema::{input_schema, output_schema};
pub(crate) const RESOLVE: &str = "merchant.project.resolve";

use crate::capabilities;
use semver::Version;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

fn validate(modules: &Catalog) -> Check<()> {
    let mut ids = BTreeSet::new();
    let mut tables = BTreeSet::new();
    let mut routes = BTreeSet::new();
    let mut ordered = Vec::new();
    let mut native: BTreeMap<_, _> = capabilities::OPERATIONS
        .iter()
        .map(|op| (op.name, op))
        .collect();
    for (name, module) in modules {
        if module.package.is_some()
            || ![&module.contract_hash, &module.source_hash]
                .iter()
                .all(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(format!("{name}: invalid native provenance"));
        }
        if module.id.is_empty()
            || !ids.insert(&module.id)
            || Version::parse(&module.version).is_err()
        {
            return Err(format!("{name}: invalid or duplicate module capability"));
        }
        if module
            .bindings
            .keys()
            .any(|key| key == name || !modules.contains_key(key))
        {
            return Err(format!("{name}: invalid provider reference"));
        }
        visit(modules, name, &mut BTreeSet::new(), &mut ordered)?;
        if !module.tables.iter().all(|t| tables.insert(t))
            || !module.routes.iter().all(|r| routes.insert(r))
        {
            return Err(format!("{name}: duplicate table or route owner"));
        }
        for (operation, reference) in &module.operations {
            let entry = native.remove(operation.as_str()).ok_or_else(|| {
                format!("{name}: unknown or multiply owned operation {operation}")
            })?;
            if !entry.matches_contract(
                &reference.permissions,
                &reference.requires,
                reference.has_output,
                reference.requires_approval,
                &reference.schema_hash,
            ) {
                return Err(format!(
                    "{name}: stale permissions, prerequisites or schema of {operation}"
                ));
            }
        }
    }
    if let Some(operation) = native.keys().next() {
        return Err(format!("missing module owner for {operation}"));
    }
    for (name, module) in modules {
        if let Some(capability) = &module.capability
            && !capability
                .transitions
                .iter()
                .map(|step| &step.operation)
                .chain([&capability.primary_operation])
                .all(|operation| module.operations.contains_key(operation))
        {
            return Err(format!("{name}: capability uses a foreign operation"));
        }
    }
    veyndo_host::module::verify_ring_boundaries(modules)?;
    Ok(())
}

// Retain the ownership metadata for disabled events and menus, never their callable operations.
static KNOWN: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("project/catalog.json")).expect("invalid module catalog")
});
static COMPILED: LazyLock<Catalog> = LazyLock::new(|| {
    let mut catalog = KNOWN.clone();
    catalog.retain(|name, _| runtime::built(name));
    // Resolve only the installed providers, preserving the original contract and source
    // hashes. Never discard an unavailable required provider or an unknown reference.
    for module in catalog.values_mut() {
        module.bindings.retain(|provider, kind| {
            *kind == Binding::Required || !KNOWN.contains_key(provider) || runtime::built(provider)
        });
    }
    validate(&catalog).expect("compiled module contracts disagree with the host");
    catalog
});

/// The native modules of this build, before local stateless descriptors join them.
pub(crate) fn compiled_catalog() -> &'static Catalog {
    &COMPILED
}

/// Whether a provider name belongs to a module compiled into this binary.
pub(crate) fn is_native(name: &str) -> bool {
    COMPILED.contains_key(name)
}

pub(crate) fn compiled() {
    LazyLock::force(&COMPILED);
    web_root();
}

// Local descriptors may appear in process and tenant locks, but only server operations can be
// dispatched through the authenticated registry. Both lock readers validate identical sources.
static PROJECT: LazyLock<(Catalog, veyndo_host::local::Registry)> = LazyLock::new(|| {
    let mut catalog = COMPILED.clone();
    let local = veyndo_modules::register(&mut catalog).expect("invalid local modules");
    (catalog, local)
});

pub(crate) fn host_catalog() -> &'static Catalog {
    &PROJECT.0
}

/// Resolve the installation before the database, providers and workers are initialized.
pub(crate) fn start_process() -> bool {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["init", "commerce"] {
        args[1] = "full".into();
    }
    let (catalog, local) = &*PROJECT;
    veyndo_host::process::enter_application(
        catalog,
        local,
        crate::modular_commerce::plan_of_build,
        &args,
        runtime::optional,
        runtime::preflight,
    )
}

/// Metadata only. Does not open a database, install a module or authorize any action.
pub(crate) fn command() -> bool {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("--capability-contracts") if args.next().is_none() => schema::catalog(&COMPILED),
        Some("--capability-contracts") => Err("usage: veyndo --capability-contracts".into()),
        Some("--module-contracts") if args.next().is_none() => {
            Ok(serde_json::to_string(&*COMPILED).expect("module contracts"))
        }
        Some("--module-contracts") => Err("usage: veyndo --module-contracts".into()),
        _ => return false,
    };
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2)
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{Binding, COMPILED, validate};

    #[test]
    fn catalog_matches_native_registry_and_refuses_missing_and_duplicate_owners() {
        let mut modules = COMPILED.clone();
        let cart = modules
            .get_mut("checkout")
            .unwrap()
            .operations
            .remove("cart.create")
            .unwrap();
        assert!(
            validate(&modules)
                .unwrap_err()
                .contains("missing module owner")
        );
        modules
            .get_mut("checkout")
            .unwrap()
            .operations
            .insert("cart.create".into(), cart.clone());
        modules
            .get_mut("catalog")
            .unwrap()
            .operations
            .insert("cart.create".into(), cart);
        assert!(validate(&modules).unwrap_err().contains("multiply owned"));
    }

    #[test]
    fn a_capability_presents_only_operations_of_its_own_module() {
        let mut modules = COMPILED.clone();
        let capability = modules
            .get_mut("checkout")
            .and_then(|m| m.capability.as_mut())
            .unwrap();
        capability.primary_operation = "catalog.search".into();
        assert!(
            validate(&modules)
                .unwrap_err()
                .contains("checkout: capability uses a foreign operation")
        );
    }

    #[test]
    fn changed_permissions_and_prerequisites_are_rejected() {
        for permission in [true, false] {
            let mut modules = COMPILED.clone();
            let op = modules
                .get_mut("checkout")
                .unwrap()
                .operations
                .get_mut("checkout.complete")
                .unwrap();
            if permission {
                op.permissions.push("synthetic.extra".into());
            } else {
                op.requires.clear();
            }
            assert!(
                validate(&modules)
                    .unwrap_err()
                    .contains("stale permissions")
            );
        }
    }

    #[test]
    fn invalid_contracts_are_rejected_before_startup() {
        let broken = |edit: fn(&mut super::Catalog)| {
            let mut modules = COMPILED.clone();
            edit(&mut modules);
            assert!(validate(&modules).is_err());
        };
        broken(|m| {
            m.get_mut("checkout")
                .unwrap()
                .operations
                .get_mut("cart.create")
                .unwrap()
                .schema_hash
                .clear()
        });
        broken(|m| {
            m.get_mut("checkout")
                .unwrap()
                .operations
                .get_mut("cart.create")
                .unwrap()
                .has_output = false
        });
        broken(|m| m.get_mut("checkout").unwrap().id = m["orders"].id.clone());
        broken(|m| m.get_mut("host").unwrap().source_hash.clear());
        broken(|m| {
            m.get_mut("checkout")
                .unwrap()
                .operations
                .get_mut("cart.create")
                .unwrap()
                .requires_approval = true
        });
        broken(|m| m.get_mut("checkout").unwrap().version = "no-version".into());
        broken(|m| m.get_mut("orders").unwrap().tables.push("carts".into()));
        broken(|m| {
            m.get_mut("core")
                .unwrap()
                .bindings
                .insert("checkout".into(), Binding::Required);
        });
        broken(|m| {
            m.get_mut("core")
                .unwrap()
                .bindings
                .insert("absent".into(), Binding::Optional);
        });
    }
}

#[cfg(test)]
mod plan_tests {
    use crate::project::{Binding, COMPILED};
    use veyndo_host::plan::{ProjectSpec, Requirement, preview, resolve};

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
            for (provider, binding) in &COMPILED[name].bindings {
                if *binding == Binding::Required {
                    assert!(left.lock.order[..i].contains(provider));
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
        assert!(left.missing_output_schemas.is_empty());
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
        invalid(spec(&[id; 65]));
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
