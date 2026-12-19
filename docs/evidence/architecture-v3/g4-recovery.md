# Gate G4 · Recovery, Handover, PSP Sandbox & Production Hardening

- **Commit**: `feedd15e3969133949f70ff38d321b00d32a043e`
- **PostgreSQL**: `PostgreSQL 17.11 (Homebrew) on aarch64-apple-darwin27.0.0, compiled by Apple clang version 21.0.0 (clang-2100.3.34.2), 64-bit`
- **A5 Locked Edit / CAS Race / Rollback**: `casRaceStatuses=[200, 409]`, `agreementIntact=9f99858e-e146-4573-805b-fa2b40d6c3de`
- **PSP Sandbox (`effect.psp`) + OTel**: `dispatches=2`, `reconciles=1`, `spoofStatus=401`, `conservedNetEur=0`, `spans=5` (PII redacted)
- **Handover + LLM-Free Runtime**: `bundleDigest=895c15a28d3e8244...`, `targetAgreementId=fa4e8a0b-9dc4-4f7c-a9c4-d43760810d02` (`requiresRuntimeLlm=false`)
- **Cold `pg_dump`/`pg_restore` Replay**: `2 -> 2` agreements (0 duplicates)
- **Streaming Replica Lag Routing & Drain**: `lowLag -> replica (reads=1)`, `pausedWAL(lagMs=504 >= 500) -> primary (fallback=lag)`, `resumed -> replica (reads=6)`, `SIGINT exit=0`
- **Load Benchmark (`veyndo-load`)**: `p50=35.36ms`, `p95=43.06ms`, `p99=43.06ms` (Phase 0 fairness p95=10ms), correctness=`True`
