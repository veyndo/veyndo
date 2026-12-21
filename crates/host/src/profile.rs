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

const EMBEDDED_PROFILES: &[&str] = &[
    include_str!("../../../profiles/dtc-retail/profile.json"),
    include_str!("../profiles/physical-goods.json"),
    include_str!("../profiles/digital-access.json"),
    include_str!("../profiles/rental.json"),
    include_str!("../profiles/subscription.json"),
    include_str!("../profiles/usage-billing.json"),
    include_str!("../profiles/combined-messdienst.json"),
];

/// Parameter keys that record profile ancestry/provenance rather than competing runtime business rules.
pub const PROVENANCE_PARAMETER_KEYS: &[&str] = &["derivedFrom"];

impl BusinessModelProfile {
    /// Return only runtime business parameters, excluding provenance metadata such as `derivedFrom`.
    pub fn runtime_parameters(&self) -> BTreeMap<&str, &Value> {
        self.parameters
            .iter()
            .filter(|(k, _)| !PROVENANCE_PARAMETER_KEYS.contains(&k.as_str()))
            .map(|(k, v)| (k.as_str(), v))
            .collect()
    }

    /// Parse and validate a declarative profile JSON document.
    pub fn from_json(raw: &str) -> Check<Self> {
        let profile: Self = serde_json::from_str(raw).map_err(|e| format!("profile json: {e}"))?;
        profile.validate()?;
        Ok(profile)
    }

    /// Return all declaratively embedded userland profiles without branching on model names.
    pub fn embedded_profiles() -> Check<Vec<Self>> {
        EMBEDDED_PROFILES
            .iter()
            .map(|raw| Self::from_json(raw))
            .collect()
    }

    /// Look up any embedded profile declaratively by id; every profile runs through the same planner.
    pub fn builtin(id: &str) -> Option<Self> {
        EMBEDDED_PROFILES
            .iter()
            .filter_map(|raw| Self::from_json(raw).ok())
            .find(|profile| profile.id == id)
    }

    /// Extend a live profile with additional capabilities without changing the kernel (D14).
    pub fn extend(&self, extra: &[Requirement], next_version: &str) -> Check<Self> {
        let mut next = self.clone();
        next.version = next_version.into();
        let mut existing: BTreeSet<String> =
            next.capabilities.iter().map(|c| c.id.clone()).collect();
        for req in extra {
            if existing.insert(req.id.clone()) {
                next.capabilities.push(req.clone());
            }
        }
        next.validate()?;
        Ok(next)
    }

    #[cfg(test)]
    pub(crate) fn physical_goods() -> Self {
        Self::builtin("physical-goods").expect("embedded physical-goods profile")
    }

    #[cfg(test)]
    pub(crate) fn digital_access() -> Self {
        Self::builtin("digital-access").expect("embedded digital-access profile")
    }

    #[cfg(test)]
    pub(crate) fn rental() -> Self {
        Self::builtin("rental").expect("embedded rental profile")
    }

    #[cfg(test)]
    pub(crate) fn subscription() -> Self {
        Self::builtin("subscription").expect("embedded subscription profile")
    }

    #[cfg(test)]
    pub(crate) fn usage_billing() -> Self {
        Self::builtin("usage-billing").expect("embedded usage-billing profile")
    }

    #[cfg(test)]
    pub(crate) fn combined_messdienst() -> Self {
        Self::builtin("combined-messdienst").expect("embedded combined-messdienst profile")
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
            if !seen.insert(&req.id) {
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
            if seen.insert(mapped.to_string()) {
                normalized.push(Requirement {
                    id: mapped.to_string(),
                    version: req.version.clone(),
                    provider: req.provider.clone(),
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
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: "a".repeat(64),
            source_hash: "b".repeat(64),
            package: None,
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
