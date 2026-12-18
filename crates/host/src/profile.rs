//! Versioned business-model profile definitions compiled through the same deterministic project planner without hardcoded model names (D01/D02).
use crate::plan::{self, Frozen, Preview, ProjectSpec, Requirement};
use crate::{Catalog, Check};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Declarative, versioned business-model profile composed purely from public capability requirements and parameters.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BusinessModelProfile {
    pub id: String,
    pub version: String,
    pub title: String,
    pub capabilities: Vec<Requirement>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, Value>,
}

const PACKAGED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/profiles.rs"));

impl BusinessModelProfile {
    /// Resolve recipes by declared identity. Never interpret a caller-supplied path.
    pub fn library() -> Check<&'static BTreeMap<String, Self>> {
        static PROFILES: std::sync::LazyLock<Check<BTreeMap<String, BusinessModelProfile>>> =
            std::sync::LazyLock::new(|| {
                let mut profiles = BTreeMap::new();
                for &(name, data) in PACKAGED {
                    let profile: BusinessModelProfile =
                        serde_json::from_str(data).map_err(|e| format!("{name}: {e}"))?;
                    profile.validate()?;
                    if profile.id != name || profiles.insert(name.into(), profile).is_some() {
                        return Err(format!("invalid packaged profile identity {name}"));
                    }
                }
                Ok(profiles)
            });
        PROFILES.as_ref().map_err(Clone::clone)
    }

    pub fn builtin(id: &str) -> Option<Self> {
        Self::library().ok()?.get(id).cloned()
    }
    pub fn physical_goods() -> Self {
        Self::builtin("physical-goods").expect("required standard profile")
    }
    pub fn digital_access() -> Self {
        Self::builtin("digital-access").expect("required standard profile")
    }
    pub fn rental() -> Self {
        Self::builtin("rental").expect("required standard profile")
    }
    pub fn subscription() -> Self {
        Self::builtin("subscription").expect("required standard profile")
    }
    pub fn usage_billing() -> Self {
        Self::builtin("usage-billing").expect("required standard profile")
    }
    pub fn combined_messdienst() -> Self {
        Self::builtin("combined-messdienst").expect("required standard profile")
    }
    /// Extend a live profile with additional capabilities without changing the kernel (D14).
    pub fn extend(&self, extra: &[Requirement], next_version: &str) -> Check<Self> {
        let mut next = self.clone();
        next.version = next_version.into();
        let mut existing: BTreeSet<_> = next.capabilities.iter().map(Self::identity).collect();
        for req in extra {
            if existing.insert(Self::identity(req)) {
                next.capabilities.push(req.clone());
            }
        }
        next.validate()?;
        Ok(next)
    }

    fn identity(req: &Requirement) -> (String, Option<String>) {
        (
            req.id.clone(),
            req.instance.as_ref().map(|i| i.name.clone()),
        )
    }
    /// Validate profile metadata and requirement uniqueness before resolving against a host catalog.
    pub fn validate(&self) -> Check<()> {
        if self.id.is_empty()
            || !self.id.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
            })
        {
            return Err(format!("invalid profile id {}", self.id));
        }
        if Version::parse(&self.version).is_err() {
            return Err(format!("invalid profile semver {}", self.version));
        }
        if self.title.trim().is_empty() {
            return Err("profile title must not be empty".into());
        }
        if self.capabilities.is_empty() {
            return Err("profile must declare at least one capability requirement".into());
        }
        let mut seen = BTreeSet::new();
        for req in &self.capabilities {
            if !seen.insert(Self::identity(req)) {
                return Err(format!("duplicate capability requirement {}", req.id));
            }
        }
        Ok(())
    }

    /// Translate the profile into the standard project specification consumed by `plan::resolve` and `plan::freeze`.
    pub fn to_project_spec(&self) -> Check<ProjectSpec> {
        self.validate()?;
        let mut seen = BTreeSet::new();
        let mut normalized = Vec::new();
        for req in &self.capabilities {
            // Map finer semantic sub-capabilities (like metered tariffs) onto their owning module capability.
            let mapped = match req.id.as_str() {
                "pricing.metering" => "pricing.quote",
                other => other,
            };
            if seen.insert((mapped.to_string(), req.instance.as_ref().map(|i| &i.name))) {
                normalized.push(Requirement {
                    id: mapped.to_string(),
                    version: req.version.clone(),
                    provider: req.provider.clone(),
                    instance: req.instance.clone(),
                });
            }
        }
        Ok(ProjectSpec {
            format: 1,
            capabilities: normalized,
        })
    }

    /// Preview installation or transition from an optional previous profile against the compiled catalog.
    pub fn preview<'a>(&self, catalog: &'a Catalog, previous: Option<&Self>) -> Check<Preview<'a>> {
        let desired = self.to_project_spec()?;
        let prior = match previous {
            Some(p) => Some(plan::resolve(catalog, p.to_project_spec()?)?),
            None => None,
        };
        plan::compare(catalog, desired, prior)
    }

    /// Freeze the profile into a deterministic, checksum-verified project lock.
    pub fn freeze(&self, catalog: &Catalog) -> Check<Frozen> {
        let desired = self.to_project_spec()?;
        plan::freeze(catalog, desired)
    }
}

