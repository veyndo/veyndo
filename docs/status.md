# Current status: what is live and tested

This page says what the current release is, what was verified for it, what runs in
the hosted pilot and what is still open. It is kept short on purpose: the dated
observations of earlier releases are in the [changelog](../CHANGELOG.md), in
[`docs/evidence/`](evidence/) and in Git history. The [release notes](current-release.md)
describe what changed.

| You want to know | Go to |
| --- | --- |
| The idea and where to begin | [Start here](start-here.md) |
| How the parts fit together | [Component architecture](architecture.md) · [One shop, composable parts](one-shop-components.md) |
| Masterplan V4 & V3 archive | [Masterplan V4](plans/agent-commerce/MASTERPLAN.md) · [V4 P0 evidence](evidence/architecture-v4/p0-foundation.md) · [V3 archive](evidence/architecture-v3/README.md) |
| What changed in this release | [Release notes](current-release.md) |
| Which page owns a topic | [Handbook index](README.md) |

Updated 21 December 2026.

## Release state

Branch `main` carries the **consolidated Masterplan V3 architecture**
(PR #561 `9306d197`, merging local V3 `fd460e03` with remote V2 `866d32ee` in
`9954bbe0` while preserving both histories on `backup/v3-local-fd460e03` and
`backup/v2-remote-866d32ee`), followed by PR #562 (`3f8d61b4`: documentation
links, Prettier formatting, component gallery, `orders` UI coverage test, and
60s release-binary `normal` benchmark), PR #563 (`4d5ef8ad`: full workspace and
`sdks/cli` `rustfmt`/`clippy` cleanup keeping `too-many-lines-threshold = 150`,
overflow-safe `±300s` PSP HMAC replay-window hardening, and `psp_hmac_tests`),
and PR #564 (`7d54dd0c`: `/health` host-resolution order and forced-RLS
`preview_scope` fixes).

