# Component repositories and release acceptance

Veyndo consists of 22 components inside one repository. This page separates them from the
services that run on their own, and lists what a service and a complete release have to show
before they are accepted. Dated runs are kept in [`docs/evidence/`](evidence/).

- How the components are built and connected: [component architecture](architecture.md).
- Who owns which file and table: [source map](source-map.md).
- What is released and verified: [status](status.md) and the [release notes](current-release.md).

## Two kinds of separation

**Components inside the commerce server.** All 22 components except `connectors` share one
process and one PostgreSQL transaction. That is deliberate: an order, its stock movement
and its outbox event commit together, and no network call may split that commit. 19
components are crates of their own with their own tests; they declare ports for what they
need from others and migrations where they keep tables. `scripts/component_mirrors.py`
generates a standalone repository for each of them. `components.release.json` names the
target repositories (for example `veyndo/catalog`, `veyndo/checkout`, `veyndo/app-platform`)
and the commit the mirrors were generated from. The mirrors are not published to those repositories.
[Component mirrors](component-mirrors.md).

**Versions and contracts.** Every component, including `host`, `protocols` and
`connectors`, has an OpenAPI 3.1 contract in `contracts/http/<component>.openapi.json`
and a semantic version in `components.release.json`. A recorded release moves a
component's major version when its contract breaks a caller, its minor version when the
contract only grows and its patch version when only its sources change; the version
appears in the contract, the mirror's `MIRROR.json` and its `CHANGELOG.md`
(`contracts/changelogs/<component>.md`, written from the commits touching the
component). The TypeScript, Python and Rust clients in `sdks/` are generated from the
combined contract and carry its version. `python3 scripts/component_mirrors.py
--publish --dry-run` prints which repository, branch, tag and package would receive
what; it never pushes. [Contracts and SDKs](sdks.md),
[release flow](component-mirrors.md#versions-changelogs-and-the-dry-run-publish).

**Separately run services.** Some parts run as their own process and talk to the
commerce server only through documented HTTP, MCP or app contracts:

| Service | Contract with the commerce server | Guide |
| --- | --- | --- |
| Connector service | App gateway; own tables and delivery queue | [Connectors](connector-component.md) |
| App runtime and app data service | App contracts, the SDK | [App runtime](app-runtime-service.md), [app data](app-data-service.md) |
| Checkout service | Three commerce host operations (quote, commit, recovery) | [Checkout](checkout-component.md) |
| Knowledge service | Source events and scoped reads | [Knowledge](knowledge-component.md) |
| Automation preview | Scoped rule evaluation over HTTP and MCP | [Automation](automation-component.md) |
| Marketplace and EDI gateways | App records and jobs; orders through orders | [Marketplaces](marketplaces.md), [EDI](edi.md) |
| Payments provider, Storyfront | Generic payment contract; storefront and checkout operations; private repositories | [Payment API](payment-provider-api.md), [Storyfront](storyfront.md) |

The public development repositories are `veyndo/veyndo` (the complete product),
`veyndo/sdk`, `veyndo/apps` and `veyndo/marketplaces`; the
[machine-readable catalog](https://www.veyndo.ai/docs/components.json) lists their
released tags.

## Release acceptance order

Open before the hosted pilot is accepted as a complete release:

1. Match one fresh paid order to its verified capture, Flow, invoice, connector receipt and
   arrival in the reachable test mailbox, in one hosted provider-backed journey through the
   independent Checkout.
2. Measure callback capacity against the configured provider Sandbox before broadening the
   pilot.
3. Accept the release on a fresh installation: all registered suites on one fresh build,
   the two-replica purchase and cancellation regression, a benchmark of the hot path and
   the contents of the production image.

Recorded with evidence: PayPal Sandbox captures matched to refunds, a
delivered catalogue update read back from Knowledge, scoped Automation keys revoked over
HTTP and MCP, five separate workloads on Northflank with signed database scope, matched
load comparisons of native and independent confirmation, and the Connected Shop example.
[Composed release rehearsal](evidence/composed-release-rehearsal-2026-11-10.md).

A database set up from the component baselines is upgraded by expand/contract
[forward migrations](rust-services.md#forward-migrations). A database from before the
baselines is refused.

## CORE: modular transactional commerce

Catalogue, customers, carts, stock, orders, payments, prices, shipping and shop settings are
the components `catalog`, `customers`, `checkout`, `inventory`, `orders`, `payments`,
`pricing`, `shipping` and `shop`. They depend on each other in one direction and reach the
rest of the server through ports. The [source map](source-map.md#commerce-domain-owners)
names the owner of each contract. Agreements, mandates, offers and the double-entry ledger belong
to the commerce kernel in `core`
([owners](source-map.md#business-models-agreements-and-their-owners)). The purchase, refund and
product edit journeys run in the browser (`browser_journeys`); the embedded Storyfront purchase
is part of the release acceptance above.

## CHECKOUT: independent service and UI

The separate Checkout process orchestrates buyer review and sessions; the checkout
component keeps the one order, stock and outbox commit. Native and Storyfront purchases
share the same quote, commit, payment and recovery contract. Open: the hosted paid-order
chain through invoice and delivered mail, and versioned public HTTP/MCP interfaces for the
Checkout service. [Checkout guide](checkout-component.md).

## Cross-component agentic UI

Studio, the storefront and external hosts compose component views through the SDK layout
contract, MCP Apps and OpenUI; the storefront kit is also published as an MCP App. In the
monorepo every screen lives with its component (`components/<name>/ui`) and imports only
along the declared dependencies. [Agentic component UI](agentic-component-ui.md).

## KNOWLEDGE: first complete standalone AI component

Inside the server, knowledge belongs to the intelligence component. The independent Rust
Knowledge service uses its own PostgreSQL database and OAuth introspection for other
applications. Open: one shared retrieval implementation behind source, storage and model
ports, and switching the product to the released service. [Knowledge guide](knowledge-component.md).

## AUTOMATION and CONNECTORS

Rule evaluation and flow graphs are the `automation` component; the hosted preview runs
the same pinned rule source. The connector service is a separate Rust binary composed of
the connector runtime and one provider crate per bundled app, reached only through the app
gateway. [Automation](automation-component.md) · [Connectors](connector-component.md).

## Acceptance for a separately run service

A separately run service is accepted when it:

- starts from its released image with its own configuration, storage and credentials,
  without the commerce process or its tables;
- runs the same authorized operations over HTTP, MCP and the SDK, with validated schemas
  and error codes;
- enforces current actor, tenant and environment authority, including foreign tenants,
  revoked grants and spoofed headers;
- keeps language inheritance, a non-English main language, a fifth content language,
  channel scope and exact minor units;
- handles revision conflicts, duplicate requests, restart, timeout, lost worker leases and
  ambiguous external effects;
- has unit, contract and real-storage integration tests, and an honest compatibility
  matrix with local, CI and hosted evidence recorded separately.

Backup and restore are required. A schema change of a service that holds data is a forward
migration that works while the previous release still serves.

## Complete-product release acceptance

- Boot a clean composition from the exact released component versions (private services
  only through authorized images and contracts).
- Run signup, roles, catalogue and media, search, direct and embedded checkout, return
  URLs, a localized order, receipt, mail, capture and refund through real browser and API
  paths. Locally covered for the native storefront by `browser_journeys`; the hosted run
  is open.
- Repeat the app lifecycle (create, configure, test privately, publish, update, restore)
  through a browser on the hosted stack.
- POS, marketplace import, B2B/EDI, split shipment and cross-channel stock against the same
  shop and last stock unit: done locally with fixture services.
- Service failure and restart, duplicate events, revoked rights and foreign tenants across
  all storage owners: rehearsed locally and on Northflank; the concurrency suite for
  repeated delivery, lease loss and uncertain sends is open.
- Keep README, website, component references, examples and status in line with the
  released artifacts and the actual evidence.
