# Masterplan V4 · P1 Capability Contracts Evidence (21 December 2026)

Baseline: `main` at `bf265aab` (PR #566 merged; full `verify.yml` dispatch running).

## Implemented P1 Work Items (3 of 3)

### 1. `M1_CAPABILITY_CONTRACT_SCHEMA`
- **Implementation:** `crates/host/src/capability_contract.rs`, `crates/host/src/lib.rs`, `crates/host/src/module.rs` (`CompositionRing::from_label`), `crates/host/src/plan.rs` (`Debug`/`PartialEq`/`Eq` on `ProjectSpec`/`Requirement`)
- **Contract fields:** `id`, `version` (SemVer), `provider_id`, `runtime` (`native_rust` | `wasm_component` | `external_adapter`), `ring` (`ring0-kernel`..`ring4-experience`), `function`, optional `eis_verb`, JSON-object `inputs`/`outputs`, `preconditions`, `states`/`initial_state`/`transitions`, `permissions`, SemVer-bounded `dependencies`, `ui_requirements` (channels, pattern, required controls, mandatory EN/DE/ES locales), `events`, `compensation`, `cost_model`, and `tests` (`invariants` + executable `examples`).
- **Integration:** `CapabilityContract::to_task_spec()` derives validated `TaskSpec`s directly from the contract without prefix-table fallbacks. `crates/host/src/tasks.rs::compile_surface_plan_from_contracts` and `crates/host/src/action_space.rs::task_spec_for_capability_with_registry` consume registered contracts ahead of `CAPABILITY_RULES`.
- **Verification:** `capability_contract::tests::m1_contract_validates_and_rejects_incomplete_specs` (rejects missing locales, unknown compensation state, and empty test suite).

### 2. `M2_SWAPPABLE_IMPLEMENTATIONS`
- **Implementation:** `crates/host/src/capability_contract.rs` (`check_swap_compatibility`, `CapabilityRegistry::verify_swap`)
- **Checks:** Matching capability ID and `eis_verb`, no added required inputs, no dropped required outputs, identical `initial_state`, preserved states and transition actions, no added permissions, no downgraded `compensation.supported`, matching UI pattern and channels.
- **Verification:**
  - `m2_five_capability_pairs_swap_cleanly_and_breaking_swap_is_rejected`: verifies 5 capability pairs (`valuation.quote` Rust/Wasm, `availability.check` local/ERP, `scheduling.slots` native/calendar, `valuation.runtime` Rust/Wasm, `billing.charge` flat/metered) preserve `TaskSpec` and swap cleanly, while a breaking provider adding `meterToken`, `billing.admin`, and removing compensation is rejected with explicit reasons.
  - `m2_swapping_native_rust_and_wasm_ports_keeps_valuation_and_ui_identical` (`--features kernel`): swaps `ReferenceLinearValuation` (`NativeRust`) and `WasmValuationPort` (`WasmComponent`) through `HostPortRegistry` with identical `total_minor` and identical `TaskSpec`.

### 3. `M3_AUTOMATIC_DEPENDENCY_RESOLUTION`
- **Implementation:** `crates/host/src/capability_contract.rs` (`resolve_capabilities`, `ResolvedCapabilityPlan`, `ResolutionConflict`)
- **Behavior:** Resolves SemVer ranges across registered providers respecting `preferred_providers`, expands transitive dependencies in topological order, skips absent optional dependencies (reported in `optional_skipped`), enforces downward `CompositionRing` order, explains conflicts (`missing_capability`, `version_conflict`, `preferred_provider_unavailable`, `dependency_cycle`, `ring_violation`), and emits both `ProjectSpec` and `Vec<TaskSpec>` with canonical `plan_digest`.
- **Verification:** `m3_automatic_dependency_resolution_orders_graph` and `m3_automatic_dependency_resolution_explains_conflicts`.

## Status of Gate `V4_G1`
All 3 work items pass unit tests with and without `--features kernel` (`veyndo-host`: 30/30 without `kernel`, 33/33 with `kernel`) and `clippy --all-targets -- -D warnings -W clippy::too_many_lines`. Promotion into `docs/plans/agent-commerce/progress.json` and Gate `V4_G1` await `V4_G0` (`P0_CI_GREEN_BASELINE`) closing green on `main` (strict phase ordering enforced by `scripts/commerce_plan.py`).
