# Gate G1 · 7-Atom Microkernel & Wasm/Rust Ports

- **Branch:** `feature/modular-commerce-01`
- **Frozen Code Commit:** `feedd15e3969133949f70ff38d321b00d32a043e`
- **Source Tree SHA-256:** `6ad588c48f6259dad0c48f876fccc43eef41ca097333a2be58d0ee35c1b9393f`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0`

## Delivered Artifacts & Invariants

1. **7-Atom Microkernel (`crates/kernel`):** Isolated modules (`principal`, `allocation`, `valuation`, `binding`, `obligation_dag`, `ledger`, `effects`, `traits`, `wasm`, `store`, `server`). Zero shop/catalog/cart/order dependencies.
2. **Standalone & Core Migrations (`migrations/kernel/0001-kernel-atoms.sql`, `components/core/migrations/0020-kernel-atoms.sql`):** 18 forced-RLS kernel tables (+ `kernel_migrations` in standalone mode), `DEFERRABLE` double-entry conservation trigger, and append-only mutation guards.
3. **Ring-1 Unified Registry (`crates/host/src/registry.rs`, `extensions/sdk/wit/kernel-valuation.wit`):** Native Rust `ReferenceLinearValuation` and isolated Wasmtime/WIT `WasmValuationPort` (fuel + memory budgets) behind `HostPortRegistry` with `resolve_project` and `compile_model`.
4. **Empty Ring-0 Binary (`cargo build --no-default-features --bin veyndo-kernel`):** Dependency graph strictly `[veyndo, veyndo-host, veyndo-kernel]`; boots against an empty PostgreSQL 17.11 DB with 19 `kernel_*` tables only and `404` on domain routes.
5. **Real PG 17.11 & Formal Protocols:**
   - [g1-kernel-protocol.txt](file:///Users/stefanhamann/Projekte/veyndonew/docs/evidence/architecture-v3/g1-kernel-protocol.txt): `empty_host_zero_commerce_tables`, `ledger_conservation_proptest` (10,000 sequences), 32-way `concurrent_last_allocation_pg` + workerless TTL + cross-tenant RLS, `crash_after_external_dispatch_reconcile` (`A3` real child `SIGABRT` + duplicate webhook -> 1 charge & 1 attestation), and `wasm_and_rust_port_equivalence` (bit-identical math + runaway fuel trap).
   - [g1-formal-protocol.txt](file:///Users/stefanhamann/Projekte/veyndonew/docs/evidence/architecture-v3/g1-formal-protocol.txt): 74 policies, 217 Lean theorems, 0 sorry, 229,207 conformance cases, 2,054 tracked Rust modules.
