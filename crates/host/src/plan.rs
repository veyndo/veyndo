//! Offline resolution of native project profiles. Planning never installs providers or grants access.
use super::{Binding, Catalog, Check, OperationRef, PackageRef};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSpec {
    pub format: u8,
    pub capabilities: Vec<Requirement>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<Installation>,
    pub id: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Installation {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, String>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provider {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<Installation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<crate::tasks::TaskSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub migration_digests: BTreeMap<String, String>,
    pub capability: String,
    pub version: String,
    pub contract_hash: String,
    pub source_hash: String,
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

/// Never resolve an ambiguous contract by the iteration order of the catalog.
pub(crate) fn choose<'a>(
    catalog: &'a Catalog,
    id: &str,
    version: &str,
    provider: Option<&str>,
) -> Check<&'a str> {
    let range = VersionReq::parse(version)
        .map_err(|e| format!("{id}: invalid requirement {version} ({e})"))?;
    let mut candidates = Vec::new();
    let mut known = false;
    for (name, module) in catalog.iter().filter(|(_, module)| module.id == id) {
        known = true;
        if provider.is_none_or(|selected| selected == name)
            && range.matches(&Version::parse(&module.version).map_err(|e| e.to_string())?)
        {
            candidates.push(name.as_str());
        }
    }
    match candidates.as_slice() {
        [name] => Ok(*name),
        [] if !known => Err(format!("unknown capability {id}")),
        [] => Err(format!(
            "{id}: unavailable provider {} or version does not satisfy {version}",
            provider.unwrap_or("*")
        )),
        _ => Err(format!(
            "{id}: ambiguous providers {}. Select one explicitly",
            candidates.join(", ")
        )),
    }
}

struct Node<'a> {
    owner: &'a str,
    instance: Option<Installation>,
    bound: BTreeMap<String, Binding>,
}

fn roots<'a>(catalog: &'a Catalog, spec: ProjectSpec) -> Check<BTreeMap<String, Node<'a>>> {
    if spec.format != 1 || spec.capabilities.len() > 64 {
        return Err("expected format 1 with at most 64 capabilities".into());
    }
    let mut requested = BTreeMap::new();
    let mut defaults = BTreeSet::new();
    for req in spec.capabilities {
        let owner = choose(catalog, &req.id, &req.version, req.provider.as_deref())?;
        let key = if let Some(instance) = &req.instance {
            if !crate::registry::identifier(&instance.name)
                || catalog.contains_key(&instance.name)
                || catalog[owner].release.is_none()
            {
                return Err(format!(
                    "{}: invalid or unsupported instance {}",
                    req.id, instance.name
                ));
            }
            instance.name.clone()
        } else {
            if !defaults.insert(req.id.clone()) {
                return Err(format!("duplicate capability {}", req.id));
            }
            owner.to_owned()
        };
        let node = Node {
            owner,
            instance: req.instance,
            bound: BTreeMap::new(),
        };
        if requested.insert(key.clone(), node).is_some() {
            return Err(format!("duplicate instance {key}"));
        }
    }
    Ok(requested)
}

