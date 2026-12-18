<div align="center">

# Veyndo

**Business Models as Software — Composable Commerce Kernel, Storefront, Studio & Agentic Runtime**

[![Modular Plan](https://img.shields.io/badge/Modular_Commerce_Plan-100%2F100_Packages-0f766e?style=flat-square)](docs/plans/agent-commerce/CHECKLIST.md)
[![Architecture Proofs](https://img.shields.io/badge/Architecture_Proofs-6%2F6_Verified-0369a1?style=flat-square)](docs/evidence/modular-commerce-release.md)
[![Channel Matrix](https://img.shields.io/badge/Verified_Traces-36%2F36_(12_Models_%C3%97_3_Channels)-1d4ed8?style=flat-square)](docs/evidence/modular-commerce-p12.md)
[![Rust + React + Postgres 17](https://img.shields.io/badge/Stack-Rust_%C2%B7_React_%C2%B7_PostgreSQL_17-334155?style=flat-square)](docs/architecture.md)
[![License: VSUL 1.0](https://img.shields.io/badge/License-Veyndo_Sustainable_Use_1.0-475569?style=flat-square)](LICENSE)

[Documentation](docs/README.md) · [Modular Business Models](docs/modular-business-models.md) · [Architecture Plan](docs/plans/agent-commerce/README.md) · [CLI & SDKs](docs/sdks.md) · [Evidence](docs/evidence/modular-commerce-release.md)

</div>

---

**Veyndo** lets developers, merchants, and AI agents **compose, combine, deploy, and swap any business model as versioned software**—whether a full retail storefront, equipment rental, recurring membership, metered usage billing, service booking, B2B contract, multi-vendor marketplace, or a recursive combination of all of them—without rewriting existing data models, identities, or user interfaces.

A single ACID PostgreSQL transaction can settle a physical shipment (`Deliver`), activate digital entitlements (`GrantAccess`), lock a crew installation window (`ReserveWindow`), issue a hardware rental with return tracking (`LoanAndReturn`), bind the versioned customer agreement, and record verified multi-party settlement splits—with **zero LLM calls on the checkout hot path**.

```mermaid
flowchart LR
    K["Neutral Kernel<br/>crates/kernel · crates/host · port-contracts"] --> P["Atomic Primitives<br/>Capacity · Metering · Entitlements · Rentals · Splits"]
    P --> C["22 Composable Components<br/>Catalog · Inventory · Pricing · Checkout · Orders · Payments · B2B"]
    C --> M["Versioned Model Compiler<br/>Recursive Sub-Models · Cycle Guard · Frozen Agreements"]
    M --> CH1["Storefront & Embed<br/>#commerce-flow + Web Components"]
    M --> CH2["Veyndo Studio<br/>Generated TaskSpec + Brand/WCAG UI"]
    M --> CH3["Agents, CLI & SDKs<br/>246 MCP Tools · TS / Python / Rust"]
```

---

## Live End-to-End Product Tour

Verified directly against **PostgreSQL 17.11** (row-level tenant isolation, `SELECT ... FOR UPDATE` window locking, idempotent telemetry rating, verified split payouts, and mixed-cart ACID checkout):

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
      <sub>Confirmed order settlement binding physical delivery, capacity slot allocation, recurring entitlement, rental contract, and payment confirmation in one ACID transaction.</sub><br /><br />
      <img src="docs/assets/readme/showcase-storefront-checkout-confirmed.png" alt="Veyndo Checkout Order Confirmation" />
    </td>
    <td width="50%" valign="top">
      <strong>4. Veyndo Studio — Business Models Console</strong><br />
      <sub>Inspect compiled <code>TaskSpec</code> workflows, compose linked sub-models, check release gates, discover permitted tools, verify 3 WCAG brand directions, and run live PostgreSQL operations.</sub><br /><br />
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

Every model profile compiles through the **exact same declarative planner** ([`crates/host/src/profile.rs`](crates/host/src/profile.rs) and [`crates/host/profiles/`](crates/host/profiles/))—with zero hardcoded model switches in checkout or host runtime:

| Code | Business Model Profile | Key Capabilities & Primitives | Verified Channels |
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

## Why Teams & Agents Use Veyndo

- **Recursive & Upgrade-Safe Composition:** Compose models out of sub-models with cycle detection, parameter bindings, and versioned snapshots (`business_model_agreements`). Existing customer obligations stay fulfilled on their original terms while new contracts adopt updated rules; premature provider retirement is rejected (`409`).
- **One Contract (`TaskSpec`), Four Channels:** Modules publish states, permitted transitions, roles, schemas, and EN/DE/ES/FR labels once in `TaskSpec`. Storefront (`#commerce-flow`), embeddable Web Components (`<veyndo-commerce-flow>`), Veyndo Studio (`#merchant`), and agent tool execution stay strictly synchronized on server-side permissions.
- **Zero-LLM Checkout, Guarded Agents:** The entire purchase, inventory locking, and payout path runs deterministically in Rust + PostgreSQL. AI agents operate via `POST /mcp` (`246` native tools), filtered upfront with `commerce.tools.discover`, bounded by delegation scopes, approval gates, and spend limits.
- **Multi-Tenant PostgreSQL Isolation by Default:** Every domain table enforces `FORCE ROW LEVEL SECURITY` (`authenticated_scope` / `core_tenant_scope`), forward-only upgrades (`0002+`), and secret-free tenant handover (`POST /api/merchant/commerce/handover/export` & `handover/import`).
- **Three Zero-Drift Client SDKs & Rust CLI:** Generated directly from the compiled operation registry and OpenAPI 3.1 contracts (`73` generated files across TypeScript, Python, and Rust, plus `veyndo-cli`).

---

## Quickstart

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

# Discover only goal-relevant permitted tools without loading 246 schemas
veyndo model discover entitlement

# Compile a recursive custom business model bundle & verify server release readiness
veyndo model compile ./model-bundle.json
veyndo model release-status
```

### 3. Embed Modular Business Models Anywhere (Web Components & SDKs)

Every compiled storefront bundle is also shipped as zero-framework custom elements in `frontend/dist/mcp/storefront-parts.js`:

```html
<script type="module" src="/assets/mcp/storefront-parts.js"></script>

<veyndo-commerce-flow profile-id="combined-messdienst"></veyndo-commerce-flow>
<veyndo-capacity-slot resource-id="nordmess-montage"></veyndo-capacity-slot>
<veyndo-entitlement-list holder-id="cust-1"></veyndo-entitlement-list>
<veyndo-usage-meter subscription-id="sub-1"></veyndo-usage-meter>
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

## Verified Engineering Scope

All architecture gates and real PostgreSQL 17.11 integration runs are versioned and reproducible from the repository:

| Metric / Verification Area | Verified Count / Outcome | Source / Command |
| --- | --- | --- |
| **Architecture Plan Completion** | **100 / 100** work packages, **6 / 6** proofs, **36 / 36** channel traces | [`python3 scripts/commerce_plan.py check`](docs/plans/agent-commerce/CHECKLIST.md) |
| **Modular Rust Components** | **22** components (`1,680` Rust source files, `220` PostgreSQL tables, `0` mutual crate cycles) | [`python3 scripts/components.py`](docs/module-contracts.md) |
| **HTTP API & Authorization** | **532** route/method pairs, **397** explicit route permissions (`0` wildcard fallbacks) | [`python3 scripts/api_catalogue.py`](docs/reference/api-v1.md) |
| **Native Operations & MCP** | **246** typed operations shared across HTTP, MCP (`POST /mcp`), CLI, and SDKs | [`extensions/sdk/generated/operations.json`](docs/business-capabilities.md) |
| **Generated Client SDKs** | **73** generated SDK files across TypeScript, Python, and Rust + OpenAPI 3.1 contracts | [`python3 scripts/sdks/generate.py --check`](docs/sdks.md) |
| **PostgreSQL & SQLx Integrity** | **2,884** schema statements, **1,733** offline SQLx-checked queries against PG 17.11 | [`scripts/schema_baseline.py`](docs/rust-services.md) |
| **Frontend Build & Localization** | **236** Vitest test files (**1,365** tests), **7,276** EN/DE/ES/FR keys, `tsc` + Vite build | `npm --prefix frontend test` |
| **Rust Kernel & Domain Crates** | Clean offline test suites across `veyndo-host`, `veyndo-pricing`, `veyndo-inventory`, `veyndo-orders`, `veyndo-payments`, `veyndo-cli` | [`docs/evidence/modular-commerce-release.md`](docs/evidence/modular-commerce-release.md) |

---

## Repository Structure

| Path | Responsibility |
| --- | --- |
| [`crates/`](crates/) | Neutral kernel (`kernel`), deterministic project/model/TaskSpec planner (`host`), module catalog (`modules`), port traits (`port-contracts`), cognition, automation, geography |
| [`components/`](components/) | 22 composable domain components (`catalog`, `inventory`, `pricing`, `checkout`, `orders`, `payments`, `b2b`, `customers`, `identity`, `studio`, `apps`, `shipping`, `pos`, `core`, …) with per-component PostgreSQL migrations and Studio UI screens |
| [`src/`](src/) | Main Rust runtime entry (`main.rs`), HTTP/Storefront/Admin/UCP/MCP routing (`routes.rs`, `modular_commerce.rs`), checkout coordinator (`checkout/`), auth & capability admission |
| [`extensions/`](extensions/) | Rust connector runtime (`services/connector-runtime/`, `services/connectors/`), bundled provider crates (`apps/email/`, `apps/stripe/`, …), WIT/WASM guest app contracts, generated operation contracts |
| [`frontend/`](frontend/) | Storefront shell (`src/storefront/`), Veyndo Studio shell (`src/admin/`), `TaskSpec` UI & custom element kit (`src/kit/storefront/`), 236 Vitest suites, EN/DE/ES/FR localization gate |
| [`sdks/`](sdks/) | Generated TypeScript, Python, and Rust SDK packages (`veyndo-sdk`) + production CLI (`veyndo-cli`) |
| [`proof/`](proof/) | Lean formal verification proofs covering core commerce invariants |
| [`docs/`](docs/) | Handbook, modular business models guide, API/GraphQL/CLI/SDK references, plans, and dated technical evidence |

---

## Documentation Map

- **Start & Modular Commerce:** [Handbook Index](docs/README.md) · [Modular Business Models Guide](docs/modular-business-models.md) · [Quickstart](docs/quickstart.md)
- **Architecture & Contracts:** [Architecture](docs/architecture.md) · [Production Architecture](docs/production-architecture.md) · [Source Map](docs/source-map.md) · [Module Contracts](docs/module-contracts.md) · [Rust Services & Migrations](docs/rust-services.md)
- **Agents, UI & Extensions:** [Agentic Commerce](docs/agentic-commerce.md) · [Agentic Component UI](docs/agentic-component-ui.md) · [App Platform](docs/app-platform.md) · [Design System](docs/design-system.md)
- **Verification & Evidence:** [Testing Guide](docs/testing.md) · [Formal Verification](docs/formal-verification.md) · [Release Acceptance Evidence](docs/evidence/modular-commerce-release.md)

---

## Status & Boundaries

- **Included in this repository:** The Rust modular commerce kernel & host (`crates/`), 22 composable domain components, PostgreSQL 17 schemas & migrations, Storefront, Embeddable Web Components, Veyndo Studio, standalone connector & email/payment provider binaries, MCP server, REST `/v1`, GraphQL, generated TS/Py/Rust SDKs, `veyndo` CLI, and full verification harnesses.
- **Separate / External:** Optional third-party app implementations (such as Private Payments or external Storyfront builds) live in separate repositories and integrate strictly over Veyndo's public HTTP/MCP/app gateway contracts.

---

## License

Copyright 2026 Stefan Hamann. Licensed under the **Veyndo Sustainable Use License 1.0** — see [LICENSE](LICENSE) for full terms and permitted commercial/non-commercial use.
