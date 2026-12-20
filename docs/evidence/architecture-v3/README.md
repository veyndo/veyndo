# Architecture V3 Evidence Index

Summary of reproducible evidence for Masterplan V3 (`feature/modular-commerce-01`) and honest tracking of what remains open after consolidating V3 (`fd460e03`) with remote V2 (`866d32ee`) in `9954bbe0`.

## Frozen Gate Evidence (recorded on `feedd15e`)

| Gate | Summary | Records |
| --- | --- | --- |
| G0 | PG 17.11 3x load stability (`fairnessP95Ms`: 10–11 ms), 58-item foreign access triage, fail-closed `ReleaseLedger` | [`g0-baseline.md`](g0-baseline.md) · [`g0-baseline.json`](g0-baseline.json) |
| G1 | 7-atom microkernel, empty host `veyndo-kernel`, 10k proptest, 32-way race, A3 crash recovery, Wasm/WIT | [`g1-kernel.md`](g1-kernel.md) · [`g1-kernel.json`](g1-kernel.json) |
| G2 | Algebraic model compiler, 0 model names in kernel/host, 32 Cat-B reads / 0 writes, A1/A2, 4 compositions | [`g2-model-algebra.md`](g2-model-algebra.md) · [`g2-model-algebra.json`](g2-model-algebra.json) |
| G3 | 14 EIS v1 verbs, ActionSpace, 5-channel receipt equivalence, unseen Wasm discovery & external agent | [`g3-eis.md`](g3-eis.md) · [`g3-eis.json`](g3-eis.json) |
| G4 | Glass platform, A4 browser isolation, A5 CAS rollback, replica lag fallback, cold restore, local PSP sandbox | [`g4-glass.md`](g4-glass.md) · [`g4-recovery.md`](g4-recovery.md) |
| Ledger | Pinned to `feedd15e`; `veyndo-host --release-check` intentionally returns `Blocked` on the consolidated tree | [`release-ledger.json`](release-ledger.json) |

## Consolidated Branch Verification (local PG 17.11, debug binary)

- All local G1–G4 suites (`kernel_invariants.py`, `model_algebra.py`, `eis_contract_suite.py`, `recovery_and_release.py`, `glass_browser_suite.py`, `architecture_counterexamples.py`), `schema_baseline.py` (3,099 statements), `schema_upgrade.py` from `fd460e03` (5/5 checks), frontend `localization`/`architecture`/`vitest` (237 files, 1,368 tests)/`build`, and fail-closed `PSP_WEBHOOK_SECRET` check (`503`) pass.
- **Uncontended 30s `veyndo-load` smoke** ([`load-smoke-consolidated.json`](load-smoke-consolidated.json), `SEED_DEMO=true`, 33.27 req/s achieved, 0.00% errors, `unique-order-ids` passed):

  | Endpoint | Samples | p95 ms | SLO p95 ms | p99 ms | SLO p99 ms |
  | --- | ---: | ---: | ---: | ---: | ---: |
  | `navigation` | 103 | 9.0 | 40.0 | 13.1 | 80.0 |
  | `navigation-root` | 33 | 10.7 | — | 11.8 | — |
  | `product-list` | 192 | 8.6 | 50.0 | 19.4 | 100.0 |
  | `category-page` | 165 | 14.5 | 50.0 | 23.1 | 100.0 |
  | `search` | 146 | 13.1 | 120.0 | 15.3 | 250.0 |
  | `product-detail` | 252 | 18.5 | 60.0 | 23.3 | 120.0 |
  | `cart-create` | 107 | 19.4 | — | 21.2 | — |
  | `cart-change` | 59 | 26.3 | 60.0 | 29.8 | 120.0 |
  | `cart-add` | 107 | 31.4 | 60.0 | 32.9 | 120.0 |
  | `order-place` | 48 | 38.6 | 150.0 | 46.0 | 300.0 |

  Note: Earlier `10–11 ms` in `g0-baseline.json` measured `fairnessP95Ms`, not `order-place` endpoint latency.

## Explicitly Open External Evidence Gaps

1. **External PSP sandbox certification** (Stripe/PayPal live sandbox credentials not configured; local `PspSandboxServer` used in `recovery_and_release.py`).
2. **External UI build sandbox** (local browser iframe `origin="null"` isolation verified; remote E2B cloud build sandbox not configured).
3. **Full release-binary sustained load soak** (current consolidated JSON uses a debug binary and `builtin-demo` dataset).
4. **Green GitHub Actions `verify.yml` run** and PR merge to `main`, followed by re-certifying `release-ledger.json`.
