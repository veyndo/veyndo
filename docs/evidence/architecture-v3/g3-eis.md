# Gate G3 · Economic Instruction Set (EIS v1) & Dynamic ActionSpace

- **Branch:** `feature/modular-commerce-01`
- **Frozen Code Commit:** `d8c15562b83485ceffcc84749b5969da07fd79c5`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0`

## Delivered Artifacts & Invariants

1. **Universal 14-Verb EIS Dispatcher (`crates/kernel/src/eis.rs`, `src/modular_commerce.rs`, `crates/kernel/src/server.rs`):**
   - Exposes all 14 EIS v1 verbs (`inspect_project_lock`, `discover_offers`, `inspect_action_space`, `read_ledger_statement`, `reserve_allocation`, `request_quote`, `commit_agreement`, `propose_amendment`, `accept_amendment`, `submit_attestation`, `record_meter_reading`, `close_billing_period`, `approve_mandate_action`, `reconcile_effect`) across both `veyndo` and empty-host `veyndo-kernel`.
   - Enforces tenant scope (`ScopedPool` HMAC ticket via `TenantTxProvider`), mandate authority/thresholds, preconditions, idempotency, and Wasm/WIT digest pinning before every write.
   - Normalized `OperationReceipt` (`operation`, `revision`, `tenant`, `actor`, `idempotencyKey`, `affectedIds`, `events`, `externalStatus`, `nextActions`, `result`) across HTTP, SDKs, CLI, and MCP.
2. **Deterministic ActionSpace Compiler (`crates/kernel/src/eis.rs`, `crates/host/src/action_space.rs`):**
   - Computes executable actions, unmet DAG preconditions (`blockedActions` omitting terminal `Satisfied`/`Cancelled` nodes), dynamic Wasm port schemas (`eis.port.*`), and risk/confirmation metadata directly from live `ProjectLock`, `ModelLock`, mandates, obligations, and pools.
3. **Thin EIS Projections (`scripts/sdks/{python,rust,typescript}.py`, `sdks/cli/src/eis.rs`, `src/mcp{,/protocol}.rs`):**
   - Generated `EisClient` in Python (`veyndo_sdk.eis`), TypeScript (`src/eis.ts`), Rust (`veyndo_sdk::eis`), CLI (`veyndo eis ...`), and dynamic MCP tools (`eis.*`, `eis.port.*`) with client-side JSON schema validation (`discover_and_execute`).
4. **Real PostgreSQL 17.11 Verification (`scripts/testing/eis_contract_suite.py`):**
   - [g3-eis-protocol.txt](g3-eis-protocol.txt) & [g3-eis.json](g3-eis.json): `zero_catchall_and_100pct_resolution` (`14/14` verbs on `veyndo` and `veyndo-kernel`), `cross_channel_receipt_equivalence` across HTTP / TypeScript SDK / CLI / MCP / Python SDK, `unknown_wasm_module_auto_discoverable` (`eis.port.holdout_g3_wasm_1_0_0`, `7050` minor units), and all 4 orthogonal reference compositions (`dtc-retail`, `external-equipment-fleet`, `b2b-rfq-framework`, `holdout-escrow-wasm`) executed purely via EIS.
   - [g3-ext-agent-protocol.txt](g3-ext-agent-protocol.txt): Context-limited external agent (`e7a780b0-ec75-4e00-b6a8-9dce1aafe774`) dynamically discovered and completed unseen foreign Wasm model `acoustic-calibration-service@1.0.0` (`5380` minor units, DAG obligations `satisfied,satisfied`, billing period closed, `USD: 0` conserved ledger) using only `EIS_REFERENCE.md`, `target.json`, and `veyndo_sdk`.
