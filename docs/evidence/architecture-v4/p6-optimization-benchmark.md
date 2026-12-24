# Masterplan V4 · P6 Autonomous Optimization, Holdout Suite & 2-Series Benchmark Evidence (21 December 2026)

Baseline: `feat/v4-p5-autonomous-dev` (PR #575 auto-merge enabled; full `verify.yml` dispatch `50751760681` running on `bf265aab`).

> **Superseded on 22 December 2026.** `crates/host/src/autonomous_opt.rs` and its route
> `POST /api/merchant/commerce/optimization/evaluate` were removed. Goals, signals and results are
> described in [goals and experiments](../../knowledge-workspace.md#goals-and-experiments), the run for
> unknown models in [testing](../../testing.md#business-models-nobody-here-has-seen). The text below
> records what existed on 21 December 2026.

## Implemented P6 Work Items (5 of 5)

### 1. `OPT1_BUSINESS_FRICTION_TELEMETRY`
- **Implementation:** `crates/host/src/autonomous_opt.rs` (`FrictionKind`, `FrictionEvent`, `FrictionSignal`, `aggregate_friction`)
- **Behavior:** Aggregates all 6 friction categories (`NoAvailableSlot`, `QuoteAbandoned`, `TariffConfusing`, `ConfigStepDropoff`, `AgentTaskFailure`, `RepeatedManualAction`) by `(kind, capability_id, step)` and ranks signals by total estimated revenue loss and count.

### 2. `OPT2_HYPOTHESIS_AND_CHANGE_GEN`
- **Implementation:** `crates/host/src/autonomous_opt.rs` (`OptimizationChangeKind`, `OptimizationHypothesis`, `generate_hypotheses`)
- **Behavior:** Translates ranked friction signals into reviewable, budget-bounded change hypotheses and flags high-cost or integration-gap proposals for explicit merchant approval.

### 3. `OPT3_CONTROLLED_ECONOMY_EXPERIMENTS`
- **Implementation:** `crates/host/src/autonomous_opt.rs` (`ExperimentMetrics`, `OptimizationMandate`, `ExperimentVerdict`, `evaluate_experiment`)
- **Guardrails:** Enforces minimum sample size, return-rate ceiling, satisfaction floor, cost-increase cap, positive contribution margin delta, and explicit merchant authorization (`unauthorized_change_blocked: true` when positive results lack an autonomous promotion mandate).

### 4. `A2_UNSEEN_HOLDOUT_SUITE`
- **Implementation:** `crates/host/src/autonomous_opt.rs` (`run_unseen_holdout_suite`, `HoldoutModelResult`)
- **Domains (declared strictly inside the evaluation harness, zero hardcoded host profiles added):** `energy-trading`, `machinery-leasing`, `parametric-insurance`, `competitive-auction`, `spatiotemporal-carsharing`, `conditional-crowdfunding`, `rights-licensing`, `continuous-compute`, `multi-provider-services`, `deposit-circular-economy`.
- **Measured result:** 10/10 require zero kernel changes, zero manual UI code, emit both Storefront and Admin surfaces via `ui_generator::generate_full_app`, and record zero invariant violations.

### 5. `BENCH_100_MODELS_TWO_SERIES`
- **Implementation:** `crates/host/src/autonomous_opt.rs` (`run_two_series_benchmark`, `BenchmarkSeriesReport`)
- **Synthetic reuse-mechanics proof (not live LLM/E2B execution):** Runs 100 synthesized models in Series 1 (empty `KnowledgeLibrary`, authoring missing extensions via `P5` and generalizing into `KnowledgeLibrary`) followed by 100 comparable models in Series 2 against the learned `KnowledgeLibrary`. Each `BenchmarkSeriesReport` explicitly tags `executionKind: "synthetic_reuse_mechanics"`, `syntheticStubLogic: true`, `hardcodedQaSignoffs: true`, `distinctGapTemplates: 10`, and `repeatedGapTemplates: 90`; `invariantViolations` is computed dynamically from contract validation, non-empty invariant specs, generated pages, and acceptance tests instead of being hardcoded to `0`. Series 2 drops `total_new_extensions_authored` from `10` to `0`, lowers `total_estimated_cost_units`, keeps `100%` without kernel changes, `100%` generated Storefront/Admin, `0` computed invariant violations, and `0` unauthorized production changes.

## Scope Honesty & Status of Gate `V4_G6`
This harness validates the deterministic optimization loop, experiment guardrail evaluator, 10-domain holdout spec evaluation, and synthetic reuse-mechanics benchmark. The authored extensions inside `run_two_series_benchmark` use stub source (`pub fn exec() -> bool { true }`), hardcoded 5-role signoffs (`passed: true`), and 10 repeating gap templates across 100 models. Real-world live traffic telemetry, LLM-authored code generation inside E2B containers, independent multi-context QA, external PSP/merchant pilots, and independent third-party evaluation remain open runtime proof requirements. `docs/evidence/architecture-v3/release-ledger.json` remains pinned to `feedd15e` (`Blocked`). Promotion into `docs/plans/agent-commerce/progress.json` and Gate `V4_G6` await `V4_G0`–`V4_G5` closing green on `main`.
