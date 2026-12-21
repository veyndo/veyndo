# Masterplan V4 · P2 Model Composition & Lifecycle Evidence (21 December 2026)

Baseline: `main` at `e0cb67c5` (PR #568 merged P1 capability contracts; full `verify.yml` dispatch `50751760681` running on `bf265aab`).

## Implemented P2 Work Items (3 of 3)

### 1. `K1_FORMAL_MODEL_RELATIONS`
- **Implementation:** `crates/host/src/model_relations.rs`, `crates/host/src/lib.rs`
- **Relations:** All 8 declarative lifecycle relations (`depends_on`, `parallel`, `alternative`, `conditional`, `shared_resource`, `shared_settlement`, `compensates_with` with `cascade`/`terminate`/`keep`, and `temporal_coupling` with `offset_secs` + `temporal_anchor`).
- **Validation & execution:** `RelationGraph::validate()` rejects unknown endpoints, self-loops, missing required payloads, contradictory pairs (`depends_on` + `alternative`), and ordering cycles. `schedule()` derives deterministic parallel execution waves, skipped conditional nodes, shared resource pools, combined settlement groups, and temporal offsets. `reversal_plan()` computes transitive cascade reversals, terminations, and surviving instances.
- **Verification:** `model_relations::tests::k1_heat_pump_lifecycle_exercises_all_eight_relation_kinds` (models hardware, installation, financing, maintenance, energy metering, conditional warranty, and installer split; verifies contradiction and cycle rejection).

### 2. `K2_COMBINATORIAL_MATRIX_HARNESS`
- **Implementation:** `crates/host/src/model_relations.rs` (`load_base_profiles`, `evaluate_subset_matrix`, `evaluate_pair_and_triple_lifecycles`), `crates/host/src/profile.rs` (`PROVENANCE_PARAMETER_KEYS`, `runtime_parameters`)
- **Input:** Loads all 12 existing base profiles directly from `crates/host/profiles/*.json` (zero new hardcoded business models).
- **Root-cause fix (`derivedFrom`):** Profile ancestry metadata (`derivedFrom`) is excluded from runtime parameter conflict checks via `BusinessModelProfile::runtime_parameters()`. Before the fix, 3,584 subsets clashed on `derivedFrom` (only 511/4,095 compiled and 168/286 lifecycles passed). After separating provenance from runtime rules:
  - **4,095 / 4,095** non-empty subsets compile cleanly (**0** false conflicts).
  - **286 / 286** pairs and triples (66 pairs + 220 triples) pass full agreement + obligation lifecycle checks (**0** invariant violations).
  - Genuine business-parameter conflicts (e.g., `allocationMode`: `"time_window"` vs `"capacity_slot"`) still fail explicitly (`k2_genuine_business_parameter_conflict_still_rejects`).
- **Verification:** `model_relations::tests::k2_all_4095_subsets_and_286_pair_triple_lifecycles_run_cleanly` and `k2_genuine_business_parameter_conflict_still_rejects`.

### 3. `K3_LIVE_MODEL_EVOLUTION`
- **Implementation:** `crates/host/src/model_relations.rs` (`simulate_live_evolution`, `EvolutionDryRunReport`), reusing `ModelRegistry` and `AgreementLedger`.
- **Verification:** `model_relations::tests::k3_three_model_generations_coexist_consistently_with_pinned_agreements` proves 3 model generations (`1.0.0` sale, `2.0.0` sale + rental, `3.0.0` sale + rental + metered usage) compile concurrently with distinct digests, block retirement of superseded providers while open agreements pin them, and allow retirement only after final obligations settle.

## Status of Gate `V4_G2`
All 3 work items pass unit tests (`veyndo-host`: 33/33 default, 36/36 `--features kernel`) and `clippy --all-targets -- -D warnings -W clippy::too_many_lines`. Promotion into `docs/plans/agent-commerce/progress.json` and Gate `V4_G2` await `V4_G0` (`P0_CI_GREEN_BASELINE`) and `V4_G1` closing green on `main` (strict phase order in `scripts/commerce_plan.py`).
