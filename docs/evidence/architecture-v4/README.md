# Architecture V4 Evidence Archive

Snapshot of the V4 planning cycle (`docs/plans/agent-commerce/progress.json` archived as [`v4-progress.json`](v4-progress.json)) before consolidating into **Masterplan V5 (One Veyndo — Unified Platform)**.

## Scope Honesty of V4 Artifacts

These files record real host-side Rust/React work built under V4 (`P0`–`P6`), alongside the concrete gaps uncovered by subsequent architecture reviews of `e14448e1`:

| File | What was built | Known limitation at archive time |
| --- | --- | --- |
| [`p0-foundation.md`](p0-foundation.md) | Digest-bound Glass audit, explicit agreement parity/strangler mode, declarative `fulfilmentMode` storefront routing | `verify.yml` `50767344342` still failed on `developer.archive` / `operations.json` drift; `legacy_only`/`dual_migration` paths remain in `src/modular_commerce.rs` |
| [`p1-capability-contracts.md`](p1-capability-contracts.md) | `CapabilityContract` schema, swap checks, dependency resolver | `App Manifest` (`extensions/services/app-storage/model/src/manifest.rs`) is not yet mapped bi-directionally; swap checks hardened on PR #579 |
| [`p2-model-composition.md`](p2-model-composition.md) | 8 lifecycle relation kinds, `derivedFrom` fix, 4,095 matrix & 286 pair/triple harness | Initial `compile_subset` dropped parameters (fixed on PR #579); end-to-end PG execution across all 286 combinations remains open |
| [`p3-functional-ui.md`](p3-functional-ui.md) | Semantic `TaskSpec`, 36-pattern library & `PatternSurfaceRenderer` | `compile_surface_plan_from_contracts()` not yet cut over on production routes; `ModularStorefrontPage.tsx` still has fallback slots/cart lines |
| [`p4-glass-studio.md`](p4-glass-studio.md) | Asset-backed Glass rendering, `glass_ops_studio.rs`, `veyndo.studio.propose` guard | `onStudioProposal` is not yet wired into `ShopDesigner` / `StudioRoutes`; Glass edits raw marked source instead of structured page documents |
| [`p5-autonomous-dev.md`](p5-autonomous-dev.md) | `autonomous_dev.rs` authoring spec, 5-role QA gate, `KnowledgeLibrary` types | Not yet connected to Visual App Studio (`components/apps/ui/admin/developer/`), `components/intelligence/`, or persistent PG/Qdrant Knowledge Graph |
| [`p6-optimization-benchmark.md`](p6-optimization-benchmark.md) | Friction ranking, experiment guardrails, 10-domain holdout, 2×100 reuse harness | `run_two_series_benchmark` uses stub logic, hardcoded QA signoffs, and 10 repeating gap templates (labeled `synthetic_reuse_mechanics` on PR #579) |

The types of `p5-autonomous-dev.md` and the holdout and benchmark harness of `p6-optimization-benchmark.md` are no longer in `crates/host`. App Studio does this work on real builds: it answers a brief, writes rules, and holds a release until five separate reviews passed (see [App Studio](../../app-studio.md)). The check of a goal specification moved to `crates/host/src/goal_spec.rs`.

`docs/evidence/architecture-v3/release-ledger.json` remains pinned to `feedd15e` (`Blocked`).