fn connect<'a>(
    catalog: &'a Catalog,
    nodes: &BTreeMap<String, Node<'a>>,
    key: &str,
) -> Check<BTreeMap<String, Binding>> {
    let node = &nodes[key];
    let module = &catalog[node.owner];
    let Some(release) = &module.release else {
        return Ok(module
            .bindings
            .iter()
            .filter(|(_, kind)| **kind == Binding::Required)
            .map(|(name, kind)| (name.clone(), *kind))
            .collect());
    };
    release.validate()?;
    let cap = &release.capability;
    let unit = node.instance.as_ref().and_then(|i| i.unit.as_ref());
    if release.provider != node.owner
        || release.artifact_digest != module.source_hash
        || cap.id != module.id
        || cap.version != module.version
        || module.contract_hash != release.contract_digest()
        || module.operations.len() != 1
        || !module.bindings.is_empty()
        || module.package.is_some()
        || !module.migrations.is_empty()
        || !module.tables.is_empty()
        || !module.routes.is_empty()
        || !module.studio.is_empty()
        || !module.events.is_empty()
        || !module.surfaces.is_empty()
        || module.ring != crate::module::CompositionRing::Primitives
        || module.ports.iter().ne(cap.consumes.keys())
        || module.operations.get(&cap.id).is_none_or(|op| {
            op.schema_hash != cap.schema_hash()
                || !op.has_output
                || op.requires_approval
                || !op.permissions.is_empty()
                || !op.requires.is_empty()
        })
    {
        return Err(format!("{key}: manifest digest mismatch"));
    }
    if unit.map_or(!cap.units.is_empty(), |u| !cap.units.contains(u)) {
        return Err(format!("{key}: missing or unsupported unit"));
    }
    if let Some(instance) = &node.instance
        && let Some(port) = instance
            .bindings
            .keys()
            .find(|port| !cap.consumes.contains_key(*port))
    {
        return Err(format!("{key} -> {port}: undeclared port"));
    }
    let mut bound = BTreeMap::new();
    for (port, requirement) in &cap.consumes {
        let explicit = node.instance.as_ref().and_then(|i| i.bindings.get(port));
        let target = match explicit {
            Some(target) if nodes.contains_key(target) => target.clone(),
            Some(target) => return Err(format!("{key} -> {port}: unknown instance {target}")),
            None if requirement.optional => continue,
            None => {
                let candidates = nodes
                    .iter()
                    .filter(|(_, n)| catalog[n.owner].id == *port)
                    .map(|(k, _)| k)
                    .collect::<Vec<_>>();
                match candidates.as_slice() {
                    [target] => (*target).clone(),
                    [] => choose(catalog, port, &requirement.version, None)
                        .map_err(|e| format!("{key} -> {port}: {e}"))?
                        .to_owned(),
                    _ => return Err(format!("{key} -> {port}: ambiguous instances")),
                }
            }
        };
        let owner = nodes.get(&target).map_or(target.as_str(), |n| n.owner);
        let provider = &catalog[owner];
        if provider.release.is_none()
            || provider.id != *port
            || !VersionReq::parse(&requirement.version)
                .unwrap()
                .matches(&Version::parse(&provider.version).map_err(|e| e.to_string())?)
            || provider
                .operations
                .get(port)
                .is_none_or(|op| op.schema_hash != requirement.schema_hash)
        {
            return Err(format!(
                "{key} -> {port} -> {target}: incompatible capability, version or schema"
            ));
        }
        bound.insert(
            target,
            if requirement.optional {
                Binding::Optional
            } else {
                Binding::Required
            },
        );
    }
    Ok(bound)
}

fn traverse<'a>(
    catalog: &'a Catalog,
    nodes: &mut BTreeMap<String, Node<'a>>,
    key: &str,
    visiting: &mut BTreeSet<String>,
    order: &mut Vec<String>,
) -> Check<()> {
    if order.iter().any(|k| k == key) {
        return Ok(());
    }
    if !visiting.insert(key.to_owned()) {
        return Err(format!("required module cycle through {key}"));
    }
    if !nodes.contains_key(key) {
        let (owner, _) = catalog
            .get_key_value(key)
            .ok_or_else(|| format!("unknown module {key}"))?;
        nodes.insert(
            key.to_owned(),
            Node {
                owner,
                instance: None,
                bound: BTreeMap::new(),
            },
        );
    }
    let bound = connect(catalog, nodes, key)?;
    for dep in bound.keys() {
        if catalog[nodes[key].owner].release.is_none()
            && let Some(provider) = catalog.get(dep)
            && provider.ring > catalog[nodes[key].owner].ring
        {
            return Err(format!("{key}: higher-ring dependency {dep}"));
        }
        traverse(catalog, nodes, dep, visiting, order).map_err(|e| format!("{key} -> {e}"))?;
    }
    nodes.get_mut(key).unwrap().bound = bound;
    visiting.remove(key);
    order.push(key.to_owned());
    Ok(())
}

