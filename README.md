<div align="center">

# Veyndo

**Business Models as Software — Composable Commerce Kernel, Storefront, Studio & Agentic Runtime**

[Current master plan](docs/plans/agent-commerce/MASTERPLAN.md) · [Acceptance log](docs/plans/agent-commerce/CHECKLIST.md) · [Project status](docs/status.md)

[![Rust + React + Postgres 17](https://img.shields.io/badge/Stack-Rust_%C2%B7_React_%C2%B7_PostgreSQL_17-334155?style=flat-square)](docs/architecture.md)
[![License: VSUL 1.0](https://img.shields.io/badge/License-Veyndo_Sustainable_Use_1.0-475569?style=flat-square)](LICENSE)

[Documentation](docs/README.md) · [Modular Business Models](docs/modular-business-models.md) · [Architecture Plan](docs/plans/agent-commerce/MASTERPLAN.md) · [CLI & SDKs](docs/sdks.md) · [Evidence](docs/evidence/architecture-v2/README.md)

</div>

---

Veyndo combines a Rust runtime, versioned business models and customer and operator interfaces. The ongoing work tests each model in a minimal installation and connects its terms to actual orders, fulfillment and settlement.

```mermaid
flowchart LR
    K["Neutral Kernel<br/>crates/kernel · crates/host · port-contracts"] --> P["Atomic Primitives<br/>Capacity · Metering · Entitlements · Rentals · Splits"]
    P --> C["22 Composable Components<br/>Catalog · Inventory · Pricing · Checkout · Orders · Payments · B2B"]
    C --> M["Versioned Model Compiler<br/>Recursive Sub-Models · Cycle Guard · Frozen Agreements"]
    M --> CH1["Storefront & Embed<br/>#commerce-flow + Web Components"]
    M --> CH2["Veyndo Studio<br/>TaskSpec + versioned previews"]
    M --> CH3["Agents, CLI & SDKs<br/>253 registered operations · TS / Python / Rust"]
```

---

## Product tour

The screenshots below show the original demo. For the scope of the current PostgreSQL and browser tests see [the acceptance log](docs/evidence/architecture-v2/README.md).

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>1. AI-Native Storefront & Catalog</strong><br />
      <sub>Natural-language concierge bar, instant category facets, inventory availability badges, and multi-language EN/DE/ES/FR locales.</sub><br /><br />
      <img src="docs/assets/readme/showcase-storefront-catalog.png" alt="Veyndo Storefront Catalog" />
    </td>
    <td width="50%" valign="top">
      <strong>2. Composable Business Model Hub (<code>#commerce-flow</code>)</strong><br />
      <sub>Generated deterministically from <code>TaskSpec</code>: switch profiles, reserve atomic time windows, manage entitlements, inspect usage tariffs, and add hybrid bundles to cart.</sub><br /><br />
      <img src="docs/assets/readme/showcase-storefront-modular-flow.png" alt="Veyndo Storefront Modular Flow" />
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>3. Single-Transaction Mixed Checkout</strong><br />
      <sub>Mixed order and agreement receipt with a simulated payment.</sub>
      <img src="docs/assets/readme/showcase-storefront-checkout-confirmed.png" alt="Veyndo Checkout Order Confirmation" />
    </td>
    <td width="50%" valign="top">
      <strong>4. Veyndo Studio — Business Models Console</strong><br />
      <sub>Inspect compiled <code>TaskSpec</code> workflows, compose linked sub-models, check release gates, discover permitted tools, compare three design options, and run live PostgreSQL operations.</sub><br /><br />
      <img src="docs/assets/readme/showcase-studio-business-models.png" alt="Veyndo Studio Business Models Console" />
    </td>
  </tr>
</table>

<details>
<summary><strong>More screenshots: PostgreSQL Explorer &amp; Custom Compiler, Studio Orders &amp; Mobile Responsive Views (390×844)</strong></summary>

| Studio Live PostgreSQL Explorer &amp; JSON Compiler | Studio Orders Detail | Mobile Storefront (`#commerce-flow`) | Mobile Studio (`Geschäftsmodelle`) |
| --- | --- | --- | --- |
| ![Studio Live Explorer](docs/assets/readme/showcase-studio-overview-compiler.png) | ![Studio Orders Detail](docs/assets/readme/showcase-studio-orders.png) | <img src="docs/assets/readme/showcase-mobile-storefront-flow.png" width="220" alt="Mobile Storefront Flow" /> | <img src="docs/assets/readme/showcase-mobile-studio.png" width="220" alt="Mobile Studio Business Models" /> |

</details>

---

## Twelve Composable Business Models (`D02`–`D13`)

These profiles select capabilities through the [declarative planner](crates/host/src/profile.rs). The table describes target workflows. Check the [tested scope](docs/evidence/architecture-v2/README.md) before relying on an individual workflow. For instance, the current B2B recipe needs an additional procurement provider to enforce approvals.

| Code | Business Model Profile | Key Capabilities & Primitives | Task plan channels |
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

## How the pieces fit together

A project selects versioned capabilities. The host resolves providers, instances, tables, worker lanes and operations. A published offer pins its model and parameters. Accepting a quote persists the receipt, obligations and fulfillment records in a PostgreSQL transaction.

Storefront, embed, Studio and agents request tasks from the active project. Each action needs a registered operation with a concrete schema and server-side authorization. The full registry contains 253 operations. The current task declarations cover 29 distinct actions. The [generated SDKs](docs/sdks.md) cover TypeScript, Python and Rust.

The [dependency report](docs/component-dependencies.md) tracks direct cross-component SQL access. Project selection scopes runtime installation. Some components still link into the same server binary.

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
veyndo login --email owner@shop.example --password-stdin < .pwd

# Generate TaskSpec execution plans for any profile & channel
veyndo model plan combined-messdienst storefront
veyndo model plan marketplace admin

# Discover only goal-relevant permitted tools without loading the entire registry
veyndo model discover entitlement

# Combine reusable definitions locally and inspect the draft before persisting it
veyndo model compose combined 1.0.0 --part access=access.json --part booking=capacity.json \
  --export access::grant --export booking::reserve > model-bundle.json

# Persist the reviewed definitions on the selected shop and inspect release readiness
veyndo model compile ./model-bundle.json
veyndo model release-status
```

### 3. Embed Modular Business Models Anywhere (Web Components & SDKs)

On the same origin, request the active embed tag from `GET /store-api/commerce/tasks/{profile}?channel=embed` with the shop's `x-tenant` header. The tag pins the tenant, version and profile. For example, an installed version 1.0.0 can be embedded as follows.

```html
<script type="module" src="/assets/elements.js"></script>
<veyndo-commerce-flow profile="combined-messdienst" tenant="nordmess" version="1.0.0"></veyndo-commerce-flow>
```

Or call the exact same operations from TypeScript (`@veyndo/commerce-client`), Python (`veyndo-commerce-client`), or Rust (`veyndo-sdk`):

```typescript
import { VeyndoClient, Auth } from "@veyndo/commerce-client";

const client = new VeyndoClient({
  baseUrl: "http://127.0.0.1:8787",
  tenant: "nordmess",
  auth: Auth.personalSession(process.env.VEYNDO_TOKEN!),
});

const plan = await client.mcp.call("commerce.tasks.plan", {
  profileId: "combined-messdienst",
  channel: "storefront",
});
const overview = await client.shop.getMerchantCommerceOverview();
```

See [`sdks/typescript/examples/modular-app.ts`](sdks/typescript/examples/modular-app.ts) for a complete runnable Team-B integration covering goal-based tool discovery, recursive sub-model compilation, and live PostgreSQL state inspection.

---

## Verification

Run `python3 scripts/structure.py` for ownership, generated contracts and source checks. See the [PostgreSQL and browser evidence](docs/evidence/architecture-v2/README.md) for reproduction commands and limits. The earlier 36 channel traces exercised task discovery. Release approval remains open.

---

## Repository Structure

| Path | Responsibility |
| --- | --- |
| [`crates/`](crates/) | Neutral kernel (`kernel`), deterministic project/model/TaskSpec planner (`host`), module catalog (`modules`), port traits (`port-contracts`), cognition, automation, geography |
| [`components/`](components/) | 22 composable domain components (`catalog`, `inventory`, `pricing`, `checkout`, `orders`, `payments`, `b2b`, `customers`, `identity`, `studio`, `apps`, `shipping`, `pos`, `core`, …) with per-component PostgreSQL migrations and Studio UI screens |
| [`src/`](src/) | Main Rust runtime entry (`main.rs`), HTTP/Storefront/Admin/UCP/MCP routing (`routes.rs`, `modular_commerce.rs`), checkout coordinator (`checkout/`), auth & capability admission |
| [`extensions/`](extensions/) | Rust connector runtime (`services/connector-runtime/`, `services/connectors/`), bundled provider crates (`apps/email/`, `apps/stripe/`, …), WIT/WASM guest app contracts, generated operation contracts |
| [`frontend/`](frontend/) | Storefront shell (`src/storefront/`), Veyndo Studio shell (`src/admin/`), `TaskSpec` UI & custom element kit (`src/kit/storefront/`), 237 Vitest suites, EN/DE/ES/FR localization gate |
| [`sdks/`](sdks/) | Generated TypeScript, Python, and Rust SDK packages (`veyndo-sdk`) + production CLI (`veyndo-cli`) |
| [`proof/`](proof/) | Lean formal verification proofs covering core commerce invariants |
| [`docs/`](docs/) | Handbook, modular business models guide, API/GraphQL/CLI/SDK references, plans, and dated technical evidence |

---

## Documentation Map

- **Start & Modular Commerce:** [Handbook Index](docs/README.md) · [Modular Business Models Guide](docs/modular-business-models.md) · [Quickstart](docs/quickstart.md)
- **Architecture & Contracts:** [Architecture](docs/architecture.md) · [Production Architecture](docs/production-architecture.md) · [Source Map](docs/source-map.md) · [Module Contracts](docs/module-contracts.md) · [Rust Services & Migrations](docs/rust-services.md)
- **Agents, UI & Extensions:** [Agentic Commerce](docs/agentic-commerce.md) · [Agentic Component UI](docs/agentic-component-ui.md) · [App Platform](docs/app-platform.md) · [Design System](docs/design-system.md)
- **Verification & Evidence:** [Testing Guide](docs/testing.md) · [Formal Verification](docs/formal-verification.md) · [Acceptance evidence](docs/evidence/architecture-v2/README.md)

---

## Status & Boundaries

- **Included in this repository:** The Rust modular commerce kernel & host (`crates/`), 22 composable domain components, PostgreSQL 17 schemas & migrations, Storefront, Embeddable Web Components, Veyndo Studio, standalone connector & email/payment provider binaries, MCP server, REST `/v1`, GraphQL, generated TS/Py/Rust SDKs, `veyndo` CLI, and full verification harnesses.
- **Separate / External:** Optional third-party app implementations (such as Private Payments or external Storyfront builds) live in separate repositories and integrate strictly over Veyndo's public HTTP/MCP/app gateway contracts.

---

<!-- roadmap:start -->
**Roadmap:** 13 of 13 stages work today. [See what comes next](docs/roadmap.md).
<!-- roadmap:end -->

## License

Copyright 2026 Stefan Hamann. Licensed under the **Veyndo Sustainable Use License 1.0** — see [LICENSE](LICENSE) for full terms and permitted commercial/non-commercial use.
