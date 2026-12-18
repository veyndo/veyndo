# Gate G2 · Algebraic Model Compiler & DTC Retail Userland Demotion

- **Branch:** `feature/modular-commerce-01`
- **Frozen Code Commit:** `85106e1590eb2e26285d3d5c2e9fb544043944fc`
- **Source Tree SHA-256:** `2629e1687a73d94d5a64d7f65bd10eac399aa8adb96cf72af359f5b9aa6ae0f3`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0`

## Delivered Artifacts & Invariants

1. **Algebraic Model Compiler (`crates/kernel/src/algebra.rs`, `crates/host/src/composition.rs`, `crates/host/src/profile.rs`):**
   - Typed parameters with explicit units (`Money`, `Duration`, `Quantity`, `Percentage`, `ResourceRef`, `PrincipalRole`), fail-closed unit mismatch rejection, and unbound export detection.
   - Disjoint graph union with isolated namespaces for twice-embedded identical submodels and explicit shared-node bindings.
   - Canonical `ModelLock` digest sensitivity over parameters, units, DAG edges, and recursive provider digests; declarative JSON profile loading via `EMBEDDED_PROFILES` (`profiles/dtc-retail/profile.json` + `crates/host/profiles/*.json`) with zero runtime business-model branches in `crates/kernel` or `crates/host`.
2. **Immutable Binding & Versioning (`crates/kernel/src/store.rs`, `crates/kernel/src/binding.rs`):**
   - Immutable `publish_model`, `publish_offer`, `create_quote`, `commit_agreement`, `propose_amendment` / `accept_amendment`, and `close_billing_period` (`usage_units` metered evaluation without double billing).
   - Running agreements, open refunds, and open metered periods remain bound to pinned `ModelLock` + provider digests across upgrades, provider deactivation/retire checks, and process restarts (**A2**).
3. **Shop Demotion to Userland & Zero Unauthorized Foreign Access (`components/checkout/src/domain/draft_selection.rs`, `components/orders/src/ports.rs`, `src/ports/orders_kernel.rs`, `src/modular_commerce.rs`):**
   - `DraftSelection::from_cart_and_order` adapts userland checkout selections to Ring-0 `request_quote` + `commit_agreement`.
   - `OrderKernelProjection` / `KernelOrderAdapter` rebuild order state, obligation DAG, and balanced double-entry ledger accounts purely from Ring-0 kernel tables (`GET /api/merchant/orders/{id}/projection`).
   - Workspace-wide unauthorized foreign table accesses eliminated (`0` Category A, `0` Category C, `0` foreign writes; `32` documented Category-B read views).
4. **Real PostgreSQL 17.11 & Regression Protocols:**
   - [g2-algebra-protocol.txt](g2-algebra-protocol.txt) & [g2-model-algebra.json](g2-model-algebra.json): `parameter_and_unit_digest_sensitivity`, `double_submodel_and_unknown_wasm_plugin` (**A1**), `upgrade_and_restart_preserves_running_agreements` (**A2**), all 4 orthogonal E2E compositions (`profiles/dtc-retail` incl. partial delivery & return, external equipment fleet without shop/catalog, B2B RFQ w/ mandate ceiling & close-once, holdout model + foreign Wasm w/ 0 kernel/host patches), and full HTTP DTC strangler + `modular_commerce_p03` regression.
