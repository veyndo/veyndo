# Gate G0 Baseline Evidence (Phase 0)

- **Branch:** `feature/modular-commerce-01`
- **Baseline commit:** `f78ede2ebb684327d9949e573c3cb7772628d2ba`
- **Verified Phase 0 commit:** `feedd15e3969133949f70ff38d321b00d32a043e`
- **Source Tree SHA-256:** `6ad588c48f6259dad0c48f876fccc43eef41ca097333a2be58d0ee35c1b9393f`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0, compiled by Apple clang version 21.0.0 (clang-2100.3.34.2), 64-bit`
- **V2 Release Claim Status:** Withdrawn under [ADR-001](../../adr/0001-atomic-economy-microkernel.md) (`ReleaseStatus::Unverified`, missing gates `G1..G4`)

## Summary of Gate G0 Verification

1. **PostgreSQL Pool & Load Stability (`P0_PG_LOAD_STABILITY`)** — 3 consecutive runs (`230.69s / 234.48s / 232.41s`), 0 connection drops ([g0-load-3x-protocol.txt](g0-load-3x-protocol.txt)).
2. **Foreign-Table Triage (`P0_FOREIGN_TRIAGE`)** — All 58/58 baseline entries at `f78ede2e` triaged (47 reads, 11 writes; 20 Cat A, 32 Cat B, 6 Cat C; 0 unclassified); current remaining workspace foreign accesses: `32` documented Cat-B reads (`0` Cat A, `0` Cat C, `0` writes).
3. **Fail-Closed `ReleaseLedger` & `/release/status` (`P0_RELEASE_LEDGER_HARDENING`)** — Offline + live HTTP/PG counterexamples verified ([g0-counterexamples-protocol.txt](g0-counterexamples-protocol.txt)).
4. **CI, Modular Commerce, SQLx & Schema Baseline Parity** — Clean exit 0 across `structure.py`, `sqlx_cache.py`, `schema_baseline.py` (`3094` statements), `schema_upgrade.py` (`5` checks from `72c4c865b805`), `host_process.py`, and `operation_contracts.py`.
