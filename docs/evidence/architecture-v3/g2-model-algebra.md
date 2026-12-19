# Gate G2 · Algebraic Model Compiler & DTC Retail Userland Demotion

- **Branch:** `feature/modular-commerce-01`
- **Frozen Code Commit:** `feedd15e3969133949f70ff38d321b00d32a043e`
- **Source Tree SHA-256:** `6ad588c48f6259dad0c48f876fccc43eef41ca097333a2be58d0ee35c1b9393f`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0`

## Delivered Artifacts & Invariants

1. **Algebraic Model Compiler (`crates/kernel/src/algebra.rs`, `crates/host/src/composition.rs`, `crates/host/src/profile.rs`):**
   - Typed parameters with explicit units (`Money`, `Duration`, `Quantity`, `Percentage`, `ResourceRef`, `PrincipalRole`), fail-closed unit mismatch rejection, and unbound export detection.
   - Disjoint graph union with isolated namespaces for twice-embedded identical submodels and explicit shared-node bindings.
   - Canonical deterministic `ModelLock` digests across all 4 orthogonal reference compositions (`dtc_retail`: `09b8f0c47e949733bf32c4007e709a77eb627723633b0715d6586731d31d2d15`, `equipment_fleet`: `7a9300d1602b3aab0b138a8309f0a10f93162309d0670626c7da46bd7cb6b0fd`, `b2b_rfq`: `0a340f0118e7fe8e3cf7158bd1c4a5d3b310692d7558d404f2d4bc2dd7ebb9e1`, `holdout`: `d80ead7c907fb2c40cabb34f489f56cf9f0f59bdbb5b96d49cd9fe87e779159e`) under compiled `ProjectLock` (`e8a8e244adfdaa912e2db9e4ee0c30c7726247a464235539d0aef3bf8301acdc`).
2. **Immutable Binding, Order-Scoped Projections & Versioning (`crates/kernel/src/store.rs`, `crates/kernel/src/binding.rs`, `src/ports/orders_kernel.rs`):**
   - Immutable `publish_model`, `publish_offer`, `create_quote`, `commit_agreement`, `propose_amendment` / `accept_amendment`, and `close_billing_period` (`usage_units` metered evaluation without double billing).
   - Running agreements, open refunds, and open metered periods remain bound to pinned `ModelLock` + provider digests across upgrades, provider deactivation/retire checks, and process restarts (**A2**).
   - `read_ledger_accounts_in_conn` scopes queries cleanly to ledger accounts referenced by that agreement's transactions (`Some(&agreement.id)` in `load_projection_in_conn`).
3. **Shop Demotion to Userland & Zero Unauthorized Foreign Access (`components/checkout/src/domain/draft_selection.rs`, `components/orders/src/ports.rs`, `src/modular_commerce.rs`):**
   - `DraftSelection::from_cart_and_order` adapts userland checkout selections (supporting integer/string `money.minor`) and resolves model locks data-driven via `resolve_checkout_model_lock` with zero model-name branches in `crates/kernel` or `crates/host`.
   - `OrderKernelProjection` / `KernelOrderAdapter` rebuild order state, obligation DAG, and order-scoped double-entry ledger accounts purely from Ring-0 kernel tables (`GET /api/merchant/orders/{id}/projection`).
   - Workspace-wide unauthorized foreign table accesses eliminated (`0` Category A, `0` Category C, `0` foreign writes; `32` documented Category-B read views).
4. **Real PostgreSQL 17.11 & Regression Protocols:**
   - [g2-algebra-protocol.txt](g2-algebra-protocol.txt) & [g2-model-algebra.json](g2-model-algebra.json): `parameter_and_unit_digest_sensitivity`, `double_submodel_and_unknown_wasm_plugin` (**A1**), `upgrade_and_restart_preserves_running_agreements` (**A2**), all 4 orthogonal E2E compositions, and full HTTP DTC strangler (`orderId: 40640aa526864ea787999748a6d0ec7e`) + `modular_commerce_p03` regression.
