//! Validate the compiled module catalog against the canonical operation registry before host startup.
mod installed;
mod plan;
mod runtime;
pub(crate) use runtime::{
    event_available, module_available, module_for_shop, operation_available, prepare,
    project_access, project_surface, require,
};
mod schema;

pub(crate) use installed::inspect;
pub(crate) use schema::{input_schema, output_schema};
pub(crate) const RESOLVE: &str = "merchant.project.resolve";

use crate::capabilities;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

type Catalog = BTreeMap<String, Module>;
type Check<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Binding {
    Required,
    Optional,
    Projection,
    Host,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OperationRef {
    has_output: bool,
    requires_approval: bool,
    schema_hash: String,
    permissions: Vec<String>,
    requires: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Module {
    id: String,
    version: String,
    bindings: BTreeMap<String, Binding>,
    operations: BTreeMap<String, OperationRef>,
    ports: Vec<String>,
    routes: Vec<String>,
    events: Vec<String>,
    migrations: Vec<String>,
    surfaces: Vec<String>,
    studio: Vec<String>,
    tables: Vec<String>,
    tests: Vec<String>,
    contract_hash: String,
    source_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    package: Option<installed::PackageRef>,
}

fn visit<'a>(
    modules: &'a Catalog,
    name: &'a str,
    visiting: &mut BTreeSet<&'a str>,
    ordered: &mut Vec<&'a str>,
) -> Check<()> {
    if ordered.contains(&name) {
        return Ok(());
    }
    if !visiting.insert(name) {
        return Err(format!("required module cycle through {name}"));
    }
    let module = modules
        .get(name)
        .ok_or_else(|| format!("unknown module {name}"))?;
    for (provider, binding) in &module.bindings {
        if *binding == Binding::Required {
            visit(modules, provider, visiting, ordered)?;
        }
    }
    visiting.remove(name);
    ordered.push(name);
    Ok(())
}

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
    Ok(())
}

static COMPILED: LazyLock<Catalog> = LazyLock::new(|| {
    let catalog: Catalog =
        serde_json::from_str(include_str!("project/catalog.json")).expect("invalid module catalog");
    validate(&catalog).expect("compiled module contracts disagree with the host");
    catalog
});

pub(crate) fn compiled() {
    LazyLock::force(&COMPILED);
}

/// Metadata only. Does not open a database, install a module or authorize any action.
pub(crate) fn command() -> bool {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some(mode @ ("--project-plan" | "--project-lock" | "--project-check")) => {
            plan::run(&COMPILED, mode, args.collect())
        }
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
