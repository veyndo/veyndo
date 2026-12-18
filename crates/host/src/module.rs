//! Unified capability module contract and five-ring composition boundary checks shared by local and server hosts.
use crate::{Binding, Catalog, Check, Module};

/// Composition rings define the allowed downward direction of required module dependencies.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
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
    pub fn label(self) -> &'static str {
        match self {
            Self::Kernel => "ring0-kernel",
            Self::Primitives => "ring1-primitives",
            Self::Transactional => "ring2-transactional",
            Self::Verticals => "ring3-verticals",
            Self::Experience => "ring4-experience",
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
    if descriptor.ring != ring {
        return Err(format!("{name}: descriptor and adapter rings disagree"));
    }
    for (dep, binding) in &descriptor.bindings {
        if *binding == Binding::Required
            && let Some(dep_ring) = catalog.get(dep).map(|d| d.ring)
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
        let ring = module.ring;
        for (dep, binding) in &module.bindings {
            if *binding != Binding::Required {
                continue;
            }
            let dep_ring = catalog
                .get(dep)
                .ok_or_else(|| format!("{name}: missing provider {dep}"))?
                .ring;
            if dep_ring > ring {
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

    fn sample_module(
        ring: CompositionRing,
        id: &str,
        bindings: BTreeMap<String, Binding>,
    ) -> Module {
        Module {
            ring,
            id: id.into(),
            version: "1.0.0".into(),
            bindings,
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
            contract_hash: "0".repeat(64),
            source_hash: "0".repeat(64),
            package: None,
            release: None,
        }
    }

    #[test]
    fn downward_and_same_ring_required_edges_pass() {
        let mut catalog = Catalog::new();
        catalog.insert(
            "core".into(),
            sample_module(
                CompositionRing::Kernel,
                "runtime.transactions",
                BTreeMap::new(),
            ),
        );
        catalog.insert(
            "pricing".into(),
            sample_module(
                CompositionRing::Primitives,
                "pricing.quote",
                BTreeMap::from([("core".into(), Binding::Required)]),
            ),
        );
        catalog.insert(
            "checkout".into(),
            sample_module(
                CompositionRing::Transactional,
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
                CompositionRing::Kernel,
                "runtime.transactions",
                BTreeMap::from([("apps".into(), Binding::Required)]),
            ),
        );
        catalog.insert(
            "apps".into(),
            sample_module(
                CompositionRing::Verticals,
                "apps.extensions",
                BTreeMap::new(),
            ),
        );
        let err = verify_ring_boundaries(&catalog).unwrap_err();
        assert!(err.contains("ring0-kernel") && err.contains("ring3-verticals"));
    }
}
