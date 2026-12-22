# Veyndo

**A shop is one way to combine ownership, time, access and money.** Veyndo is a Rust and PostgreSQL prototype for representing those commitments as software. A fleet marketplace can combine rental windows, monthly fees, usage pricing, negotiated quotes and partner payouts. Customers, operators and AI agents each need a different view of that agreement.

[![Interactive model explorer showing the five profiles in a fleet marketplace](docs/assets/readme/v4-explorer.png)](https://veyndo.github.io/veyndo/?models=1712#prototype)

[**Combine all 12 profiles**](https://veyndo.github.io/veyndo/#prototype) · [Run locally](#try-it) · [Handbook](docs/README.md) · [V4 progress](docs/plans/agent-commerce/CHECKLIST.md) · [Release status](docs/status.md)

> **V4 modules implemented · release verification in progress.** Code modules and unit evidence for `P0`–`P6` are on `main` (3 of 4 `P0` items promoted in `progress.json`; full `verify.yml` CI and live external proofs remain open). The release stays blocked pending verification. [V4 checklist](docs/plans/agent-commerce/CHECKLIST.md) · [P0–P6 evidence](docs/evidence/architecture-v4/p0-foundation.md)

## Follow one sensor kit

A workshop offers the same sensor kit for sale or hire. For a sale, the physical line calls for delivery. For a rental, the storefront reads `fulfilmentMode: loan_and_return` and includes the selected time window. A portal subscription can have its own billing period within the same offer.

[![Rental selected in the modular storefront with a kit, digital access and two time slots](docs/assets/readme/v4-rental.png)](https://veyndo.github.io/veyndo/#platform)

[Compare the sale screen](docs/assets/readme/v4-sale.png) · [Mobile storefront](docs/assets/readme/v4-mobile.png) · [Studio profile editor](docs/assets/readme/v4-studio.png)

These Chromium captures use the React components from [ab46468b](https://github.com/veyndo/veyndo/commit/ab46468b) with sample responses. They illustrate the physical line in the existing hybrid offer. Prices and slots are fixtures. The [end-to-end records](docs/evidence/architecture-v3/README.md) cover separate database tests.

## How it works

![From a versioned profile through compilation and authorized execution to external confirmation](docs/assets/readme/v4-architecture.svg)

1. **Describe the offer.** A [rental profile](crates/host/profiles/rental.json) declares capabilities and parameters. The [compiler](crates/kernel/src/algebra.rs) checks units and bindings. A model lock pins the resulting version.
2. **Choose the next action.** The server checks identity, authority and state. EIS exposes 14 economic operations including reservation, quoting and agreement. An agent can discover these without a custom checkout script. [Recorded agent example](docs/evidence/architecture-v3/g3-eis.md)
3. **Record the commitment.** The kernel tracks obligations and balanced entries in PostgreSQL. External work such as charging a provider needs its own confirmation. During migration, [agreement reads](src/modular_commerce.rs) disclose which record is authoritative and where the two records differ.
4. **Render and verify.** Task descriptions support reusable controls. Glass can generate a basic action view. Each new or upgraded bundle starts unverified. A browser audit must match its exact digest. Fully generated custom applications and autonomous module development are [V4 goals](docs/plans/agent-commerce/MASTERPLAN.md).

## Twelve reference profiles

[Explore all 4,095 selections](https://veyndo.github.io/veyndo/#prototype) or [inspect the resolved B2B + marketplace pair](https://veyndo.github.io/veyndo/?models=1280#prototype). At `3cac04cd`, `derivedFrom` provenance metadata blocked 3,584 of 4,095 selections (leaving 511 / 4,095 compiled and 168 / 286 lifecycles). Separating provenance via `BusinessModelProfile::runtime_parameters()` in [the Rust matrix](crates/host/src/model_relations.rs) unlocked **4,095 / 4,095** compilable selections and **286 / 286** passing pair/triple lifecycles with **0** false conflicts (genuine business-parameter conflicts still reject explicitly).

These [profiles](crates/host/profiles/) illustrate the capabilities available to the [planner](crates/host/src/profile.rs). The channel matrix records reference coverage from earlier work. It is not V4 release certification.

| Code | Business Model Profile | Key Capabilities & Primitives | Reference channels |
| --- | --- | --- | --- |
| `D02` | `physical-goods` | Catalog offers, inventory reservation, checkout, settlement, shipping | Agent · Storefront · Admin |
| `D03` | `digital-access` | Pricing quote, instant entitlement grant, settlement (zero shipping) | Agent · Storefront · Admin |
| `D04` | `booking-capacity` | Time-window pools (`FOR UPDATE`), slot reservation, checkout | Agent · Storefront · Admin |
| `D05` | `services` | Service capacity booking, fulfillment obligations, payment settlement | Agent · Storefront · Admin |
| `D06` | `rental` | Scheduled asset handover (`LoanAndReturn`), deposit, atomic slot release | Agent · Storefront · Admin |
| `D07` | `subscription` | Periodic lifecycle (`renew` / `suspend` / `revoke`) + entitlement sync | Agent · Storefront · Admin |
| `D08` | `membership-access` | Recurring membership tiers with quota-bounded member access | Agent · Storefront · Admin |
| `D09` | `usage-billing` | DB-idempotent usage events (`ON CONFLICT DO NOTHING`) + tariff period rating | Agent · Storefront · Admin |
| `D10` | `b2b-contract` | Organizations, employee roles, spend budgets, approval workflows | Agent · Storefront · Admin |
| `D11` | `negotiated-deal` | Custom offer quoting, version-pinned contract binding, settlement | Agent · Storefront · Admin |
| `D12` | `marketplace` | Multi-provider catalog offers, verified split release gates, reconciliation | Agent · Storefront · Admin |
| `D13` | `combined-messdienst` | **Recursive bundle**: hardware rental + recurring portal + metered usage + crew window + partner payout splits | Agent · Storefront · Admin |

Read the complete deep dive in [**Modular Business Models (`docs/modular-business-models.md`)**](docs/modular-business-models.md).

---

## Try it

### 1. Run Veyndo Locally (Rust Server + PostgreSQL + Studio + Storefront)

```bash
# Start local development stack (PostgreSQL + built server + Vite/static frontend)
./scripts/dev.sh
```

Then open:

- **Storefront:** `http://127.0.0.1:8787/`
- **Modular Business Model Hub:** `http://127.0.0.1:8787/#commerce-flow`
- **Veyndo Studio (Admin & Business Models):** `http://127.0.0.1:8787/#merchant`

See [`docs/quickstart.md`](docs/quickstart.md) and [`scripts/try.sh`](scripts/try.sh) for environment flags (`SEED_DEMO=true`, PostgreSQL connection strings, and containerized setups).

### 2. Inspect, Plan & Discover Models with the `veyndo` CLI

```bash
# Authenticate cleanly without exposing secrets in process arguments
veyndo --server http://127.0.0.1:8787 login --email owner@shop.example --password-stdin < .pwd

# Generate TaskSpec execution plans for any profile & channel
veyndo model plan combined-messdienst storefront
veyndo model plan marketplace admin

# Discover only goal-relevant permitted tools without loading all 260 schemas
veyndo model discover entitlement

# Compile a recursive custom business model bundle & verify server release readiness
veyndo model compile ./model-bundle.json
veyndo model release-status
```

## Verification

| Question | Where to check |
| --- | --- |
| What is implemented on main? | [V4 checklist](docs/plans/agent-commerce/CHECKLIST.md) and evidence for [P0](docs/evidence/architecture-v4/p0-foundation.md), [P1](docs/evidence/architecture-v4/p1-capability-contracts.md), [P2](docs/evidence/architecture-v4/p2-model-composition.md), [P3](docs/evidence/architecture-v4/p3-functional-ui.md), [P4](docs/evidence/architecture-v4/p4-glass-studio.md), [P5](docs/evidence/architecture-v4/p5-autonomous-dev.md) and [P6](docs/evidence/architecture-v4/p6-optimization-benchmark.md) |
| What did the earlier architecture prove? | [Frozen V3 checks](docs/evidence/architecture-v3/README.md) and [withdrawn V2 acceptance](docs/evidence/architecture-v2/README.md) |
| What prevents release? | [Current status](docs/status.md) lists CI, payment sandbox, isolated cloud build, distributed load and release ledger requirements. |
| How can I inspect the design? | [Model composition](docs/modular-business-models.md), [component architecture](docs/architecture.md) and [SDKs](docs/sdks.md) |

## Repository Structure

| Path | Responsibility |
| --- | --- |
| [`crates/`](crates/) | Neutral kernel (`kernel`), deterministic project/model/TaskSpec planner (`host`), module catalog (`modules`), port traits (`port-contracts`), cognition, automation, geography |
| [`components/`](components/) | 22 composable domain components (`catalog`, `inventory`, `pricing`, `checkout`, `orders`, `payments`, `b2b`, `customers`, `identity`, `studio`, `apps`, `shipping`, `pos`, `core`, …) with per-component PostgreSQL migrations and Studio UI screens |
| [`src/`](src/) | Main Rust runtime entry (`main.rs`), HTTP/Storefront/Admin/UCP/MCP routing (`routes.rs`, `modular_commerce.rs`), checkout coordinator (`checkout/`), auth & capability admission |
| [`extensions/`](extensions/) | Rust connector runtime (`services/connector-runtime/`, `services/connectors/`), bundled provider crates (`apps/email/`, `apps/stripe/`, …), WIT/WASM guest app contracts, generated operation contracts |
| [`frontend/`](frontend/) | Storefront shell (`src/storefront/`), Veyndo Studio shell (`src/admin/`), Glass host & controlled renderer (`src/shared/glass/`), `TaskSpec` UI & custom element kit (`src/kit/storefront/`), 237 Vitest suites, EN/DE/ES/FR localization gate |
| [`sdks/`](sdks/) | Generated TypeScript, Python, and Rust SDK packages (`veyndo-sdk`) + production CLI (`veyndo-cli`) |
| [`proof/`](proof/) | Lean formal verification proofs covering core commerce invariants |
| [`docs/`](docs/) | Handbook, modular business models guide, API/GraphQL/CLI/SDK references, plans, and dated technical evidence |

---

## Documentation Map

- **Start & Modular Commerce:** [Handbook Index](docs/README.md) · [Modular Business Models Guide](docs/modular-business-models.md) · [Quickstart](docs/quickstart.md)
- **Architecture & Contracts:** [Architecture](docs/architecture.md) · [Production Architecture](docs/production-architecture.md) · [Source Map](docs/source-map.md) · [Module Contracts](docs/module-contracts.md) · [Rust Services & Migrations](docs/rust-services.md)
- **Agents, UI & Extensions:** [Agentic Commerce](docs/agentic-commerce.md) · [Agentic Component UI](docs/agentic-component-ui.md) · [App Platform](docs/app-platform.md) · [Design System](docs/design-system.md)
- **Verification & Evidence:** [Current Status](docs/status.md) · [V3 Evidence Index](docs/evidence/architecture-v3/README.md) · [Testing Guide](docs/testing.md) · [Formal Verification](docs/formal-verification.md) · [V2 Withdrawn Notice](docs/evidence/architecture-v2/README.md)

---

## Status & Boundaries

The following counter covers the earlier product roadmap. V4 has its [own acceptance criteria](docs/plans/agent-commerce/CHECKLIST.md).

<!-- roadmap:start -->
**Roadmap:** 13 of 13 stages work today. [See what comes next](docs/roadmap.md).
<!-- roadmap:end -->

- **Included in this repository:** The Rust modular commerce kernel & host (`crates/`), 22 composable domain components, PostgreSQL 17 schemas & migrations, Storefront, Embeddable Web Components, Veyndo Studio, standalone connector & email/payment provider binaries, MCP server, REST `/v1`, GraphQL, generated TS/Py/Rust SDKs, `veyndo` CLI, and full verification harnesses.
- **Separate / External:** Optional third-party app implementations (such as Private Payments or external Storyfront builds) live in separate repositories and integrate strictly over Veyndo's public HTTP/MCP/app gateway contracts.

---

## License

Copyright 2026 Stefan Hamann. Licensed under the **Veyndo Sustainable Use License 1.0** — see [LICENSE](LICENSE).
The repository includes two sibling packages under `extensions/` with their own Apache-2.0 / MIT-or-Apache-2.0 notices where declared.
Commerce kernel binaries, standard provider connectors, PostgreSQL schemas, and documentation follow VSUL 1.0 unless noted otherwise.
Release history lives in [CHANGELOG.md](CHANGELOG.md), operational status in [docs/status.md](docs/status.md),
implementation plans under [docs/plans/agent-commerce/](docs/plans/agent-commerce/README.md),
and ADR/evidence records under [docs/adr/](docs/adr/0001-atomic-economy-microkernel.md) and [V4 evidence](docs/evidence/architecture-v4/p0-foundation.md).
No third-party provider credentials, sandbox keys, or live secrets are included in this distribution.
Commercial operators must review [LICENSE](LICENSE) and [docs/current-release.md](docs/current-release.md) before deployment.
