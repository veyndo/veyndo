# Modular Business Models (*Business Models as Software*)

**Veyndo turns business models into composable, versioned, database-backed software modules.** Instead of branching a monolithic e-commerce codebase for every pricing, booking, rental, subscription, metering, or marketplace variation, developers, merchants, and AI agents assemble business models declaratively from shared domain primitives—and immediately operate them across Storefront, Embeddable Web Components, Veyndo Studio, SDKs, CLI, and native MCP.

> [!NOTE]
> The same public contracts (`CapabilityModule`, `TaskSpec`, `ModelDefinition`, OpenAPI/MCP operations) power both the full bundled Veyndo Shop (`22` components) and minimal single-purpose integrations embedding only the needed primitives into an external application.

---

## 1. Architecture: Five Layers from Neutral Kernel to Channels

```mermaid
flowchart TB
    L5["Experiences — Storefront (#commerce-flow), Embed Web Components, Veyndo Studio, CLI, SDKs (TS/Py/Rust), 246 MCP Tools"]
    L4["Business Models — Versioned ModelDefinition, Recursive Sub-Models, Parameter Bindings, Agreement Snapshots"]
    L3["Capabilities — 22 Composable Components (pricing, inventory, orders, payments, checkout, catalog, b2b, ...)"]
    L2["Primitives — SubjectRef, OfferLineRef, CapacityPool/Allocation, UsageMeter, Entitlement, Rental, SettlementSplit"]
    L1["Neutral Kernel — crates/kernel, crates/host (TaskSpec, Profile, Composition, Release Matrix), crates/port-contracts"]

    L5 --> L4 --> L3 --> L2 --> L1
```

| Layer | Repository Owners | Guarantee |
| --- | --- | --- |
| **Kernel & Compiler** | [`crates/kernel`](../crates/kernel/), [`crates/host`](../crates/host/), [`crates/modules`](../crates/modules/), [`crates/port-contracts`](../crates/port-contracts/) | Deterministic version resolution, cycle rejection, SHA-256 fingerprint, capability & permission contracts (`397` explicit route rights, zero wildcard fallback) |
| **Domain Primitives** | `inventory/0017`, `pricing/0016`, `orders/0018`, `payments/0019` | PostgreSQL 17 persistence with forced Tenant RLS (`FORCE ROW LEVEL SECURITY`), domain-neutral `SubjectRef` / `OfferLineRef` identifiers |
| **Capabilities** | [`components/`](../components/) (`22` components) | Owned data, forward-only migrations (`0002+`), typed inputs, explicit port traits |
| **Business Models** | [`crates/host/src/composition.rs`](../crates/host/src/composition.rs), [`crates/host/src/agreement.rs`](../crates/host/src/agreement.rs) | Version-pinned `business_model_agreements`; upgrading or retiring a model never invalidates existing customer obligations |
| **Experiences** | [`frontend/src/kit/storefront/`](../frontend/src/kit/storefront/), [`components/orders/ui/admin/modular/`](../components/orders/ui/admin/modular/), [`sdks/`](../sdks/) | Generated from `TaskSpec` with zero runtime LLM calls on checkout or operational paths |

---

## 2. Atomic Primitives & PostgreSQL Concurrency Guarantees

Every business model composes the same transactional building blocks in PostgreSQL:

| Primitive | Component & Migration | Concurrency / Safety Invariant |
| --- | --- | --- |
| **Capacity Pools & Windows** | `components/inventory` (`0017-capacity-allocations.sql`) | `SELECT ... FOR UPDATE` row locking prevents overselling (tested under 6-thread contention on `totalCapacity = 2`: `2 × 200 OK`, `4 × 409 Conflict`) |
| **Idempotent Usage Metering** | `components/pricing` (`0016-usage-metering.sql`) | `(tenant, subscription_id, external_event_id)` unique index with `ON CONFLICT DO NOTHING` guarantees duplicate telemetry is ignored while period rating produces exact minor-unit totals (`tariff_version`, `period_key`) |
| **Entitlements & Subscription Cycles** | `components/orders` (`0018-agreements-entitlements-rentals.sql`), `components/payments` | CAS-guarded `order_entitlements` state machine (`active`, `suspended`, `revoked`), quota enforcement, tenant-isolated customer lookup (`/store-api/commerce/entitlements/{holder}`) |
| **Rentals & Asset Handover** | `components/orders` (`0018-agreements-entitlements-rentals.sql`) | Deposit calculation + handover/return lifecycle (`handover` -> `return_clean`) atomically releases linked `capacity_allocations` windows |
| **Multi-Party Splits & Payouts** | `components/payments` (`0019-settlement-splits.sql`) | Enforces verified-provider release gate (`409` if unverified), blocks double payouts (`409`), and computes cent-exact pro-rata partial refunds |
| **Mixed-Cart ACID Checkout** | `components/checkout/src/service/purchase/commit.rs`, [`src/checkout/purchase.rs`](../src/checkout/purchase.rs) | Mixed cart containing `Deliver` (physical), `GrantAccess` (digital/subscription), `ReserveWindow` (capacity), and `LoanAndReturn` (rental) commits inventory deduction, entitlement, slot reservation, rental, and `agr_<orderId>` in **one** ACID transaction |
| **Agreement & Obligation Reconciliation** | `components/orders/src/domain/reconciliation.rs`, [`src/modular_commerce.rs`](../src/modular_commerce.rs) | Real-time ledger comparison (`POST /api/merchant/commerce/reconcile`, MCP `commerce.reconcile`) across rentals, entitlements, and open settlement balances |

> [!IMPORTANT]
> Checkout hot paths contain **zero AI/LLM calls** and strictly isolate tenant rows using PostgreSQL Row-Level Security (`authenticated_scope` / `core_tenant_scope`).

---

## 3. Twelve Composable Profiles (`D02`–`D13`) & Recursive Sub-Models

All twelve verified business-model families run through the exact same declarative planner (`crates/host/src/profile.rs` and `crates/host/profiles/*.json`) with **zero hardcoded model switches**:

### Core & Derived Business Model Matrix (`36/36` Verified Traces)

| Family | Profile ID | Source | Key Primitives Used | Channels Verified |
| --- | --- | --- | --- | --- |
| **D02** Physical Goods | `physical-goods` | `crates/host/src/profile.rs` | `catalog.resources`, `inventory.reservations`, `checkout.purchase`, `payments.settlement`, `shipping.delivery` | Agent, Storefront, Admin |
| **D03** Digital Access | `digital-access` | `crates/host/src/profile.rs` | `pricing.quote`, `checkout.purchase`, `orders.fulfilment` (entitlements), `payments.settlement` | Agent, Storefront, Admin |
| **D04** Booking & Capacity | `booking-capacity` | `crates/host/profiles/booking-capacity.json` | Time-window pools, atomic slot reservation, checkout | Agent, Storefront, Admin |
| **D05** Services | `services` | `crates/host/profiles/services.json` | Service windows, fulfillment obligations, settlement | Agent, Storefront, Admin |
| **D06** Rental & Handover | `rental` | `crates/host/src/profile.rs` | Capacity window allocation, handover/return, deposit settlement | Agent, Storefront, Admin |
| **D07** Recurring Subscription | `subscription` | `crates/host/src/profile.rs` | Periodic cycle rules (`renew`/`suspend`/`revoke`), entitlements | Agent, Storefront, Admin |
| **D08** Membership Access | `membership-access` | `crates/host/profiles/membership-access.json` | Recurring dues, quota-limited access entitlements | Agent, Storefront, Admin |
| **D09** Usage-Based Billing | `usage-billing` | `crates/host/src/profile.rs` | Idempotent event metering + tariff period rating | Agent, Storefront, Admin |
| **D10** B2B Contract | `b2b-contract` | `crates/host/profiles/b2b-contract.json` | Organizations, employee roles, budgets, approval workflows | Agent, Storefront, Admin |
| **D11** Negotiated Deal | `negotiated-deal` | `crates/host/profiles/negotiated-deal.json` | Custom quotes, agreement binding, multi-stage settlement | Agent, Storefront, Admin |
| **D12** Marketplace | `marketplace` | `crates/host/profiles/marketplace.json` | Multi-provider catalogue offers, verified payout splits, reconciliation | Agent, Storefront, Admin |
| **D13** Combined Model | `combined-messdienst` | `crates/host/src/profile.rs` | Recursive bundle combining hardware rental + subscription + metered usage + deposit + splits | Agent, Storefront, Admin |