/// CLI entry point for `--profile-plan PROFILE [PRIOR]` and `--profile-lock PROFILE`.
pub fn run(catalog: &Catalog, mode: &str, files: Vec<String>) -> Check<String> {
    if files.is_empty() || files.len() > if mode == "--profile-plan" { 2 } else { 1 } {
        return Err(
            "usage: veyndo --profile-plan profile.json [previous.json] or --profile-lock profile.json"
                .into(),
        );
    }
    let read_profile = |file: &String| -> Check<BusinessModelProfile> {
        let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        serde_json::from_slice(&data).map_err(|e| format!("{file}: {e}"))
    };
    let desired = read_profile(&files[0])?;
    if mode == "--profile-lock" {
        return serde_json::to_string_pretty(&desired.freeze(catalog)?).map_err(|e| e.to_string());
    }
    let prior = files.get(1).map(read_profile).transpose()?;
    serde_json::to_string_pretty(&desired.preview(catalog, prior.as_ref())?)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Binding, Module};

    #[test]
    fn all_packaged_profiles_are_valid_and_unique() {
        let profiles = BusinessModelProfile::library().unwrap();
        assert!(profiles.len() >= 12);
        for (id, profile) in profiles {
            assert_eq!(id, &profile.id);
            profile.to_project_spec().unwrap();
        }
    }

    fn module(id: &str, required: &[&str]) -> Module {
        Module {
            id: id.into(),
            version: "1.0.0".into(),
            bindings: required
                .iter()
                .map(|r| ((*r).into(), Binding::Required))
                .collect(),
            operations: BTreeMap::new(),
            ports: vec![],
            routes: vec![],
            events: vec![],
            migrations: vec![],
            migration_digests: Default::default(),
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: "a".repeat(64),
            source_hash: "b".repeat(64),
            ring: crate::module::CompositionRing::Primitives,
            package: None,
            release: None,
        }
    }

    fn sample_catalog() -> Catalog {
        Catalog::from([
            ("core".into(), module("runtime.transactions", &[])),
            ("identity".into(), module("identity.principal", &["core"])),
            ("pricing".into(), module("pricing.quote", &["core"])),
            (
                "inventory".into(),
                module("inventory.reservations", &["core"]),
            ),
            (
                "catalog".into(),
                module("catalog.resources", &["core", "identity"]),
            ),
            (
                "shop".into(),
                module("shop.configuration", &["core", "identity"]),
            ),
            (
                "orders".into(),
                module(
                    "orders.fulfilment",
                    &["core", "identity", "pricing", "shop"],
                ),
            ),
            (
                "checkout".into(),
                module(
                    "checkout.purchase",
                    &["core", "identity", "orders", "pricing", "shop"],
                ),
            ),
            (
                "shipping".into(),
                module("shipping.delivery", &["core", "pricing"]),
            ),
            (
                "payments".into(),
                module(
                    "payments.settlement",
                    &["core", "identity", "orders", "pricing", "shop"],
                ),
            ),
        ])
    }

    fn req(id: &str) -> Requirement {
        Requirement {
            id: id.into(),
            version: "^1.0.0".into(),
            provider: None,
            instance: None,
        }
    }

    #[test]
    fn physical_goods_rental_and_foreign_app_profiles_compile_through_same_planner() {
        let catalog = sample_catalog();

        // D02: Physical goods profile
        let goods = BusinessModelProfile {
            id: "physical-goods".into(),
            version: "1.0.0".into(),
            title: "Warenverkauf".into(),
            capabilities: vec![
                req("catalog.resources"),
                req("inventory.reservations"),
                req("checkout.purchase"),
                req("payments.settlement"),
                req("shipping.delivery"),
            ],
            parameters: BTreeMap::new(),
        };
        let goods_frozen = goods.freeze(&catalog).unwrap();
        let goods_lock = plan::verified(&catalog, goods_frozen).unwrap();
        assert!(goods_lock.selected.modules.contains("shipping"));
        assert!(goods_lock.selected.modules.contains("catalog"));

        // Second consumer: Foreign-app rental profile without catalog or shipping
        let foreign_rental = BusinessModelProfile {
            id: "external-fleet-rental".into(),
            version: "1.0.0".into(),
            title: "Externe Vermietung ohne Katalog".into(),
            capabilities: vec![
                req("inventory.reservations"),
                req("pricing.quote"),
                req("payments.settlement"),
            ],
            parameters: BTreeMap::new(),
        };
        let preview = foreign_rental.preview(&catalog, Some(&goods)).unwrap();
        assert!(!preview.lock.selected.modules.contains("catalog"));
        assert!(!preview.lock.selected.modules.contains("shipping"));
        assert!(preview.lock.selected.modules.contains("inventory"));
        assert!(preview.lock.selected.modules.contains("payments"));
    }

    #[test]
    fn invalid_profile_is_rejected_before_resolution() {
        let catalog = sample_catalog();
        let bad = BusinessModelProfile {
            id: "Bad ID".into(),
            version: "1.0.0".into(),
            title: "Invalid".into(),
            capabilities: vec![req("pricing.quote")],
            parameters: BTreeMap::new(),
        };
        assert!(bad.freeze(&catalog).is_err());

        let dup = BusinessModelProfile {
            id: "dup".into(),
            version: "1.0.0".into(),
            title: "Dup".into(),
            capabilities: vec![req("pricing.quote"), req("pricing.quote")],
            parameters: BTreeMap::new(),
        };
        assert!(dup.freeze(&catalog).is_err());
    }
}
