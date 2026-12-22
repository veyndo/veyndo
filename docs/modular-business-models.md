# Modular business models

A model combines capabilities with parameters. For example, the same kit can leave the warehouse as a sale or a loan. The physical commitment changes, while portal access and billing can remain independent. [Compare the two screens](https://veyndo.github.io/veyndo/#platform).

![How the two commitments differ](assets/readme/v4-agreement.svg)

## Publish one offer from several models in Studio

Open **Business Models → Combine business models**. Select rental, usage billing, capacity booking and digital access. Give the offer an ID such as `fleet-contract` and a new version such as `1.0.0`. Choose **Generate and review**. Expand the four channel summaries to inspect the tasks and operations. **Publish combined offer** makes the version available in this workspace and selects it for Studio. The Experience Designer uses the selected offer to suggest editable parts. Set the capacity pool on each time-bound line. Use the same pool key to share a reservation or separate keys to book a vehicle and a technician independently.

For storefront checkout, enter the catalog product ID that supplies the price for each service, access or rental line. A physical line can instead use the shopper’s product selection. The example uses placeholder product IDs. Replace them with active products in the same workspace and configure the capacity pool before placing an order.

## Choose the models your shop runs

Publishing makes a model available. Activating it says that your shop works with it. Open **Business Models → Active business models**, select one or more models and save. The choice is part of the shop's revisioned commerce settings (`activeBusinessModels` in `GET` and `PUT /api/merchant/commerce`, each entry an `id` with an exact `version`). It applies to every member and to the whole shop, so a sales channel cannot override it. The server refuses a model that the shop has not published in that version.

The Studio sidebar then starts with the entries of your business and names the objects you work with:

| Commitment in an active model | Entries at the top of Studio |
| --- | --- |
| Goods are delivered | Products, orders, customers, import centre, sales channels |
| A device is lent or a time slot is reserved | Machines and reservations, orders, customers |
| Usage is metered | Meters and usage, customers, payments |
| Access is granted | Access and memberships, customers, payments |
| A service or an individual contract | Contracts and services, orders, customers |
| Several parties share a payment | Traders and payouts, orders, payments |

Several models combine. Each member sees only the entries their role opens, and every other area stays in its usual group. Without an active model the sidebar keeps its default order.

`GET /api/merchant/commerce/models/active` returns the active models with their offer lines to every member. `GET /api/merchant/commerce/overview` needs `orders.read` or `settings.read`. Records need `orders.read`; payouts and rated amounts also need `payments.read`. Lists a role may not read are empty and named in `withheld`.

## Read and publish models over the API

For API and MCP clients, read `GET /store-api/commerce/models` first. Use the returned profile versions in `POST /api/merchant/commerce/models/compile` or `commerce.models.compile` with `settings.write`. For example, when both sources are at version 1.0.0, preview with the following body.

```json
{
  "rootId": "fleet-contract",
  "versionReq": "=1.0.0",
  "definitions": [],
  "composeProfiles": [
    { "id": "rental", "version": "1.0.0", "products": {"asset-loan": "rental-sku"}, "resources": [{ "lineId": "asset-loan", "resourceKey": "vehicle-pool" }] },
    { "id": "usage-billing", "version": "1.0.0", "products": {"usage-meter": "meter-sku"} }
  ],
  "previewOnly": true
}
```

Check `offerPlan.lines` and `surfaces`. Submit the same body with `previewOnly` set to false and `reviewedDigest` copied from the preview. The server recomputes the digest. A changed plan requires another review. The digest binds content and does not authenticate a human reviewer. Store the returned model `digest` alongside the exact model version when binding an agreement. Each line is a separate promise, even where providers are shared. The highest matching stable version is selected for new model discovery. Older agreements retain their original terms.

The checkout transaction loads the pinned model lock from the order’s tenant. A composed cart must contain exactly the lines of one published offer. A partial bundle, a different price product or an unrelated item requires a separate cart. The checkout regression buys a device and portal access under version 1 after version 2 is live, then checks the order projection and the agreement. Prices come from the normal catalog checkout. Future usage and recurring invoices need their own billing operations.

The [PostgreSQL contract suite](../scripts/testing/eis_contract_suite.py) checks all 13 catalog profiles individually and as one offer, plus a four-line contract that settles after a new version is published. Settlement in this test records manual attestations. It does not execute external payments, shipments or meter readings. The separate compiler test covers all 8,191 non-empty subsets of the twelve base profiles and the additional DTC profile. The public matrix below uses the twelve base profiles.

## One plan for every channel

Before a model is reviewed, published, imported, designed for or shown as tasks, the server resolves it into one plan. The [resolver](../crates/host/src/resolved_plan.rs) reads the capabilities the model requires and compares them with what this shop has: the capabilities that the native modules declare in [`components.json`](../components.json), and the actions of the installed apps. The plan names the provider of each requirement, the bound apps and every operation a channel may offer.

All of these answers carry the same `planDigest` for one published model:

| Answer | Route or tool |
| --- | --- |
| Review and publish | `POST /api/merchant/commerce/models/compile`, `commerce.models.compile` |
| Tasks in Studio and for agents | `GET /api/merchant/commerce/tasks/{profile}/{channel}`, `commerce.tasks.plan` |
| Tasks in the storefront | `GET /store-api/commerce/tasks/{profile}` |
| Design directions | `POST /api/merchant/commerce/design/plan` and `design/publish` |
| Handover | `POST /api/merchant/commerce/handover/export` and `handover/import` |

### Bind an app to a model

An installed app takes part in a model only after you bind it. Choose it under **Apps that belong to this model** when you combine a model in Studio, or send `"bindApps": [{ "app": "erp_handoff", "version": "^0.2" }]` with the model. Without a version, the server fixes the range that is compatible with the installed one. A similar name binds nothing. A combined model keeps the bound apps of its parts.

Every task names operations this shop can run on that channel: a native operation or an action of a bound app. A shopper is never offered a merchant's operation. `missingBindings` lists what the model describes and this shop cannot call yet, for example an app whose service the operator has not connected. Studio lists these operations as not offered.

### When a plan stops

If something the model needs is missing, no channel gets a plan. Every route above answers `409`, and `errors[0].reasons` names each cause with `code`, `capabilityId` and `message`:

| Code | Meaning | What to do |
| --- | --- | --- |
| `missing_capability` | No active module or app provides it. An app that is switched off counts as missing. | Install or activate the app, or remove the requirement |
| `version_conflict` | It exists in another version. | Update the app or change the version range |
| `dependency_cycle`, `ring_violation` | Capabilities depend on each other in a way that cannot run. | Correct the contracts of the app |
| `invalid_version_req`, `invalid_model`, `invalid_task_spec` | The definition itself is wrong. | Correct the model |

A shopper sees only `code` and `capabilityId`. Nothing is stored or published while a plan is stopped. Switching the app on again brings back the same plan with the same digest.

[How digests are computed](model-digests.md) explains the rule and why a published version cannot change. The suites `app_capability_contracts` and `modular_commerce_surfaces_and_release` compare the digest on all of these routes in two shops.

## What extension verification covers

Packaging a draft leaves both sandbox flags false. With the host's `kernel` feature, `test_wasm_pricing` runs a pricing component through the kernel's fuel- and memory-limited Wasmtime evaluator. Each example compares currency, total and tax in minor units. Five distinct reviewer and context IDs are required for reuse. The execution receipt stays local to the tested artifact and is discarded on deserialization. The simulation benchmark keeps its own template cache and cannot publish QA sign-offs. A production AppService runner, authenticated reviewer identities and an independent external evaluation remain separate requirements.

## Explore the composition matrix

[Open the fleet marketplace](https://veyndo.github.io/veyndo/?models=1712#prototype). Rental, subscription, usage billing, a negotiated deal and marketplace settlement form five separate commitments. Switch between Customer, Operator and AI agent to see illustrative tasks. Source shows the real version ranges declared by each profile.

Add a B2B contract. Previously (at `3cac04cd`), the [matrix implementation](../crates/host/src/model_relations.rs) compared `derivedFrom` ancestry metadata as a competing business parameter, rejecting `3,584` of `4,095` selections (`511` compiled, `168 / 286` lifecycles passed). [PR #573](https://github.com/veyndo/veyndo/pull/573) separated provenance via `BusinessModelProfile::runtime_parameters()`. Genuine business-parameter conflicts (such as conflicting `allocationMode`) still reject explicitly.

| Host matrix after PR #573 (`ed370db1`) | Accepted | Rejected before execution |
| --- | ---: | ---: |
| 4,095 non-empty profile selections | 4,095 compiled | 0 false conflicts |
| 66 pairs and 220 triples | 286 lifecycle checks passed | 0 false rejections |

The browser compares parameters locally. The Rust [lifecycle suite](evidence/architecture-v4/p2-model-composition.md) also checks binding, retirement protection, settlement and retirement. It does not execute all larger combinations against live providers. The [capability resolver](evidence/architecture-v4/p1-capability-contracts.md) separately checks provider versions, dependencies and swap compatibility.

## Read the rental path in the code

1. The [rental profile](../crates/host/profiles/rental.json) declares `allocationMode: time_window` and `fulfilmentMode: loan_and_return`.
2. The [server](../src/modular_commerce.rs) returns capabilities and parameters through `GET /store-api/commerce/models`.
3. [ModularStorefrontPage](../frontend/src/storefront/shell/ModularStorefrontPage.tsx) and the offer sections of the site builder read the selected model through the same [shared readers](../frontend/src/shared/commerce/README.md). For a loan they include the start and end of the selected slot. Otherwise the physical commitment is delivery. A line whose declared product or pool is missing is shown as unavailable; no other product or pool takes its place.
4. The cart builder translates the declared offer lines. A composed offer uses a version-specific offer ID and requires a reservation for each distinct time-bound resource.

For the accepted scope see [P0 implementation and tests](evidence/architecture-v4/p0-foundation.md). The [V5 checklist](plans/agent-commerce/CHECKLIST.md) separates planned capability discovery, generated UX and autonomous development from implemented work.

## 1. Architecture: Five Layers from Neutral Kernel to Channels

```mermaid
flowchart TB
    L5["Experiences — Storefront (#commerce-flow), Embed Web Components, Veyndo Studio, CLI, SDKs (TS/Py/Rust), MCP"]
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
| **Entitlements & Subscription Cycles** | `components/orders` (`0018-agreements-entitlements-rentals.sql`), `components/payments` | CAS-guarded `order_entitlements` state machine (`active`, `suspended`, `revoked`), quota enforcement, lookup by the signed-in owner, the holder of the cart token or a merchant with `orders.read` (`/store-api/commerce/entitlements/{holder}`) |
| **Rentals & Asset Handover** | `components/orders` (`0018-agreements-entitlements-rentals.sql`) | Deposit calculation + handover/return lifecycle (`handover` -> `return_clean`) atomically releases linked `capacity_allocations` windows |
| **Multi-Party Splits & Payouts** | `components/payments` (`0019-settlement-splits.sql`) | Enforces verified-provider release gate (`409` if unverified), blocks double payouts (`409`), and computes cent-exact pro-rata partial refunds |
| **Mixed-Cart ACID Checkout** | `components/checkout/src/service/purchase/commit.rs`, [`src/checkout/purchase.rs`](../src/checkout/purchase.rs) | Mixed cart containing `Deliver` (physical), `GrantAccess` (digital/subscription), `ReserveWindow` (capacity), and `LoanAndReturn` (rental) commits inventory deduction, entitlement, slot reservation, rental, and `agr_<orderId>` in **one** ACID transaction |
| **Agreement & Obligation Reconciliation** | `components/orders/src/domain/reconciliation.rs`, [`src/modular_commerce.rs`](../src/modular_commerce.rs) | Real-time ledger comparison (`POST /api/merchant/commerce/reconcile`, MCP `commerce.reconcile`) across rentals, entitlements, and open settlement balances |

> [!IMPORTANT]
> Checkout hot paths contain **zero AI/LLM calls** and strictly isolate tenant rows using PostgreSQL Row-Level Security (`authenticated_scope` / `core_tenant_scope`).

### The kernel record behind each operation

Checkout commits one kernel agreement per order, with named obligations for every line. The table lists what later operations add in the same transaction. They accept the order ID as the reference.

| Operation | Kernel record |
| --- | --- |
| Reserve, release capacity | Allocation in the pool of the resource. Checkout commits it to the agreement of the order. |
| Grant, suspend, resume or revoke access | Attestation on `veyndo:access:grant` |
| Reserve, hand over, take back, close a rental | Attestations on the five steps of the rental line. The deposit is posted in its own unit `DEPOSIT_<currency>`. |
| Record and rate usage | Meter reading, and a period close with the total the tariff gave. A repeated rating returns the first close. |
| Record split, release payout, refund split | Balanced ledger transaction |
| `commerce.agreements.settle` | Attestation on the obligation named in `obligation` (key or type), otherwise on the first one that is ready |

Named steps are defined in [`kernel_steps.rs`](../components/orders/src/domain/kernel_steps.rs). Agreements that were committed before keep the obligations they have. A reference without an order or agreement still writes the projection row alone, and its response says so in `authority`. `VEYNDO_STRICT_KERNEL_ONLY=1` refuses such writes; it is off by default.

### Who may act, and at which price

A shop names the people who act over EIS with `POST /api/merchant/commerce/eis/setup`:

| Caller | Principal | What the shop sets up |
| --- | --- | --- |
| Signed-in customer | the one whose `partyRef` is the account ID; checkout creates it as `principal:<account ID>` if there is none | an active mandate with role `buyer` for `request_quote`, `reserve_allocation`, `commit_agreement` and `submit_attestation` |
| Visitor | the shared principal `buyer` | a mandate for `request_quote` and `reserve_allocation` |
| Merchant user or key | the signed-in user, or a named principal with `settings.write` (write) or `orders.read` (read) | a mandate for the user |

A shop may choose the principal's ID itself; the account ID as `partyRef` is what connects it to the customer. The normal checkout books its agreement for that principal and needs no mandate.

A storefront quote takes its price from the offer's parameters, or from the model's if the offer states none: `priceMinor` (or `unitMinor`, `basePriceMinor`), `taxBps` (or `taxRateBps`, as the DTC blueprint declares it) and `currency`. **Without a rate a quote carries no tax**, so state it for every taxed offer. The currency falls back to the mandate's `budgetUnit`, then to `EUR`. The evaluator is the Wasm component the model pins under `pinnedPorts` by port, version and digest, otherwise the built-in linear one.

### Who settles an obligation

A model states for each obligation who owes it (`debtorParty`), what it is (`typeUri`) and what settles it (`triggerKind`). A customer can attest an obligation on the storefront only if they owe it, `triggerKind` is `manual` or `attestation`, and the second part of `typeUri` is not `ledger`, `effect` or `allocation`. The debtor `buyer` is the principal the agreement was quoted for; a further party answers only for obligations that name its principal. Postings, external effects and capacity stay with the shop, and the action space leaves them out for customers. In the [DTC blueprint](../profiles/dtc-retail/blueprint.json) that covers the receivable (`veyndo:ledger:receivable`), the payment (`veyndo:effect:psp.capture`) and the reserved stock.

**For model authors:** declare every payment, deposit and posting in the `ledger` or `effect` family and always set `triggerKind`; an omitted one means `manual`. The kernel reads the declared type and trigger, not the name or the payload, and the compiler does not check them yet. The storefront treats an unknown trigger as the shop's.

---

## 3. Twelve Composable Profiles (`D02`–`D13`) & Recursive Sub-Models

All twelve verified business-model families run through the exact same declarative planner (`crates/host/src/profile.rs` and `crates/host/profiles/*.json`) with **zero hardcoded model switches**:

### Reference profiles and historical channel traces

| Family | Profile ID | Source | Key Primitives Used | Reference channels |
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

| Surface | What the prototype does | What still requires design |
| --- | --- | --- |
| Storefront | Renders offers, time slots, entitlements and usage with reusable React parts, on the business-model page and as sections of a designed page. `GET /store-api/account/commerce` returns a signed-in customer only their own entitlements and usage. | The page still decides how to combine controls and which lines to submit. |
| Studio | Selects a profile and channel, compiles a task plan and inspects actions. | A generated task plan is only one part of an operator workspace. |
| Embed | Exposes storefront parts as custom elements. | The embedding application provides the surrounding journey. |
| Glass | Builds a complete page per shop and surface in three directions (`editorial`, `utilitarian`, `expressive`). A version goes live only with a measured build and a signed browser audit of its digest, see [Glass experiences](glass-experiences.md). | The checks cover layout, axe rules and keyboard use. Whether a design suits the brand remains a human decision. |

The [task compiler](../crates/host/src/action_space.rs) builds the tasks from the [resolved plan](#one-plan-for-every-channel). The tasks and operations of a native capability are declared by its module, those of a bound app by its actions. A capability that nobody declares stops the plan; it never becomes a guessed task.

### Browser captures · 21 December 2026

[Sale](assets/readme/v4-sale.png) · [Rental](assets/readme/v4-rental.png) · [Mobile](assets/readme/v4-mobile.png) · [Studio in German](assets/readme/v4-studio.png)

These are Chromium renders of the storefront page and Studio manager at [ab46468b](https://github.com/veyndo/veyndo/commit/ab46468b) with sample inputs. The Studio example uses the modular UI test fixture. The sample amounts illustrate rendering only. No payment, stock change or release approval occurred. [Initial capture](https://github.com/veyndo/veyndo/actions/runs/50750909043) · [Profile switch and Studio capture](https://github.com/veyndo/veyndo/actions/runs/50751145360)

## 5. Developer Workflows: CLI, Native MCP & Typed SDKs

### CLI (`veyndo model …`)

Built directly on `sdks/rust` (`veyndo-sdk`), every terminal command calls the same public API/MCP contracts:

```bash
# Authenticate cleanly without putting secrets in shell history
veyndo login --email owner@shop.example --password-stdin < .pwd

# Generate deterministic TaskSpec plans for any profile and channel
veyndo model plan combined-messdienst storefront
veyndo model plan marketplace admin

# Discover only goal-relevant permitted tools without loading every schema upfront
veyndo model discover entitlement
veyndo model discover splits

# Compile a custom recursive business-model definition JSON
veyndo model compile ./my-combined-model.json

# Inspect live server readiness & four-tier verification status
veyndo model release-status
```

### Goal-Based MCP Discovery (`POST /mcp`)

Instead of overwhelming an agent context window with all tool schemas, agents call `commerce.tools.discover` (e.g. `{"q": "metering"}`) first and receive only the permitted tool definitions matching their tenant role, delegation budget, and goal. See [`sdks/typescript/examples/modular-app.ts`](../sdks/typescript/examples/modular-app.ts) for an end-to-end external integration example.

### Secret-Free Tenant Handover (`handover/export` & `handover/import`)

- `POST /api/merchant/commerce/handover/export` requires explicit human operator approval (`operatorApproved: true`), strips synthetic/demo records and temporary tokens (`containsSecrets: false`, `syntheticDataStripped: true`), and produces a portable bundle of compiled models and `TaskSpec` definitions with their digests. Only published content leaves the shop: a profile that differs from the published model answers `409`.
- `POST /api/merchant/commerce/handover/import` validates secret absence, recomputes every digest and resolves the model against the target shop before importing definitions into it, so a second engineering team can own and evolve the model independently. A bound app has to be installed and active there. Other combined offers in the bundle are published as well if they have a plan in the target shop; the rest is stored and can be published later. The import answers `409` for a stopped plan, and for other content under a version that already exists.

---

## 6. Verification & Further Reading

- Architecture Proofs & Progress: [`plans/agent-commerce/README.md`](plans/agent-commerce/README.md), [`evidence/modular-commerce-p03.md`](evidence/modular-commerce-p03.md), [`evidence/modular-commerce-p12.md`](evidence/modular-commerce-p12.md), [`evidence/modular-commerce-release.md`](evidence/modular-commerce-release.md)
- Component Contracts & Dependencies: [`module-contracts.md`](module-contracts.md), [`component-dependencies.md`](component-dependencies.md), [`architecture.md`](architecture.md)
- Contracts, SDKs & CLI: [`sdks.md`](sdks.md), [`cli.md`](cli.md), [`api-style.md`](api-style.md)
- Live Release Readiness Endpoint: `GET /api/merchant/commerce/release/status` (reports `VerifiedClean`, `VerifiedWithLimits`, `Unverified`, `Excluded` alongside live route, operation, and component counts)
