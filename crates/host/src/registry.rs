//! Unified Ring-0 port registry for native Rust crates and isolated Wasmtime/WIT components.
use std::sync::Arc;
use veyndo_kernel::algebra::{AlgebraicBlueprint, compile_algebraic_model};
use veyndo_kernel::binding::{ModelDefinition, ModelLock};
use veyndo_kernel::traits::{
    CompileError, ContractError, EconomicModule, EffectAdapterPort, KernelRegistry, ModuleRelease,
    ProjectLock, ProjectSpec, ResolveError, ValuationPort, VersionedPortId, compile_model,
    resolve_project,
};
use veyndo_kernel::valuation::ReferenceLinearValuation;
use veyndo_kernel::wasm::{WasmResourceBudget, WasmValuationPort};

/// Unified host registry coordinating Ring-1 native Rust modules and Wasm/WIT components.
#[derive(Default)]
pub struct HostPortRegistry {
    inner: KernelRegistry,
}

impl HostPortRegistry {
    /// Construct an empty domain-agnostic Ring-0 port registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Consume the host registry wrapper into the underlying runtime KernelRegistry.
    pub fn into_inner(self) -> KernelRegistry {
        self.inner
    }

    /// Register any EconomicModule (native crate or metadata bundle) into the kernel registry.
    pub fn register_module(
        &mut self,
        module: &dyn EconomicModule,
    ) -> Result<ModuleRelease, ContractError> {
        let release = module.release_manifest();
        self.inner.register_release(release.clone())?;
        module.register_ports(&mut self.inner)?;
        Ok(release)
    }

    /// Register the reference deterministic Rust linear evaluator behind a versioned port ID.
    pub fn register_native_linear_valuation(
        &mut self,
        port_id: &str,
        version: &str,
    ) -> Result<VersionedPortId, ContractError> {
        let port = Arc::new(ReferenceLinearValuation::new(port_id, version));
        let meta = port.port_id().clone();
        self.inner.register_valuation(port)?;
        Ok(meta)
    }

    /// Compile an untrusted Wasmtime/WIT Component valuation module with strict resource limits and register it for one shop.
    pub fn register_wasm_wat_valuation(
        &mut self,
        tenant: &str,
        port_id: &str,
        version: &str,
        wat_source: &str,
        budget: WasmResourceBudget,
    ) -> Result<VersionedPortId, ContractError> {
        let port = Arc::new(
            WasmValuationPort::from_wat(port_id, version, wat_source, budget)
                .map_err(|e| ContractError(e.0))?,
        );
        let meta = port.port_id().clone();
        self.inner.register_shop_valuation(tenant, port)?;
        Ok(meta)
    }

    /// Register an asynchronous EffectAdapterPort implemented outside the local DB transaction.
    pub fn register_effect_adapter(
        &mut self,
        adapter: Arc<dyn EffectAdapterPort>,
    ) -> Result<(), ContractError> {
        self.inner.register_effect_adapter(adapter)
    }

    /// Resolve a ProjectSpec deterministically against registered ModuleReleases.
    pub fn resolve(&self, spec: ProjectSpec) -> Result<ProjectLock, ResolveError> {
        let releases: Vec<ModuleRelease> = self.inner.releases.values().cloned().collect();
        resolve_project(spec, &releases)
    }

    /// Compile a declarative ModelDefinition against a verified ProjectLock.
    pub fn compile(
        &self,
        def: ModelDefinition,
        lock: &ProjectLock,
    ) -> Result<ModelLock, CompileError> {
        compile_model(def, lock)
    }

    /// Compile a recursive algebraic blueprint graph with unit & export checks against ProjectLock.
    pub fn compile_algebraic(
        &self,
        root_id: &str,
        root_version: &str,
        blueprints: &[AlgebraicBlueprint],
        lock: &ProjectLock,
    ) -> Result<ModelLock, CompileError> {
        compile_algebraic_model(root_id, root_version, blueprints, lock)
    }

