//! Versioned business-model profile definitions compiled through the same deterministic project planner without hardcoded model names (D01/D02).
use crate::model_relations::{ModelRelation, OpenParts, shared_bookings};
use crate::plan::{self, Frozen, Preview, ProjectSpec, Requirement};
use crate::{Catalog, Check};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Explicit economic commitment declared by a business model (never inferred by storefront heuristics).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommitmentSpec {
    pub line_id: String,
    pub commitment: String,
    pub charge: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing: Option<String>,
    pub resource_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_key: Option<String>,
    #[serde(default)]
    pub requires_slot: bool,
    /// What metered usage of the line costs. An agreement on the model takes this tariff over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tariff: Option<Value>,
}

/// Backend-compiled economic offer plan consumed verbatim by Storefront, Admin, and Agents.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompiledOfferPlan {
    pub profile_id: String,
    pub profile_version: String,
    pub authority: String,
    pub requires_catalog_product: bool,
    pub lines: Vec<CommitmentSpec>,
    /// The groups of parts of which a buyer takes exactly one; the lines of a part carry its name in front.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Vec<String>>,
    /// The parts a fact after the purchase adds; nobody orders their lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<String>,
    /// The lines that use one booking together: one reservation stands for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub same_booking: Vec<Vec<String>>,
}

/// The lines of a composition that use one booking together, by the relations between its parts.
pub fn joined_lines(relations: &[ModelRelation], lines: &[CommitmentSpec]) -> Vec<Vec<String>> {
    let mut joined = Vec::new();
    for booking in shared_bookings(relations) {
        let books = |line: &&CommitmentSpec| {
            let part = |part: &String| {
                (line.line_id.strip_prefix(part.as_str())).is_some_and(|rest| rest.starts_with(':'))
            };
            line.resource_type == "capacity_window"
                && line.resource_key.as_ref() == Some(&booking.resource_key)
                && booking.parts.iter().any(part)
        };
        let of_booking = lines.iter().filter(books);
        joined.push(of_booking.map(|line| line.line_id.clone()).collect());
    }
    joined
}

const VALID_COMMITMENTS: &[&str] = &[
    "deliver",
    "loan_and_return",
    "reserve_window",
    "grant_access",
    "provide_service",
    "meter_usage",
    "split_settlement",
    "quote_agreement",
];
const VALID_CHARGES: &[&str] = &["once", "recurring", "usage", "milestone"];
const VALID_RESOURCE_TYPES: &[&str] = &[
    "catalog_product",
    "capacity_window",
    "entitlement",
    "service_milestone",
    "meter",
    "agreement",
    "none",
];

