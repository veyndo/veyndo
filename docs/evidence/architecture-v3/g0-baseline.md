# Gate G0 Baseline Evidence (Phase 0)

- **Branch:** `feature/modular-commerce-01`
- **Baseline commit:** `f78ede2ebb684327d9949e573c3cb7772628d2ba`
- **Verified Phase 0 commit:** `7776a0eba41f9436c188fc8282b6a93410975985`
- **Source Tree SHA-256:** `0b480c6ce03ca65b2887d022f38f5f8988ede7c46c28fb25b303758ccf4d8166`
- **PostgreSQL:** `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0, compiled by Apple clang version 21.0.0 (clang-2100.3.34.2), 64-bit`
- **V2 Release Claim Status:** Withdrawn under [ADR-001](../../adr/0001-atomic-economy-microkernel.md) (`ReleaseStatus::Unverified`, missing gates `G1..G4`)

## Summary of Gate G0 Verification

1. **PostgreSQL Pool & Load Stability (`P0_PG_LOAD_STABILITY`)** — 3 consecutive runs (`173.35s / 171.75s / 172.4s`), 0 connection drops ([g0-load-3x-protocol.txt](g0-load-3x-protocol.txt)).
2. **Foreign-Table Triage (`P0_FOREIGN_TRIAGE`)** — All 58/58 entries triaged (47 reads, 11 writes; 20 Cat A, 32 Cat B, 6 Cat C; 0 unclassified).
3. **Fail-Closed `ReleaseLedger` & `/release/status` (`P0_RELEASE_LEDGER_HARDENING`)** — Offline + live HTTP/PG counterexamples verified ([g0-counterexamples-protocol.txt](g0-counterexamples-protocol.txt)).
4. **CI, Modular Commerce, SQLx & Schema Baseline Parity** — Clean exit 0 across `sql_prepare`, `modular_commerce_p03`, `modular_commerce_surfaces_and_release`, `schema_baseline`, `formal.py`, and `veyndo-host` (`22/22` tests).