    /// Look up the price rule of a shop by name, version and digest (Rust native or Wasmtime/WIT transparently).
    pub fn valuation(
        &self,
        tenant: &str,
        rule: &VersionedPortId,
    ) -> Option<Arc<dyn ValuationPort>> {
        self.inner.valuation(tenant, rule)
    }

    /// Look up a registered EffectAdapterPort.
    pub fn effect_adapter(&self, adapter_id: &str) -> Option<Arc<dyn EffectAdapterPort>> {
        self.inner.effect_adapter(adapter_id)
    }

    /// Borrow the underlying KernelRegistry.
    pub fn kernel_registry(&self) -> &KernelRegistry {
        &self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::{HostPortRegistry, VersionedPortId};
    use std::collections::BTreeMap;
    use veyndo_kernel::valuation::ValuationInput;
    use veyndo_kernel::wasm::{LINEAR_EVALUATOR_WAT, WasmResourceBudget};

    #[test]
    fn registry_swaps_native_and_wasm_valuations_without_host_changes() {
        let mut reg = HostPortRegistry::new();
        let native = reg
            .register_native_linear_valuation("eval.native", "1.0.0")
            .expect("register native port");
        let wasm = reg
            .register_wasm_wat_valuation(
                "shop",
                "eval.wasm",
                "1.0.0",
                LINEAR_EVALUATOR_WAT,
                WasmResourceBudget::default(),
            )
            .expect("register wasm port");

        let input = ValuationInput {
            selection_key: "slot-hour".into(),
            unit_minor: 2500,
            quantity: 4,
            usage_units: 0,
            tax_bps: 1900,
            currency: "EUR".into(),
            time_epoch_secs: 1_800_000_000,
            context: BTreeMap::new(),
        };
        let native_out = reg
            .valuation("shop", &native)
            .unwrap()
            .evaluate(input.clone())
            .unwrap();
        let wasm_out = reg.valuation("shop", &wasm).unwrap();
        let wasm_out = wasm_out.evaluate(input).unwrap();
        assert_eq!(native_out.total_minor, wasm_out.total_minor);
        assert_eq!(native_out.tax_minor, wasm_out.tax_minor);
        assert_eq!(native_out.lines, wasm_out.lines);
    }

    #[test]
    fn a_shop_finds_native_rules_and_its_own_code_by_digest_only() {
        let mut reg = HostPortRegistry::new();
        let native = reg
            .register_native_linear_valuation("eval.native", "1.0.0")
            .unwrap();
        let mut register = |tenant: &str, name: &str, source: &str| {
            let budget = WasmResourceBudget::default();
            reg.register_wasm_wat_valuation(tenant, name, "1.0.0", source, budget)
        };
        let changed = format!("{LINEAR_EVALUATOR_WAT}\n;; second shop\n");
        let one = register("one", "price", LINEAR_EVALUATOR_WAT).unwrap();
        let two = register("two", "price", &changed).unwrap();
        // The same code again is fine, other code under a taken name and version is not.
        assert!(register("one", "price", LINEAR_EVALUATOR_WAT).is_ok());
        assert!(register("one", "price", &changed).is_err());
        assert!(register("one", "eval.native", LINEAR_EVALUATOR_WAT).is_err());
        assert!(register(" ", "price", LINEAR_EVALUATOR_WAT).is_err());
        assert_ne!(one.digest, two.digest);
        for (tenant, own, foreign) in [("one", &one, &two), ("two", &two, &one)] {
            assert!(reg.valuation(tenant, own).is_some());
            assert!(reg.valuation(tenant, foreign).is_none());
            assert!(reg.valuation(tenant, &native).is_some());
            let listed = reg.kernel_registry().valuations_for(tenant);
            assert_eq!(listed, [native.clone(), own.clone()]);
        }
        let unknown = VersionedPortId {
            digest: "0".repeat(64),
            ..native
        };
        assert!(reg.valuation("one", &unknown).is_none());
    }
}