[PR #565](https://github.com/veyndo/veyndo/pull/565) merged the first three P0 changes. [PR #566](https://github.com/veyndo/veyndo/pull/566) followed with integration fixes and an order state index. The [browser comparison](https://veyndo.github.io/veyndo/#platform) uses fixtures. The [test record](evidence/architecture-v4/p0-foundation.md) distinguishes local retests from full CI acceptance.

Active roadmap pivoted to **[Masterplan V4](plans/agent-commerce/MASTERPLAN.md)**
(`P0`–`P6`: autonomous model synthesis, functional & creative UI generation,
autonomous module authoring, and closed-loop optimization; no new hardcoded
business models). All implementation modules and unit-test evidence for `P0`–`P6`
are now merged on `main` (PRs #565–#576: [`p0-foundation.md`](evidence/architecture-v4/p0-foundation.md),
[`p1-capability-contracts.md`](evidence/architecture-v4/p1-capability-contracts.md),
[`p2-model-composition.md`](evidence/architecture-v4/p2-model-composition.md)
with the `derivedFrom` fix restoring `4,095 / 4,095` compilations and
`286 / 286` lifecycles, [`p3-functional-ui.md`](evidence/architecture-v4/p3-functional-ui.md),
[`p4-glass-studio.md`](evidence/architecture-v4/p4-glass-studio.md) with the
upgraded Glass renderer and `TrustedHostShell` handoff,
[`p5-autonomous-dev.md`](evidence/architecture-v4/p5-autonomous-dev.md), and
[`p6-optimization-benchmark.md`](evidence/architecture-v4/p6-optimization-benchmark.md)).
In `docs/plans/agent-commerce/progress.json`, 3 of 4 `P0` items are promoted
while `P1`–`P6` await `V4_G0` (full `verify.yml` CI green on `main`).

The 5/5 local V3 gates (`G0`–`G4`, `A1`–`A5`) remain archived under
[`docs/evidence/architecture-v3/`](evidence/architecture-v3/README.md)
(`v3-progress.json`);
[`docs/evidence/architecture-v3/release-ledger.json`](evidence/architecture-v3/release-ledger.json)
remains pinned to `feedd15e` so `veyndo-host --release-check` honestly reports
**`Blocked`** (`stale sourceTreeSha`) until full GitHub CI and the external
proof gaps below are closed. Layer 2A and Layer 2B remain paused.

## Platform at a glance

- **7-atom microkernel & empty host.** `crates/kernel` owns 18 `kernel_*` tables
  (`core/0020-kernel-atoms.sql`) with zero model-name branches; `crates/host`
  compiles declarative models, `ActionSpace`, and signed Glass artifacts
  (`studio/0021-glass-artifacts.sql`). A Glass version goes live only with a
  signed browser audit of its digest (`studio/0025-glass-browser-audits.sql`).
- **One core, 22 components.** `components.json` declares 22 components with
  1,706 Rust sources and 241 tables, 127 declared dependencies, 0 mutual crate
  pairs, 32 documented read-only Category-B foreign table accesses, and 0 foreign
  writes. `scripts/components.py` rejects silent read-to-write escalations.
- **Checked queries & forward migrations.** 1,876 queries are checked at compile
  time from `.sqlx/` against PostgreSQL 17.11 (64 migrations through
  `pricing/0022-immutable-ratings.sql` and
  `core/0023-conditional-scope-grants.sql`, 3,099 schema statements in
  `fixtures/schema/reference.sql`).
- **APIs, EIS v1 & SDKs.** 566 static route/method pairs, 422 explicit API
  route rights (0 wildcard fallbacks), 14 universal EIS v1 verbs, 260 typed
  native operations, and 76 generated SDK files (TypeScript, Python, Rust).
- **Consolidated V2 hardening.** Immutable sealed usage ratings with advisory
  locks (`metering.rs`), conditional subset scope grants (`0023`), sweep-line
  peak occupancy (`inventory/allocations.rs`), deadlock-safe sales fold ordering
  (`catalog/store/listing.rs`), panic-safe payment cart guards (`order_ledger.rs`),
  fail-closed API v1 replay encryption (`src/api_v1/replay.rs`), `/health` outside
  auth/route gating (`src/routes.rs`), and `process_includes(...)` minimal-build
  guards (`outbox/retention.rs`, `store/process.rs`).
- **Fail-closed Glass & PSP secrets.** `src/glass_ops.rs` rejects missing or empty
  `PLATFORM_SECRET_KEY` and `PSP_WEBHOOK_SECRET` with HTTP `503` (verified by
  negative control even with the legacy hardcoded HMAC) and enforces an
  overflow-safe `±300s` replay window via `now_secs.abs_diff(ts_val) > 300`
  (HTTP `401`, covered by `glass_ops::psp_hmac_tests`).
- **Signed-scope RLS & health host checks.** `src/routes.rs` keeps `/health`
  outside auth/route gating while placing it under `shop_domains::resolve` so
  mismatched `Host`/`x-tenant` (`400`) and unknown shop hosts (`404`) fail
  closed; `veyndo_core::store::environments::preview_scope` lets
  `work_tasks::completed_work` read `shop_environments` without joining parent
  `tenants` under forced RLS.
- **Exact money & proofs.** Prices and ledger entries operate in exact integer
  minor units with deferred PostgreSQL conservation triggers; 74 Lean commerce
  rules bind domain logic ([proof coverage](proof-coverage.md),
  [domain inventory](formal-coverage.md)).
- **Frontend.** 1,259 modules, 7,280 EN/DE/FR/ES localization keys, 237 Vitest
  suites (1,369 tests), `tsc --noEmit` + three Vite builds.

## Verified locally on the consolidated branch

- **Structure, boundaries & CI admission:** `scripts/components.py` (incl.
  write-escalation negative controls), `scripts/testing/workspace_boundaries.py`,
  `scripts/commerce_plan.py check`, `scripts/testing/commerce_plan_test.py`,
  `scripts/testing/documentation_hygiene.py`, `scripts/testing/source_inventory.py`,
  `scripts/module_contracts.py`, `scripts/api_catalogue.py`,
  `scripts/testing/image_context.py`, `test_ci_scope.py`, `test_ci_gate.py`,
  `tooling_tests.py`, `test_parallel_check.py`, `test_integration_partitions.py`,
  `test_partition_coverage.py`, `nightly_alarm.py self-test`.
- **Frontend:** `format:check`, `localization`, `architecture`, `test:coverage`
  (237/237 files, 1,369/1,369 tests, 75.38% lines), `coverage_report.py --frontend-only`
  (all component floors green), `build` (`dist/`, `dist/mcp/`, `dist/gallery/`).
- **Rust & PostgreSQL 17.11:** `cargo build --offline --workspace --bins`,
  `schema_baseline.py` (3,099 statements), `schema_upgrade.py` from `fd460e03`
  (5/5 checks incl. side-by-side serving), `veyndo-host` (26/26),
  `veyndo-inventory` (7/7), `veyndo-pricing` (62/62), `veyndo-kernel` (7/7 +
  10,000 proptest sequences).
- **V3 gates & hardening:** `kernel_invariants.py` (G1), `model_algebra.py`
  (G2 + 11 P0.3 checks), `eis_contract_suite.py` (G3), `recovery_and_release.py`
  (G4 incl. SIGABRT PG lease recovery, A5 CAS rollback, OTel PII scrubbing,
  streaming replica lag fallback, cold `pg_dump` restore), `glass_browser_suite.py`
  (G4/A4, 0 axe violations), `architecture_counterexamples.py` (11 offline checks),
  and fail-closed `PSP_WEBHOOK_SECRET` negative control (`503`).
- **60s release-binary `normal` benchmark** ([`load-release-normal-60s.json`](evidence/architecture-v3/load-release-normal-60s.json),
  `target/release/veyndo` + `veyndo-load`, `--scale 0.5`, local PG 17.11,
  `SEED_DEMO=true` + `MERCHANT_TOKEN`, 154.57 req/s achieved, 0.00% errors,
  `PASS within SLOs, thresholds and correctness`): `product-list` p95 2.4 ms /
  50 ms, `navigation` 3.1 ms / 40 ms, `category-page` 3.8 ms / 50 ms,
  `product-detail` 4.3 ms / 60 ms, `merchant-products` 4.8 ms / 120 ms, `search`
  5.7 ms / 120 ms, `cart-add` 17.7 ms / 60 ms, `order-place` **25.9 ms / 150 ms**
  (136 samples, p99 31.9 ms / 300 ms). Earlier 30s debug smoke:
  [`load-smoke-consolidated.json`](evidence/architecture-v3/load-smoke-consolidated.json).

## Open before release certification & Layer 2A/2B

- **Full nightly/dispatch `verify.yml` (`native_checks` matrix):** `main`
  (`4d5ef8ad`) passed all five push workflows. On dispatch run `50736060628`,
  `admission` and `frontend` passed; `signed` (`/health` host mismatch) and
  `pooler` (`completed_work` `JOIN tenants` under `TEST_SIGNED_SCOPE=1`) were
  fixed in PR #564 (`7d54dd0c`). In `native_checks (core)` (job `156561057920`),
  `platform.py` is covered by PR #564 and 10 remaining suites are catalogued in
  [`p0-foundation.md`](evidence/architecture-v4/p0-foundation.md)
  (`modular_commerce_surfaces_and_release`, `schema_contracts`, `ui_documents`,
  `component_gallery`, `agent_evaluation`, `query_plans`, `customer_accounts`,
  `agentic_scenarios`, `providers`, `payment_providers`).
- **External PSP sandbox certification:** No live Stripe/PayPal sandbox
  credentials are present in this environment. `effect.psp` runs through the payment
  ledger: `payment_providers` proves capture and refund against a local provider
  fixture, `recovery_and_release.py` that nothing is confirmed without a provider.
- **External UI build sandbox:** Glass experiences are built in a local container
  without network and measured in Chromium before release
  ([guide](glass-experiences.md)). Execution in a remote E2B sandbox requires
  external credentials and is not implemented. A complete installation starts its own
  page verifier; the hosted shop needs that container and `GLASS_QA_SIGNING_KEY`
  before new versions can go live there.
- **Cloud M-L-XL load soak:** Several source addresses are covered on one machine
  ([limits per client](capacity.md#limits-per-client-measured-from-eight-addresses)):
  stock, orders and per-client limits hold, the hot-SKU run misses its error rate at the
  default shop concurrency. Runs on cloud hardware, with real network latency and the
  M, L and XL datasets are open; `import` scenario needs `ImportRequests`.
- **Re-certify `release-ledger.json`:** Update once full CI and external evidence
  gaps are closed; keep `veyndo-host --release-check` fail-closed until then.

## Hosted pilot (earlier release)

Until go-live, the hosted Lumen pilot on Northflank runs the **earlier release**.
Its recorded journeys keep their dates and scope and are not evidence for the
consolidated V3 branch:

| Area | Record |
| --- | --- |
| Separately hosted services composed into one shop, recovery and load | [Composed release rehearsal, 10 November](evidence/composed-release-rehearsal-2026-11-10.md) |
| Roadmap stages 1 to 3, proof coverage, sovereign AI, trade network, signed offers, experiments, autopilot, shop twin, attack test | [Stages 1–3](evidence/stages-1-3-completion-2026-11-18.md) and the linked records of 18 November |
| PayPal Sandbox purchases and refunds through Shopware Payments | [Provider acceptance](shopware-payments-acceptance.md) |
| Separately hosted components and app storage | [Component hosting, 5 November](evidence/component-hosting-2026-11-05.md), [app storage](evidence/app-storage-component-2026-11-05.md) |
| Earlier releases up to 21 October | [Release history](evidence/release-history-through-2026-10-21.md) |

## Status by area

| Area | Owner guide | Known limits |
| --- | --- | --- |
| Microkernel, EIS v1 & Glass | [Masterplan V3](plans/agent-commerce/MASTERPLAN.md) | External PSP & E2B build sandboxes still require credentials |
| Catalogue, stock and categories | [Product management](product-management.md) | Bounded category navigation; no product streams or CMS layouts |
| Cart, checkout and orders | [Checkout](checkout.md), [merchant operations](merchant-operations.md) | One payment transaction per order |
| Payments | [Payments](payments.md), [provider API](payment-provider-api.md) | Kernel effects use the payment ledger; external PSP certification open |
| Fraud and risk | [Fraud and risk](risk.md) | Local contract fixtures only; no bundled fraud service |
| Currencies, taxes and countries | [Currencies](currencies.md), [international commerce](international-commerce.md) | Merchant-entered tax configuration; no external tax services |
| B2B, EDI, POS, marketplaces | [B2B](b2b-commerce.md), [EDI](edi.md), [POS](pos.md), [marketplaces](marketplaces.md) | Live seller accounts and EDI networks are not certified |
| Order exchange (onX) | [onX](onx.md) | onX 1.0.0 draft; four tools unimplemented |
| Rules and flows | [Rules and flows](automation.md) | 108 of 114 catalogued condition types are bound |
| APIs and SDKs | [SDKs](sdks.md), [GraphQL](graphql.md) | GraphQL has no subscriptions or persisted queries |
| Intelligence and agents | [How the intelligence layer works](cognitive-commerce.md), [AI workspace](agentic-workspace.md) | Layer 2A/2B paused until CI and external proofs close |
| Security and tenancy | [Security](security.md), [tenant isolation](tenant-isolation.md) | Database administrators keep system authority |
| Operations | [Production architecture](production-architecture.md), [deployment](deployment.md), [cloud releases](cloud-releases.md) | No automatic backup, restore or failover |

## Start testing

Run Veyndo locally with the [quickstart](quickstart.md), take the
[first tour](first-tour.md) or let an agent buy with [agent purchase](agent-purchase.md).
