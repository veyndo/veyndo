# Masterplan V4 · P0 Foundation Evidence (21 December 2026)

Baseline: `main` at `4d5ef8ad` (PR #564 `7d54dd0c` merged `/health` host-check and RLS `preview_scope` fixes).

## Verified P0 Work Items (3 of 4)

### 1. `P0_HONEST_GLASS_AUDIT`
- **Implementation:** `crates/host/src/glass.rs`, `src/glass_ops.rs`
- **Change:** Removed hardcoded `passed: true` and `axe_violations: 0` from `pick_direction_tokens`. New and SDK-upgraded bundles emit `status: "unverified_static"`, `passed: false`, `axe_violations: null`, and `artifact_digest` bound to the computed bundle digest. Added `attach_verified_browser_audit(bundle, measured_digest, axe_violations, findings)` which rejects stale/mismatched digests. `src/glass_ops.rs` forwards `auditStatus` and `auditArtifactDigest` into build-run `checks`.
- **Verification:** `cargo test --offline --locked -p veyndo-host --lib` — **26/26 passed** (`glass::tests::hostile_generated_ui_is_rejected_and_locked_regions_survive_sdk_upgrade` verifies unverified default, stale-digest rejection, matching-digest pass/fail, and reset on SDK upgrade).

### 2. `P0_AGREEMENT_PARITY_AND_STRANGLER`
- **Implementation:** `src/modular_commerce.rs` (`agreement_parity_response`, `get_agreement`)
- **Change:** Replaces silent merging of legacy `business_model_agreements` and Ring-0 `AgreementProjection` with explicit `authority` (`"dual_migration"` | `"legacy_only"` | `"kernel"`) and `parity` (`{ matches, mismatches }`) comparing `modelId`/`model_lock_id`, `compiledDigest`/`model_lock_digest`, and case-normalized `status`/`state`. Existing response fields stay intact during migration; full legacy write-path removal remains tracked under A1.
- **Verification:** `cargo test --offline --locked -p veyndo --bin veyndo strangler_tests` — **3/3 passed** (covers `legacy_only`, `kernel`, matching dual, and 3-field drift detection).

### 3. `P0_DECLARATIVE_STOREFRONT_ROUTING`
- **Implementation:** `crates/host/profiles/rental.json`, `crates/host/profiles/combined-messdienst.json`, `src/modular_commerce.rs` (`storefront_models_http`), `frontend/src/storefront/shell/ModularStorefrontPage.tsx`
- **Change:** Declared `"parameters": { "allocationMode": "time_window", "fulfilmentMode": "loan_and_return" }` in `rental.json` and `combined-messdienst.json` (matching `profiles/dtc-retail/profile.json`), exposed `capabilities` and `parameters` from `/store-api/commerce/models`, and removed hardcoded `profile === "rental" || profile === "combined-messdienst"` branches in `ModularStorefrontPage.tsx`.
- **Verification:**
  - `cargo test --offline --locked -p veyndo --bin veyndo strangler_tests` (`rental_and_combined_profiles_declare_loan_and_return_parameter`) — **3/3 passed**
  - `npm --prefix frontend run format:check`, `localization` (7,280 keys), `architecture` (1,259 modules), `tsc --noEmit`, and `vitest run tests/unit/modular-commerce.test.tsx` (5/5 passed)

## Open Item for Gate `V4_G0`: `P0_CI_GREEN_BASELINE`

On `verify.yml` dispatch run `50736060628` (`4d5ef8ad`):
- `admission`: **SUCCESS**
- `frontend`: **SUCCESS**
- `native_checks (signed)`: failed on `/health` host check (**fixed in PR #564 `7d54dd0c`**)
- `native_checks (pooler)`: failed on `completed_work` `JOIN tenants` under `TEST_SIGNED_SCOPE=1` (**fixed in PR #564 `7d54dd0c`**)
- `native_checks (core)` (job `156561057920`): failed 11 suites (all local root causes fixed; awaiting Linux CI run for gallery PNG baselines and full `query_plans.py` snapshot):
  1. `scripts/platform.py` — `/health` host check (**fixed in PR #564 `7d54dd0c`**, 23/23 local pass)
  2. `scripts/modular_commerce_surfaces_and_release.py` — `u.meter` -> `u::meter` namespace separator and honest `409 Blocked` / CLI exit `7` check (**fixed**, 6/6 local pass)
  3. `scripts/schema_contracts.py` — `checkout_options.countries` and `currency_result.currencies` output schemas in `src/capabilities/outputs.rs`, contracts + SDKs + catalog regenerated (**fixed**, 525 routes / 260 tools local pass)
  4. `scripts/ui_documents.py` — same `outputs.rs` fix (**fixed**, 6/6 local pass)
  5. `scripts/component_gallery.py` — 16 new baseline PNGs missing (`OfferBundle`, `CapacitySlot`, `EntitlementList`, `UsageMeter`, light/dark, EN/DE); `.github/workflows/verify.yml` now uploads `artifacts/component-gallery/*.png` for review and commit on Linux CI
  6. `scripts/agent_evaluation.py` — 13 authored recordings drifted after V3 added 7 `commerce.eis.*` read tools to `merchant-planner@6`; refreshed recordings + controls and updated `evaluations/baseline.json` (**fixed**, 17/17 scenarios, score 99.35, 8/8 controls detected, 0 violations)
  7. `scripts/query_plans.py` — `order_list.rs` now narrows legacy missing-email orders via `order_without_email` instead of scanning `carts`; forward migration `components/orders/migrations/0024-orders-state-index.sql` (`order_state_page`) removes the `orders` sequential scan for `studio.orders.state` (`fixtures/schema/reference.sql` updated); `allowedSequentialScans` moved to `studio.overview:d3cae6ed905ab502` (same `order_projection_state` rebuild fallback after `85106e15` removed the `learning` CTE); `--self-test` passes, full Docker `auto_explain` snapshot refresh pending CI
  8. `scripts/customer_accounts.py` — `party_result.id` schema -> `["string","null"]` in `src/capabilities/outputs.rs` (**fixed**, 17/17 local pass)
  9. `scripts/agentic_scenarios.py` — `DB_POOL_MAX='4'` for `(pool_max / 2)` worker permit cap, `purchase_products.rs:91` lock filter, and non-locking `store::get` for `merchant.run.status`/`merchant.run.explain` in `components/intelligence/src/{store,service}/agent_runs.rs` so read-only status polls cannot stall behind a fenced checkout waiting on a stock lock (**fixed**, 100% local pass in 15.49s)
  10. `scripts/providers.py` — all 49 provider/read-tool trace checks passed locally after `outputs.rs` fix (requires `users` suite ahead of it for `.run/users-state.json`)
  11. `scripts/payment_providers.py` — `scripts/testing/payment_snapshot.py` query filter updated for refactored `attempts::status()` (**fixed**, 17/17 local pass)

Note: `docs/evidence/architecture-v3/release-ledger.json` remains pinned to `feedd15e` (`Blocked`). External PSP sandbox credentials, remote E2B cloud build sandbox credentials, and multi-IP/cloud M-L-XL load soak remain open.