pub fn operation(id: &str, instance: Option<&Installation>) -> String {
    instance.map_or_else(|| id.to_owned(), |i| format!("{}.{id}", i.name))
}

fn resolve_with_diagnostics(catalog: &Catalog, spec: ProjectSpec) -> Check<Resolved<'_>> {
    let mut nodes = roots(catalog, spec)?;
    let roots = nodes.keys().cloned().collect::<Vec<_>>();
    let mut order = Vec::new();
    for name in &roots {
        traverse(catalog, &mut nodes, name, &mut BTreeSet::new(), &mut order)?;
    }
    let mut providers = BTreeMap::new();
    let mut operations = BTreeSet::new();
    let mut packages = false;
    for (name, node) in nodes {
        let module = &catalog[node.owner];
        packages |= module.package.is_some();
        if module.package.is_none()
            && (module.migrations.len() != module.migration_digests.len()
                || module.migrations.iter().any(|path| {
                    module
                        .migration_digests
                        .get(path)
                        .is_none_or(|hash| !crate::registry::sha256(hash))
                }))
        {
            return Err(format!("{name}: missing or invalid migration digest"));
        }
        let mut bound = node.bound;
        for (target, kind) in &module.bindings {
            if order.contains(target) {
                bound.insert(target.clone(), *kind);
            }
        }
        for id in module.operations.keys() {
            let op = operation(id, node.instance.as_ref());
            // Never let an instance shadow an unselected native operation in a shared dispatcher.
            if node.instance.is_some() && catalog.values().any(|m| m.operations.contains_key(&op)) {
                return Err(format!("{name}: instance operation shadows {op}"));
            }
            if !operations.insert(op.clone()) {
                return Err(format!("{name}: duplicate operation {op}"));
            }
        }
        let mut tasks = module
            .release
            .as_ref()
            .map(|r| r.capability.tasks.clone())
            .unwrap_or_default();
        for task in &mut tasks {
            task.module = name.clone();
            for action in &mut task.actions {
                action.operation = operation(&action.operation, node.instance.as_ref());
            }
        }
        providers.insert(
            name,
            Provider {
                provider: node.instance.as_ref().map(|_| node.owner.to_owned()),
                instance: node.instance,
                tasks,
                migration_digests: module.migration_digests.clone(),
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
        source: if packages {
            "compiled-native-and-active-packages"
        } else {
            "compiled-native-catalog"
        }
        .into(),
        order,
        roots,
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
        let provider = &lock.providers[name];
        let owner = provider.provider_name(name);
        let m = &catalog[owner];
        view.modules.insert(owner.to_owned());
        if provider.instance.is_some() {
            view.operations
                .insert(operation(&m.id, provider.instance.as_ref()));
            continue;
        }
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
    pub fn provider_name<'a>(&'a self, key: &'a str) -> &'a str {
        self.provider.as_deref().unwrap_or(key)
    }

    pub(crate) fn matches(&self, version: &str, contract_hash: &str, source_hash: &str) -> bool {
        self.version == version
            && self.contract_hash == contract_hash
            && self.source_hash == source_hash
    }
}

fn checksum(lock: &ProjectLock) -> String {
    digest(lock)
}

pub fn digest(lock: &impl Serialize) -> String {
    // Stable with or without serde_json/preserve_order in the embedding application.
    let mut value = serde_json::to_value(lock).expect("serializable project lock");
    value.sort_all_objects();
    format!("{:x}", Sha256::digest(value.to_string().as_bytes()))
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
    pub(crate) fn from_lock(lock: ProjectLock) -> Self {
        Self {
            lock_sha256: checksum(&lock),
            lock,
        }
    }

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
            provider: Some(p.provider_name(root).to_owned()),
            instance: p.instance.clone(),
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
