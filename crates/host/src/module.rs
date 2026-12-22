//! Unified capability module contract and five-ring composition boundary checks shared by local and server hosts.
use crate::{Binding, Catalog, Check, Module};

/// Composition rings define the allowed downward direction of required module dependencies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompositionRing {
    /// Neutral host, core transactions/outbox and identity admission.
    Kernel = 0,
    /// Domain primitives without storefront/checkout coupling (pricing, inventory, automation).
    Primitives = 1,
    /// Core transactional commerce (catalog, customers, shop, checkout, orders, payments, shipping).
    Transactional = 2,
    /// Optional business verticals and extension platforms (b2b, pos, marketing, apps, connectors).
    Verticals = 3,
    /// Experience, studio, intelligence, inference and protocol adapters.
    Experience = 4,
}

impl CompositionRing {
    /// Canonical ring assignment for the compiled first-party modules.
    pub fn of(module: &str) -> Option<Self> {
        match module {
            "host" | "core" | "identity" => Some(Self::Kernel),
            "automation" | "pricing" | "inventory" => Some(Self::Primitives),
            "catalog" | "customers" | "shop" | "checkout" | "orders" | "payments" | "shipping" => {
                Some(Self::Transactional)
            }
            "b2b" | "pos" | "marketing" | "apps" | "connectors" => Some(Self::Verticals),
            "inference" | "intelligence" | "studio" | "protocols" => Some(Self::Experience),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Kernel => "ring0-kernel",
            Self::Primitives => "ring1-primitives",
            Self::Transactional => "ring2-transactional",
            Self::Verticals => "ring3-verticals",
            Self::Experience => "ring4-experience",
        }
    }

    /// Parse a serialized ring label back into its composition ring.
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "ring0-kernel" => Some(Self::Kernel),
            "ring1-primitives" => Some(Self::Primitives),
            "ring2-transactional" => Some(Self::Transactional),
            "ring3-verticals" => Some(Self::Verticals),
            "ring4-experience" => Some(Self::Experience),
            _ => None,
        }
    }
}

/// Unified registration contract for both stateless (`crates/modules`) and stateful (`components/*`) modules.
pub trait CapabilityModule: Send + Sync {
    /// Stable provider key in the host catalog.
    fn name(&self) -> &str;
    /// Composition ring used to enforce downward-only required dependencies.
    fn ring(&self) -> CompositionRing;
    /// Whether this module owns durable tables or migrations.
    fn is_stateful(&self) -> bool {
        !self.descriptor().tables.is_empty() || !self.descriptor().migrations.is_empty()
    }
    /// Full versioned module contract fed into the deterministic project compiler.
    fn descriptor(&self) -> Module;
}

/// Register a `CapabilityModule` into a `Catalog` while enforcing unique names and downward ring order.
pub fn register(catalog: &mut Catalog, module: &dyn CapabilityModule) -> Check<()> {
    let name = module.name();
    if name.is_empty() {
        return Err("module name must not be empty".into());
    }
    if catalog.contains_key(name) {
        return Err(format!("duplicate module registration {name}"));
    }
    let descriptor = module.descriptor();
    let ring = module.ring();
    for (dep, binding) in &descriptor.bindings {
        if *binding == Binding::Required
            && let Some(dep_ring) = CompositionRing::of(dep)
            && dep_ring > ring
        {
            return Err(format!(
                "{name} ({}) may not require higher-ring module {dep} ({})",
                ring.label(),
                dep_ring.label()
            ));
        }
    }
    catalog.insert(name.into(), descriptor);
    Ok(())
}

/// Enforce that no compiled module's `Required` binding points upward to a higher composition ring.
pub fn verify_ring_boundaries(catalog: &Catalog) -> Check<()> {
    for (name, module) in catalog {
        let Some(ring) = CompositionRing::of(name) else {
            continue;
        };
        for (dep, binding) in &module.bindings {
            if *binding != Binding::Required {
                continue;
            }
            if let Some(dep_ring) = CompositionRing::of(dep)
                && dep_ring > ring
            {
                return Err(format!(
                    "{name} ({}) requires higher-ring module {dep} ({})",
                    ring.label(),
                    dep_ring.label()
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_module(id: &str, bindings: BTreeMap<String, Binding>) -> Module {
        Module {
            id: id.into(),
            version: "1.0.0".into(),
            bindings,
            operations: BTreeMap::new(),
            ports: vec![],
            routes: vec![],
            events: vec![],
            migrations: vec![],
            surfaces: vec![],
            studio: vec![],
            tables: vec![],
            tests: vec![],
            contract_hash: "0".repeat(64),
            source_hash: "0".repeat(64),
            package: None,
            capability: None,
        }
    }

    #[test]
    fn downward_and_same_ring_required_edges_pass() {
        let mut catalog = Catalog::new();
        catalog.insert(
            "core".into(),
            sample_module("runtime.transactions", BTreeMap::new()),
        );
        catalog.insert(
            "pricing".into(),
            sample_module(
                "pricing.quote",
                BTreeMap::from([("core".into(), Binding::Required)]),
            ),
        );
        catalog.insert(
            "checkout".into(),
            sample_module(
                "checkout.purchase",
                BTreeMap::from([
                    ("core".into(), Binding::Required),
                    ("pricing".into(), Binding::Required),
                    ("b2b".into(), Binding::Optional),
                ]),
            ),
        );
        assert!(verify_ring_boundaries(&catalog).is_ok());
    }

    #[test]
    fn upward_required_edge_is_rejected() {
        let mut catalog = Catalog::new();
        catalog.insert(
            "core".into(),
            sample_module(
                "runtime.transactions",
                BTreeMap::from([("apps".into(), Binding::Required)]),
            ),
        );
        let err = verify_ring_boundaries(&catalog).unwrap_err();
        assert!(err.contains("ring0-kernel") && err.contains("ring3-verticals"));
    }
}