/// Declarative, versioned business-model profile composed purely from public capability requirements, parameters, and explicit economic commitments.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BusinessModelProfile {
    pub id: String,
    pub version: String,
    pub title: String,
    pub capabilities: Vec<Requirement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commitments: Vec<CommitmentSpec>,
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
        let mut line_ids = BTreeSet::new();
        for c in &self.commitments {
            if c.line_id.trim().is_empty() || !line_ids.insert(&c.line_id) {
                return Err(format!(
                    "invalid or duplicate commitment lineId {}",
                    c.line_id
                ));
            }
            if !VALID_COMMITMENTS.contains(&c.commitment.as_str()) {
                return Err(format!("unknown commitment kind '{}'", c.commitment));
            }
            if !VALID_CHARGES.contains(&c.charge.as_str()) {
                return Err(format!("unknown charge kind '{}'", c.charge));
            }
            if c.charge == "recurring"
                && (c.period.as_deref().is_none_or(|p| p.trim().is_empty())
                    || c.timing.as_deref().is_none_or(|t| t.trim().is_empty()))
            {
                return Err(format!(
                    "recurring commitment '{}' requires explicit period and timing",
                    c.line_id
                ));
            }
            if !VALID_RESOURCE_TYPES.contains(&c.resource_type.as_str()) {
                return Err(format!("unknown resourceType '{}'", c.resource_type));
            }
            if c.tariff
                .as_ref()
                .is_some_and(|tariff| c.charge != "usage" || !tariff.is_object())
            {
                return Err(format!(
                    "commitment '{}' has a tariff but does not charge for usage",
                    c.line_id
                ));
            }
        }
        Ok(())
    }

    /// Compile the authoritative economic offer plan strictly from explicit model commitments.
    pub fn compile_offer_plan(&self) -> Check<CompiledOfferPlan> {
        self.validate()?;
        let authority = if self.commitments.is_empty() {
            "undeclared"
        } else {
            "declared_model"
        };
        let relations = match self.parameters.get("relations") {
            Some(stated) if self.parameters.contains_key("composedOf") => {
                serde_json::from_value::<Vec<ModelRelation>>(stated.clone())
                    .map_err(|e| format!("relations of {}: {e}", self.id))?
            }
            _ => Vec::new(),
        };
        let OpenParts { choices, later } = OpenParts::of(&relations);
        Ok(CompiledOfferPlan {
            profile_id: self.id.clone(),
            profile_version: self.version.clone(),
            authority: authority.into(),
            requires_catalog_product: self
                .commitments
                .iter()
                .any(|c| c.resource_type == "catalog_product"),
            lines: self.commitments.clone(),
            choices,
            later,
            same_booking: joined_lines(&relations, &self.commitments),
        })
    }

    /// Translate the profile into the standard project specification consumed by `plan::resolve` and `plan::freeze`.
    pub fn to_project_spec(&self) -> Check<ProjectSpec> {
        self.validate()?;
        let mut seen = BTreeSet::new();
        let mut normalized = Vec::new();
        for req in &self.capabilities {
            let mapped = owning_capability(&req.id);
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

/// The module capability behind a finer one a model may name, such as metered tariffs.
pub fn owning_capability(id: &str) -> &str {
    match id {
        "pricing.metering" => "pricing.quote",
        other => other,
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
            capability: None,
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
            commitments: vec![],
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
            commitments: vec![],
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
            commitments: vec![],
            parameters: BTreeMap::new(),
        };
        assert!(bad.freeze(&catalog).is_err());

        let dup = BusinessModelProfile {
            id: "dup".into(),
            version: "1.0.0".into(),
            title: "Dup".into(),
            capabilities: vec![req("pricing.quote"), req("pricing.quote")],
            commitments: vec![],
            parameters: BTreeMap::new(),
        };
        assert!(dup.freeze(&catalog).is_err());
    }

    #[test]
    fn compile_offer_plan_requires_explicit_recurring_terms_and_flags_undeclared() {
        let empty = BusinessModelProfile {
            id: "undeclared".into(),
            version: "1.0.0".into(),
            title: "Undeclared".into(),
            capabilities: vec![req("pricing.quote")],
            commitments: vec![],
            parameters: BTreeMap::new(),
        };
        let plan = empty.compile_offer_plan().unwrap();
        assert_eq!(plan.authority, "undeclared");
        assert!(!plan.requires_catalog_product);
        assert!(plan.lines.is_empty());

        let bad_recurring = BusinessModelProfile {
            id: "bad-sub".into(),
            version: "1.0.0".into(),
            title: "Bad Sub".into(),
            capabilities: vec![req("pricing.quote")],
            commitments: vec![CommitmentSpec {
                line_id: "sub".into(),
                commitment: "grant_access".into(),
                charge: "recurring".into(),
                period: None,
                timing: None,
                resource_type: "entitlement".into(),
                resource_key: None,
                requires_slot: false,
                tariff: None,
            }],
            parameters: BTreeMap::new(),
        };
        assert!(bad_recurring.compile_offer_plan().is_err());

        let usage = BusinessModelProfile::usage_billing();
        let usage_plan = usage.compile_offer_plan().unwrap();
        assert_eq!(usage_plan.authority, "declared_model");
        assert!(!usage_plan.requires_catalog_product);
        assert_eq!(usage_plan.lines.len(), 1);
    }
}