### Recursive Composition (`ModelDefinition`)

Models can embed other versioned models (`subModels`) with typed parameter bindings. Compiling a recursive graph via `POST /api/merchant/commerce/models/compile` (or MCP `commerce.models.compile` / CLI `veyndo model compile`) checks dependency versions, rejects circular references at compile time, calculates a deterministic SHA-256 `fingerprint`, and persists the active definition to PostgreSQL (`business_model_definitions`).

When a merchant links a new sub-model or upgrades a provider, open obligations stay pinned to their active contract version in `business_model_agreements`; premature provider retirement is blocked with `409 Conflict` while open obligations remain.

---

## 4. Generated UIs: Storefront, Web Components & Studio Console

Each capability module publishes its workflow contract once as a **`TaskSpec`** (`crates/host/src/tasks.rs`), complete with states, transitions, required permissions, and full EN/DE/ES/FR translations. From a single `TaskSpec`:

1. **Storefront Modular Flow (`?shop=<tenant>#commerce-flow`)** renders interactive offer bundles (`OfferBundle`), live capacity slot pickers (`CapacitySlot`), customer entitlements (`EntitlementList`), metered tariffs (`UsageMeter`), and guided step flows (`CommerceFlow`) directly into the storefront cart and checkout:

   ![Veyndo Storefront Modular Business Models Hub](assets/readme/showcase-storefront-modular-flow.png)

2. **Embeddable Custom Elements (`<veyndo-commerce-flow>` & Siblings)** ship in `frontend/dist/mcp/storefront-parts.js` (`<veyndo-offer-bundle>`, `<veyndo-capacity-slot>`, `<veyndo-entitlement-list>`, `<veyndo-usage-meter>`, `<veyndo-commerce-flow>`) so any external storefront or web application can host interactive Veyndo business models without rewriting host chrome.

3. **Veyndo Studio (`#merchant` -> Business Models / *Geschäftsmodelle*)** gives operators one workspace to switch profiles/channels, inspect generated `TaskSpec` plans, compile linked sub-models or custom recursive `ModelDefinition` JSON bundles directly in PostgreSQL, browse persisted models/agreements/pools/entitlements/rentals/splits/period ratings (`GET /api/merchant/commerce/overview`) with one-click workbench selection, check release gates, discover permitted tools by keyword, generate 3 WCAG-verified Brand Directions, and execute live PostgreSQL operations:

   ![Veyndo Studio Business Models & TaskSpec Console](assets/readme/showcase-studio-business-models.png)
   ![Veyndo Studio PostgreSQL Overview & Custom JSON Compiler](assets/readme/showcase-studio-overview-compiler.png)

---

## 5. Developer Workflows: CLI, Native MCP & Typed SDKs

### CLI (`veyndo model …`)

Built directly on `sdks/rust` (`veyndo-sdk`), every terminal command calls the same public API/MCP contracts:

```bash
# Authenticate cleanly without putting secrets in shell history
veyndo login --email owner@shop.example --password-stdin < .pwd

# Generate deterministic TaskSpec plans for any profile and channel
veyndo model plan combined-messdienst storefront
veyndo model plan marketplace admin

# Discover only goal-relevant permitted tools without loading 246 schemas upfront
veyndo model discover entitlement
veyndo model discover splits

# Compile a custom recursive business-model definition JSON
veyndo model compile ./my-combined-model.json

# Inspect live server readiness & four-tier verification status
veyndo model release-status
```

