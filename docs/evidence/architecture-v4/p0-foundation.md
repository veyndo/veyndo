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
- `native_checks (core)` (job `156561057920`): failed 11 suites:
  1. `scripts/platform.py` — `/health` host check (**fixed in PR #564 `7d54dd0c`**)
  2. `scripts/modular_commerce_surfaces_and_release.py` — `unbound export 'u.meter'` (`::` vs `.` separator in fixture/compiler)
  3. `scripts/schema_contracts.py` — `merchant.currencies.refresh` and `checkout.options` return HTTP 502 `output_contract_error`
  4. `scripts/ui_documents.py` — `checkout.options` returns `output_contract_error`
  5. `scripts/component_gallery.py` — 16 new baseline PNGs missing (`OfferBundle`, `CapacitySlot`, `EntitlementList`, `UsageMeter`, light/dark, EN/DE)
  6. `scripts/agent_evaluation.py` — 13 recordings stale for current prompts/tools/output schema + 7 negative controls missed
  7. `scripts/query_plans.py` — 3 sequential scans (`carts`, `orders` x2) and `19 of 30` snapshotted queries captured
  8. `scripts/customer_accounts.py:113` — `merchant.customer` MCP call returned `isError`
  9. `scripts/agentic_scenarios.py:225` — `BrokenBarrierError` / `preview` is `None`
  10. `scripts/providers.py:116` — `KeyError: 'preview'`
  11. `scripts/payment_providers.py:153` — `POS read never reached the controlled receipt interleaving`

Note: `docs/evidence/architecture-v3/release-ledger.json` remains pinned to `feedd15e` (`Blocked`). External PSP sandbox credentials, remote E2B cloud build sandbox credentials, and multi-IP/cloud M-L-XL load soak remain open.
