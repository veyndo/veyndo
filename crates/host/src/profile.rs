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

impl BusinessModelProfile {
    /// Built-in D02 physical-goods profile expressed purely as public capability requirements.
    pub fn physical_goods() -> Self {
        Self::build(
            "physical-goods",
            "Warenverkauf",
            &[
                ("catalog.resources", "^1.0.0"),
                ("inventory.reservations", "^1.0.0"),
                ("checkout.purchase", "^1.2.0"),
                ("payments.settlement", "^1.0.0"),
                ("shipping.delivery", "^1.0.0"),
            ],
        )
    }

    /// Built-in D03 digital-access profile: no stock or shipping required.
    pub fn digital_access() -> Self {
        Self::build(
            "digital-access",
            "Digitale Leistung",
            &[
                ("pricing.quote", "^1.0.0"),
                ("checkout.purchase", "^1.2.0"),
                ("orders.fulfilment", "^1.0.0"),
                ("payments.settlement", "^1.0.0"),
            ],
        )
    }

    /// Built-in D06 rental & handover profile: time-window allocation + deposit settlement, no shipping required.
    pub fn rental() -> Self {
        Self::build(
            "rental",
            "Miete und Überlassung",
            &[
                ("pricing.quote", "^1.0.0"),
                ("inventory.reservations", "^1.0.0"),
                ("checkout.purchase", "^1.2.0"),
                ("orders.fulfilment", "^1.0.0"),
                ("payments.settlement", "^1.0.0"),
            ],
        )
    }

    /// Built-in D07 recurring subscription profile: periodic billing driving entitlement validity.
    pub fn subscription() -> Self {
        Self::build(
            "subscription",
            "Abonnement",
            &[
                ("pricing.quote", "^1.0.0"),
                ("checkout.purchase", "^1.2.0"),
                ("orders.fulfilment", "^1.0.0"),
                ("payments.settlement", "^1.0.0"),
            ],
        )
    }

    /// Built-in D09 usage-based billing profile: metered tariff + settlement, no catalog/stock required.
    pub fn usage_billing() -> Self {
        Self::build(
            "usage-billing",
            "Abrechnung nach Verbrauch",
            &[
                ("pricing.quote", "^1.0.0"),
                ("orders.fulfilment", "^1.0.0"),
                ("payments.settlement", "^1.0.0"),
            ],
        )
    }

    /// Built-in D13 combined business-model profile (e.g. Messdienst: hardware rental + subscription + metered usage + deposit).
    pub fn combined_messdienst() -> Self {
        Self::build(
            "combined-messdienst",
            "Kombinierte Geschäftsmodelle",
            &[
                ("pricing.quote", "^1.0.0"),
                ("inventory.reservations", "^1.0.0"),
                ("checkout.purchase", "^1.2.0"),
                ("orders.fulfilment", "^1.0.0"),
                ("payments.settlement", "^1.0.0"),
            ],
        )
    }

    /// Look up any standard core profile by id; every profile runs through the exact same planner.
    pub fn builtin(id: &str) -> Option<Self> {
        match id {
            "physical-goods" => Some(Self::physical_goods()),
            "digital-access" => Some(Self::digital_access()),
            "rental" => Some(Self::rental()),
            "subscription" => Some(Self::subscription()),
            "usage-billing" => Some(Self::usage_billing()),
            "combined-messdienst" => Some(Self::combined_messdienst()),
            _ => None,
        }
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

    fn build(id: &str, title: &str, caps: &[(&str, &str)]) -> Self {
        Self {
            id: id.into(),
            version: "1.0.0".into(),
            title: title.into(),
            capabilities: caps
                .iter()
                .map(|(cap, ver)| Requirement {
                    id: (*cap).into(),
                    version: (*ver).into(),
                    provider: None,
                })
                .collect(),
            parameters: BTreeMap::new(),
        }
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