### Goal-Based MCP Discovery (`POST /mcp`)

Instead of overwhelming an agent context window with all `246` tool schemas, agents call `commerce.tools.discover` (e.g. `{"q": "metering"}`) first and receive only the permitted tool definitions matching their tenant role, delegation budget, and goal. See [`sdks/typescript/examples/modular-app.ts`](../sdks/typescript/examples/modular-app.ts) for an end-to-end external integration example.

### Reviewed experiences and portable models

Run the CLI as a personal operator with `channels.manage`. The builder accepts the installed surface returned by the design endpoint. A preview request without generated code uses the controlled renderer. The generated option takes the HTML, source and manifest together.

```bash
veyndo model design combined-messdienst NordMess > plan.json
npm --prefix frontend run experience -- "$PWD/plan.json" editorial "$PWD/build.json"
veyndo model preview build.json > preview.json
```

Open the returned `previewUrl` with an authenticated merchant client and inspect the source, diff and rendered bytes. Fetch a fresh review after another release. Approval is a separate operator action.

```bash
veyndo model review "$REVISION" > review.json
veyndo model approve review.json > approval.json
veyndo model release approval.json
```

The operator has ten minutes to deploy the reviewed artifact. The active generation, tenant, storefront, profile, model, surface, metadata, artifact and revision are bound to the change. A second deployment against the same generation fails. Use `veyndo model rollback approval.json` after reviewing and approving a previous deployment again. Rollback appends a deployment and never rewrites agreements. The storefront delivers the exact HTML under a sandbox policy. If the installed model or surface changes, document delivery and storefront action dispatch return HTTP 409 until a matching revision has been reviewed and promoted. The build manifest validates declared versions and task bindings. It cannot attest to the provenance or behavior of arbitrary submitted code.

A personal operator with `settings.write` can transfer the selected model and only its pinned transitive definitions. To include a live artifact and its source, also supply its digest and hold `channels.manage`. Use `--revoke-agent-key ID` once per temporary planning key to revoke during export. This requires permission to administer workspace integrations. Other credentials stay untouched. Review source and model inputs before transfer because the credential scanner catches common formats only.

```bash
veyndo model export "$PROFILE" --artifact-digest "$DIGEST" --revoke-agent-key "$KEY_ID" > handover.json
veyndo --shop "$TARGET" model import handover.json
```

The server uses the configured Ed25519 fact signing key with a handover-specific message prefix. The target verifies the signature against the installation key, reconstructs the portable bundle and recompiles the model against its own installed providers. Untrusted signers, changed content, incompatible locks or conflicting model versions abort the transaction. An imported experience becomes a **private preview**. A new review and personal operator approval on the target are required to publish.

Run `python3 scripts/modular_commerce_surfaces_and_release.py --releases-only` against an isolated migrated server with signup and fact signing configured. The suite creates two workspaces and exercises release races, rollback, scoped transfer, credential revocation and model mutation rejection. Add `--generated` with frontend dependencies installed to build a React artifact and verify that the target preview serves identical bytes and preserves the editable source.

---

## 6. Verification & Further Reading

- Architecture Proofs & Progress: [`plans/agent-commerce/README.md`](plans/agent-commerce/README.md), [`evidence/modular-commerce-p03.md`](evidence/modular-commerce-p03.md), [`evidence/modular-commerce-p12.md`](evidence/modular-commerce-p12.md), [`evidence/modular-commerce-release.md`](evidence/modular-commerce-release.md)
- Component Contracts & Dependencies: [`module-contracts.md`](module-contracts.md), [`component-dependencies.md`](component-dependencies.md), [`architecture.md`](architecture.md)
- Contracts, SDKs & CLI: [`sdks.md`](sdks.md), [`cli.md`](cli.md), [`api-style.md`](api-style.md)
- Live Release Readiness Endpoint: `GET /api/merchant/commerce/release/status` (reports `VerifiedClean`, `VerifiedWithLimits`, `Unverified`, `Excluded` alongside live route, operation, and component counts)
