//! Offline resolution of native project profiles. Planning never installs providers or grants access.
use super::{Binding, Catalog, Check, OperationRef, PackageRef, visit};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSpec {
    pub format: u8,
    pub capabilities: Vec<Requirement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provider {
    capability: String,
    version: String,
    contract_hash: String,
    source_hash: String,
    pub bound: BTreeMap<String, Binding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    package: Option<PackageRef>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectLock {
    format: u8,
    source: String,
    roots: Vec<String>,
    pub order: Vec<String>,
    pub providers: BTreeMap<String, Provider>,
    pub selected: Contributions,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contributions {
    pub modules: BTreeSet<String>,
    pub migration_files: BTreeSet<String>,
    pub tables: BTreeSet<String>,
    pub operations: BTreeSet<String>,
    permission_requirements: BTreeSet<String>,
    approval_required: BTreeSet<String>,
    routes: BTreeSet<String>,
    studio: BTreeSet<String>,
    surfaces: BTreeSet<String>,
    event_contracts: BTreeSet<String>,
    package_permissions: BTreeSet<String>,
    package_migrations: BTreeSet<String>,
}

impl Contributions {
    fn difference(&self, before: &Self) -> Self {
        Self {
            approval_required: &self.approval_required - &before.approval_required,
            package_permissions: &self.package_permissions - &before.package_permissions,
            package_migrations: &self.package_migrations - &before.package_migrations,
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
pub struct Preview<'a> {
    pub mode: &'static str,
    pub lock: ProjectLock,
    pub lock_sha256: String,
    changed_providers: BTreeSet<String>,
    pub added: Contributions,
    pub removed: Contributions,
    pub missing_prerequisites: BTreeMap<&'a str, Vec<&'a str>>,
    pub missing_output_schemas: BTreeSet<&'a str>,
}

pub fn resolve(catalog: &Catalog, spec: ProjectSpec) -> Check<ProjectLock> {
    Ok(resolve_with_diagnostics(catalog, spec)?.0)
}

type Resolved<'a> = (ProjectLock, Missing<'a>, BTreeSet<&'a str>);

fn resolve_with_diagnostics(catalog: &Catalog, spec: ProjectSpec) -> Check<Resolved<'_>> {
    if spec.format != 1 || spec.capabilities.len() > 64 {
        return Err("expected format 1 with at most 64 capabilities".into());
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
    for &name in &requested {
        visit(catalog, name, &mut BTreeSet::new(), &mut order)?;
    }
    let mut providers = BTreeMap::new();
    for &name in &order {
        let module = &catalog[name];
        let bound = module
            .bindings
            .iter()
            .filter(|(provider, _)| order.contains(&provider.as_str()))
            .map(|(provider, kind)| (provider.clone(), *kind))
            .collect();
        providers.insert(
            name.to_owned(),
            Provider {
                package: module.package.clone(),
                capability: module.id.clone(),
                version: module.version.clone(),
                contract_hash: module.contract_hash.clone(),
                source_hash: module.source_hash.clone(),
                bound,
            },
        );
    }
    let mut lock = ProjectLock {
        format: 1,
        source: if order.iter().any(|name| catalog[*name].package.is_some()) {
            "compiled-native-and-active-packages"
        } else {
            "compiled-native-catalog"
        }
        .into(),
        order: order.into_iter().map(str::to_owned).collect(),
        roots: requested.into_iter().map(str::to_owned).collect(),
        providers,
        selected: Contributions::default(),
    };
    let (selected, missing, untyped) = describe(catalog, &lock);
    lock.selected = selected;
    Ok((lock, missing, untyped))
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
    lock: &ProjectLock,
) -> (Contributions, Missing<'a>, BTreeSet<&'a str>) {
    let mut view = Contributions::default();
    let mut operations = BTreeMap::new();
    for name in &lock.order {
        let m = &catalog[name];
        view.modules.insert(name.clone());
        if let Some(package) = &m.package {
            view.package_permissions
                .extend(package.permissions.iter().map(|p| format!("{name}/{p}")));
            view.package_migrations
                .extend(m.migrations.iter().map(|p| format!("{name}/{p}")));
        } else {
            view.migration_files.extend(m.migrations.iter().cloned());
        }
        view.tables.extend(m.tables.iter().cloned());
        view.routes.extend(m.routes.iter().cloned());
        view.studio.extend(m.studio.iter().cloned());
        view.surfaces
            .extend(m.surfaces.iter().map(|s| format!("{name}/{s}")));
        view.event_contracts.extend(m.events.iter().cloned());
        operations.extend(m.operations.iter().map(|(k, v)| (k.as_str(), v)));
    }
    let missing = prerequisites(&operations);
    let mut untyped = BTreeSet::new();
    for (name, op) in operations {
        if !missing.contains_key(name) {
            view.operations.insert(name.into());
            if op.requires_approval {
                view.approval_required.insert(name.into());
            }
            view.permission_requirements
                .extend(op.permissions.iter().cloned());
            if !op.has_output {
                untyped.insert(name);
            }
        }
    }
    (view, missing, untyped)
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Frozen {
    lock: ProjectLock,
    lock_sha256: String,
}

impl Provider {
    pub(crate) fn matches(&self, version: &str, contract_hash: &str, source_hash: &str) -> bool {
        self.version == version
            && self.contract_hash == contract_hash
            && self.source_hash == source_hash
    }
}

fn checksum(lock: &ProjectLock) -> String {
    digest(lock)
}

/// The one text a value is written as before its digest is taken; `docs/model-digests.md` states the rule.
pub fn canonical(document: &impl Serialize) -> String {
    // Stable with or without serde_json/preserve_order in the embedding application.
    let mut value = serde_json::to_value(document).expect("serializable document");
    value.sort_all_objects();
    value.to_string()
}

pub fn digest(document: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(canonical(document).as_bytes()))
}

/// Resolve a project for later use by this or another embedding binary.
pub fn freeze(catalog: &Catalog, spec: ProjectSpec) -> Check<Frozen> {
    let lock = resolve(catalog, spec)?;
    Ok(Frozen {
        lock_sha256: checksum(&lock),
        lock,
    })
}

impl Frozen {
    fn verify(self) -> Check<ProjectLock> {
        if self.lock.format != 1 || self.lock_sha256 != checksum(&self.lock) {
            return Err("unsupported or altered project lock".into());
        }
        Ok(self.lock)
    }
}

/// A checksum lets an operator detect drift. It cannot grant access or prove who approved this file.
pub fn verified(catalog: &Catalog, frozen: Frozen) -> Check<ProjectLock> {
    let saved = frozen.verify()?;
    let mut capabilities = Vec::new();
    for root in &saved.roots {
        let p = saved
            .providers
            .get(root)
            .ok_or_else(|| format!("unknown lock root {root}"))?;
        capabilities.push(Requirement {
            id: p.capability.clone(),
            version: format!("={}", p.version),
            provider: Some(root.clone()),
        });
    }
    let fresh = resolve(
        catalog,
        ProjectSpec {
            format: 1,
            capabilities,
        },
    )?;
    if checksum(&fresh) != checksum(&saved) {
        return Err("project lock disagrees with providers in this build".into());
    }
    Ok(fresh)
}

pub fn preview(
    catalog: &Catalog,
    desired: ProjectSpec,
    prior: Option<ProjectSpec>,
) -> Check<Preview<'_>> {
    compare(
        catalog,
        desired,
        prior.map(|spec| resolve(catalog, spec)).transpose()?,
    )
}

pub(crate) fn compare(
    catalog: &Catalog,
    desired: ProjectSpec,
    prior: Option<ProjectLock>,
) -> Check<Preview<'_>> {
    let (lock, missing_prerequisites, missing_output_schemas) =
        resolve_with_diagnostics(catalog, desired)?;
    let mut changed_providers = BTreeSet::new();
    let before = if let Some(old) = prior {
        for (name, p) in &old.providers {
            if lock.providers.get(name).is_some_and(|new| new != p) {
                changed_providers.insert(name.clone());
            }
        }
        old.selected
    } else {
        Contributions::default()
    };
    Ok(Preview {
        mode: "native-preview-only",
        lock_sha256: checksum(&lock),
        added: lock.selected.difference(&before),
        removed: before.difference(&lock.selected),
        changed_providers,
        lock,
        missing_prerequisites,
        missing_output_schemas,
    })
}

pub fn run(catalog: &Catalog, mode: &str, files: Vec<String>) -> Check<String> {
    if files.is_empty() || files.len() > if mode == "--project-plan" { 2 } else { 1 } {
        return Err("usage: veyndo --project-plan desired.json [previous.json | previous.lock.json], --project-lock desired.json or --project-check project.lock.json".into());
    }
    let read = |file: &String| std::fs::read(file).map_err(|e| format!("{file}: {e}"));
    let data = read(&files[0])?;
    if mode == "--project-check" {
        let lock = verified(
            catalog,
            serde_json::from_slice(&data).map_err(|e| e.to_string())?,
        )?;
        return Ok(serde_json::json!({"matches":true,"lockSha256":checksum(&lock)}).to_string());
    }
    let desired = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    if mode == "--project-lock" {
        return serde_json::to_string_pretty(&freeze(catalog, desired)?).map_err(|e| e.to_string());
    }
    let prior = files
        .get(1)
        .map(|file| -> Check<ProjectLock> {
            let data = read(file)?;
            if let Ok(saved) = serde_json::from_slice::<Frozen>(&data) {
                return saved.verify();
            }
            resolve(
                catalog,
                serde_json::from_slice(&data).map_err(|e| format!("{file}: {e}"))?,
            )
        })
        .transpose()?;
    serde_json::to_string_pretty(&compare(catalog, desired, prior)?).map_err(|e| e.to_string())
}
