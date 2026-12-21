# Architecture V3 Evidence Index

Summary of reproducible evidence for Masterplan V3 (`main`) and honest tracking of what remains open after consolidating V3 (`fd460e03`) with remote V2 (`866d32ee`) in `9954bbe0` (PR #561 `9306d197`, followed by PR #562 `3f8d61b4` and PR #563 `4d5ef8ad`).

## Frozen Gate Evidence (recorded on `feedd15e`)

| Gate | Summary | Records |
| --- | --- | --- |
| G0 | PG 17.11 3x load stability (`fairnessP95Ms`: 10–11 ms), 58-item foreign access triage, fail-closed `ReleaseLedger` | [`g0-baseline.md`](g0-baseline.md) · [`g0-baseline.json`](g0-baseline.json) |
| G1 | 7-atom microkernel, empty host `veyndo-kernel`, 10k proptest, 32-way race, A3 crash recovery, Wasm/WIT | [`g1-kernel.md`](g1-kernel.md) · [`g1-kernel.json`](g1-kernel.json) |
| G2 | Algebraic model compiler, 0 model names in kernel/host, 32 Cat-B reads / 0 writes, A1/A2, 4 compositions | [`g2-model-algebra.md`](g2-model-algebra.md) · [`g2-model-algebra.json`](g2-model-algebra.json) |
| G3 | 14 EIS v1 verbs, ActionSpace, 5-channel receipt equivalence, unseen Wasm discovery & external agent | [`g3-eis.md`](g3-eis.md) · [`g3-eis.json`](g3-eis.json) |
| G4 | Glass platform, A4 browser isolation, A5 CAS rollback, replica lag fallback, cold restore, local PSP sandbox | [`g4-glass.md`](g4-glass.md) · [`g4-recovery.md`](g4-recovery.md) |
| Ledger | Pinned to `feedd15e`; `veyndo-host --release-check` intentionally returns `Blocked` on the consolidated tree | [`release-ledger.json`](release-ledger.json) |

## Consolidated `main` Verification (local PG 17.11 & CI)

- All local G1–G4 suites (`kernel_invariants.py`, `model_algebra.py`, `eis_contract_suite.py`, `recovery_and_release.py`, `glass_browser_suite.py`, `architecture_counterexamples.py`), `schema_baseline.py` (3,099 statements), `schema_upgrade.py` from `fd460e03` (5/5 checks), frontend `localization`/`architecture`/`vitest` (237 files, 1,369 tests, 75.38% lines)/`build`, full workspace + `sdks/cli` `rustfmt`/`clippy` (keeping `too-many-lines-threshold = 150`), fail-closed `PSP_WEBHOOK_SECRET` check (`503`), and overflow-safe `±300s` PSP HMAC replay-window verification (`glass_ops::psp_hmac_tests`) pass.
- On `main` (`4d5ef8ad`), all five push workflows passed (`Verify prototype`, `Publish documentation`, `Verify and publish Rust migration service`, `Production smoke`, `Publish tested local preview image`). On dispatch run `50736060628`, `admission` and `frontend` passed; fixes for `native_checks (signed)` (`/health` under `shop_domains::resolve`) and `native_checks (pooler)` (`preview_scope` without `JOIN tenants` under `TEST_SIGNED_SCOPE=1`) are included in the follow-up PR and verified on PG 17.11.
- **Uncontended 60s release-binary `normal` benchmark** ([`load-release-normal-60s.json`](load-release-normal-60s.json), `target/release/veyndo` + `target/release/veyndo-load`, `SEED_DEMO=true`, `MERCHANT_TOKEN`, `--scale 0.5`, **154.57 req/s** achieved, **0.00% errors**, `unique-order-ids` passed, `PASS within SLOs, thresholds and correctness`):

  | Endpoint | Samples | p95 ms | SLO p95 ms | p99 ms | SLO p99 ms |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | `product-list` | 1,975 | 2.4 | 50.0 | 3.8 | 100.0 |
  | `navigation-root` | 255 | 2.7 | — | 3.7 | — |
  | `navigation` | 913 | 3.1 | 40.0 | 4.4 | 80.0 |
  | `category-page` | 1,529 | 3.8 | 50.0 | 6.2 | 100.0 |
  | `product-detail` | 2,472 | 4.3 | 60.0 | 8.0 | 120.0 |
  | `merchant-products` | 21 | 4.8 | 120.0 | 6.5 | 250.0 |
  | `search` | 1,782 | 5.7 | 120.0 | 7.3 | 250.0 |
  | `cart-create` | 289 | 8.2 | — | 10.7 | — |
  | `cart-change` | 153 | 15.4 | 60.0 | 19.6 | 120.0 |
  | `merchant-overview` | 19 | 16.4 | 150.0 | 16.4 | 300.0 |
  | `cart-add` | 289 | 17.7 | 60.0 | 21.7 | 120.0 |
  | `merchant-orders` | 19 | 24.6 | 120.0 | 24.6 | 250.0 |
  | `order-place` | 136 | 25.9 | 150.0 | 31.9 | 300.0 |

  Note: At `--scale 1.0` (312 req/s from a single loopback IP `127.0.0.1`), the unmodified tenant rate limiter cleanly enforced HTTP `429` above ~200 req/s (0 business/5xx errors, `shutdown_requests_drained`). Earlier `10–11 ms` in `g0-baseline.json` measured `fairnessP95Ms`, not `order-place` endpoint latency. Also see the debug-binary 30s smoke record [`load-smoke-consolidated.json`](load-smoke-consolidated.json).

## Explicitly Open External Evidence Gaps

1. **External PSP sandbox certification** (Stripe/PayPal live sandbox credentials not configured; local `PspSandboxServer` used in `recovery_and_release.py`).
2. **External UI build sandbox** (local browser iframe `origin="null"` isolation verified; remote E2B cloud build sandbox not configured).
3. **Multi-IP / cloud M-L-XL load soak** (local release benchmark uses `builtin-demo` dataset on single-host macOS + PostgreSQL 17.11; `import` scenario skipped without `ImportRequests`).
4. **Full nightly/dispatch `verify.yml` run (`native_checks` matrix)** turning green after merging the `signed`/`pooler` fixes, and re-certifying `release-ledger.json` once external proofs complete.
