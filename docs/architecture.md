# Architecture: components, kernel and data

Veyndo is one Rust server, one connector service and one frontend on PostgreSQL. The
code is divided into 22 components. Each owns its rules and, where it has them, its tables
and its screens. Above them a compiler turns a business model into offers, tasks and pages;
below them an economic kernel records what was agreed and what is still owed.

| You want to know | Read |
| --- | --- |
| how one request, a checkout or a payment runs | [Production architecture](production-architecture.md) |
| which file owns something and which suite checks it | [Source map](source-map.md), [module inventory](module-inventory.md) (generated) |
| which component may use which | [Dependency report](component-dependencies.md) (generated) |
| how business models are described and sold | [Modular business models](modular-business-models.md) |
| what is accepted and what is open | [Status](status.md) |

`components.json` is the checked version of this page. `scripts/components.py`, part of the
required structure check, refuses a source file or table without an owner, an undeclared
dependency, two components that depend on each other and a [counter](#the-dependency-rule-and-ports) that grows.

## From an idea to a running business

[![From a stated need through model, pages and apps, a sandbox release and kernel agreements to a measured result](assets/architecture/business.svg)](assets/architecture/business.svg)

1. **Say what you need.** The AI workspace answers a need with one
   verdict: use what exists, combine it, install an app, take over what another shop offers,
   build one, or refuse with a reason. The answer is
   checked against the [system index](business-capabilities.md#capability-contracts-and-the-system-index) and the rights of the person who asks. You
   can also choose business models, apps and pages by hand in Studio.
2. **Compile the business.** A [model](modular-business-models.md) combines promises such as
   sale, rental, subscription, usage and shared payment. The compiler checks units,
   dependencies and rights and gives the version a [digest](model-digests.md). Storefront,
   portals, Studio tasks and agents read the same plan. Apps bring data, views, actions and
   checkout rules; a version made in App Studio needs five reviews of exactly its digest.
3. **Release from a sandbox.** Model, offers, pages, apps, flows and settings are changes of
   one private copy of the shop. A release publishes the chosen ones together or not at all,
   says how many agreements stay open on the old version and
   [records every part](model-digests.md#release-manifests). It can be
   [taken back in one step](modular-business-models.md#take-a-release-back).
4. **Keep the promises.** Each order binds one agreement of the version on sale. Its terms
   stay when the offer changes. Work outside the system, such as charging a card, starts from
   a stored event or job. What a provider does counts only when the provider confirms it; a payment
   the shop takes itself is confirmed by the merchant or the register.
5. **Measure.** Goals have limits, a budget and one honest result:
   [improved, taken back or not provable](knowledge-workspace.md#goals-and-experiments).
   [Simulated customers, businesses and a simulated year](customer-scenarios.md) run on the
   same operations in a private sandbox.

## The economic kernel

`crates/kernel` knows seven concepts and no business model by name: a **principal** acts under
a mandate, an **allocation** holds something scarce, a **valuation** prices it, a **binding**
fixes the deal, **obligations** say what is owed, the **ledger** balances entries and
**effects** track work outside the system. [Why it is separate](adr/0001-atomic-economy-microkernel.md).

- **Written together.** Payments, order changes, agreements, checkout, stock, capacity, access
  rights, rentals and deposits, metering, shares, payouts and refunds write their kernel record in
  the transaction of the row they change. If the kernel refuses, that change rolls back too.
- **One agreement per order.** This holds for the checkout, a renewal, a register, a partner and an
  import. An order of an earlier release gets its agreement with its first change.
  Every operation finds it through one resolver, whether it names the order, `agr_<order>` or
  the kernel ID. The port is `OrderKernel` in `components/orders/src/ports.rs`.
- **Honest answers.** A response says `authority: "kernel"` only when the call wrote or read
  a kernel row, and names it. Reading an agreement reports `kernel`, `dual_drift` when both records
  differ, or `legacy_unmigrated` for a row without a kernel record; see `parity.mismatches`.
- **History that can be replayed.** Each change appends to `kernel_state_events`. A trigger refuses
  updates and deletes, except to replace a buyer's name by a reference and to delete a shop that
  has moved away. A replay rebuilds states, balances and bound budgets and names each row
  that differs: `?verify=replay` on an order projection, `veyndo-kernel --replay <tenant>`
  on the command line.
- **Stock is the exception.** The product row decides whether goods are available; the
  kernel pool is written beside it and [compared](modular-business-models.md#stock-in-the-kernel).

[`value-tables.json`](../value-tables.json) lists the kernel path of every table with money,
rights, stock or obligations; the structure check fails for a table without one.
[Mandates, budgets and approvals](kernel-authority.md) explains who may bind what.

## How the parts connect

```mermaid
flowchart TB
  subgraph Clients["Clients"]
    ST["Studio and storefront<br/>frontend shells and component UI"]
    AG["Agents and MCP clients"]
    EXT["External storefronts and SDK"]
  end
  subgraph Server["Commerce server (one Rust binary)"]
    HTTP["HTTP routes<br/>component http modules"]
    PROTO["Protocol adapters<br/>MCP · UCP · ACP · GraphQL · /v1"]
    HOST["Host: route registry, workers,<br/>port implementations"]
    subgraph Comp["Components"]
      SVC["service/ use cases"]
      DOM["domain/ pure rules<br/>(Lean-proved where bound)"]
      STO["store/ checked SQL"]
      PORTS["ports.rs<br/>what a component needs"]
    end
    KERNEL["Economic kernel<br/>agreements, obligations, ledger"]
    FLOW["Workers, also as own processes:<br/>flows, billing periods, payment jobs, app events"]
    GATE["Permission-aware app gateway,<br/>bounded Wasm apps"]
  end
  subgraph Data["PostgreSQL"]
    TABLES[("Component tables<br/>forced row security")]
    OUTBOX[("Outbox")]
  end
  subgraph Services["Separate processes"]
    CONN["Connector service<br/>(Rust, provider crates, own queue tables)"]
    APPS["Hosted app services"]
  end
  PROV["Providers: mail, payments,<br/>carriers, models"]
  QA["Page builder and page verifier<br/>measure a page before it goes live"]
  ST --> HTTP
  EXT --> HTTP
  AG --> PROTO
  HTTP --> SVC
  PROTO --> SVC
  HOST -. "implements" .-> PORTS
  SVC --> DOM
  SVC --> STO
  SVC --> PORTS
  SVC -->|"same transaction"| KERNEL
  KERNEL --> TABLES
  STO --> TABLES
  STO -->|"same transaction"| OUTBOX
  OUTBOX --> FLOW
  FLOW --> GATE
  FLOW -->|"payment jobs"| CONN
  GATE --> CONN
  GATE --> APPS
  CONN --> PROV
  APPS --> PROV
  SVC -->|"AI models"| PROV
  QA -->|"fetches drafts, returns signed audits"| HTTP
```

A purchase runs inside one component transaction: checkout prices the cart through
pricing, reserves stock through inventory, binds the agreement in the kernel and writes the
order and its `order.placed` event to the outbox in the same commit. Mail and other app
actions start from the committed event: the Flow Builder picks it up, the app gateway admits
the call with the app's declared permissions and the connector service or an app
delivers it. Order email follows exactly that path (checkout → outbox → Flow Builder →
app gateway → connector → PostgreSQL delivery queue → provider). Captures, voids and refunds are
stored jobs of the payment worker. The embedded payment page of a provider and the answer of an
AI model are requested directly, outside the checkout transaction. No component sends
mail, calls a payment provider or a model from inside a checkout lock.

## The 22 components

| Component | Owns | Source |
| --- | --- | --- |
| core | Errors, request context, database scope and row security, outbox, admission, caches, business digests, merging of documents, the kernel | `components/core`, `crates/kernel`, `crates/runtime`, `crates/ui-catalog` |
| identity | Merchant accounts, memberships, sessions, MFA, roles, integration keys, route policy | `components/identity` |
| shop | Shop configuration, domains, legal texts, settings writes, the operator control plane | `components/shop`, `crates/geography` |
| catalog | Products, categories, media, reviews, translations, catalogue reads, product files | `components/catalog` |
| inventory | Stock, reservations and their release, capacity windows, supply and supplier links | `components/inventory` |
| pricing | Money, price calculation, discounts, currencies, taxes, customer groups, usage metering and tariffs | `components/pricing` |
| shipping | Delivery methods, destinations, delivery splits, carrier booking | `components/shipping` |
| checkout | Cart, quote, checkout transaction and order placement | `components/checkout` |
| customers | Customer accounts, sessions, addresses, erasure, the merchant customer directory | `components/customers` |
| orders | Order state machine, fulfilment, rentals, access rights, withdrawals and returns, documents, record lists | `components/orders` |
| payments | Payment ledger, captures, refunds, unclear results, disputes, shares and payouts, provider workers | `components/payments` |
| marketing | Rules, coupons, promotions, flows, sales channels | `components/marketing` |
| b2b | Companies, budgets, approvals, quotes, procurement | `components/b2b` |
| pos | Point-of-sale register adapters | `components/pos` |
| apps | App packages, managed data, UI surfaces, Wasm extensions, App Studio versions and reviews, shared capabilities, webhooks | `components/apps`, `crates/apps` |
| automation | Deterministic rule evaluation and flow graphs | `crates/automation` (vendored), `crates/flow-graph` |
| inference | Model provider adapters, inference budgets, prompt provenance, image generation; no commerce write capability | `crates/cognition` |
| intelligence | Shop knowledge, retrieval, planner and saved runs, goals and experiments, simulated customers, businesses and years | `components/intelligence` |
| studio | Merchant overview, saved views, reports, imports and exports, private sandboxes, releases and their manifests, Glass experiences, history, manual orders | `components/studio` |
| protocols | MCP, UCP, ACP, onX, GraphQL, `/v1` and the shared capability dispatch: adapters without business rules | `src/mcp`, `src/ucp`, `src/acp`, `src/onx`, `src/graphql`, `src/api_v1`, `src/agent_gateway`, `src/capabilities` |
| host | Process entry, route registry, worker roles, schema setup, port implementations, the compiler of business models, moving a shop, command-line tools | `src/` (the rest), `crates/host`, `crates/modules`, `crates/port-contracts`, `crates/load` |
| connectors | Standard provider services and their delivery queue in a separate binary | `extensions/services/connectors`, `extensions/services/connector-runtime`, `extensions/apps/<app>` |

Every table belongs to exactly one component. `connectors` runs as its own process with its own
tables; `shipping`, `pos`, `automation`, `inference` and `protocols` own none. The
[dependency report](component-dependencies.md) counts sources, tables and dependencies.

## Inside a component

```text
components/<name>/
  Cargo.toml          the crate veyndo-<name>
  src/
    lib.rs            the public interface, nothing else
    types/            ids, DTOs and enums (serde)
    domain/           pure rules without I/O; some of them call Lean-proved rules
    store/            the only place with SQL (queries checked at compile time)
    service/          use cases: transaction, rules, events
    http/             thin route handlers over the services
    ports.rs          traits for what the component needs from others
  migrations/         0001-baseline.sql and numbered forward files: this component's tables only
  tests/              properties, domain mutants, port test adapters
  ui/admin/<area>/    Studio screens of this component
  ui/storefront/<area>/ storefront screens of this component
```

Not every component needs every folder: `core` has no `domain/`, `shipping` and `pos` own no table and
therefore no baseline, and `core`, `inventory`, `pricing` and `shipping` have no screens. Files have no length
limit; Clippy limits the length of a function instead (`clippy.toml`).

## The dependency rule and ports

A component depends on `core` and on the public interface of the components it lists in
`uses`. Cargo refuses a crate cycle, and `scripts/components.py` refuses a mutual pair,
including pairs that would only appear through server files; there are none left.

When a component needs something from a component above it, or from the server, it
declares a trait in its `ports.rs` and the host implements it. Examples:
`veyndo_pricing::ports::ShopSettings` (settings and revision for a shop and channel),
`veyndo_shop::ports::SettingsGuards`, `veyndo_payments::ports::Gateway`,
`veyndo_customers::ports::Purchases`, `veyndo_intelligence::ports::PublicEgress` and
`veyndo_studio::ports::ReleaseHost`. Sixteen components declare such traits.

A component reaches another component's table only through that component's store
functions or a port. The read accesses that remain are listed in `foreign_tables` of
`components.json`, each with a written reason. None of them writes. The check refuses an entry
without a reason and a write that is declared as a read.

Four counters in `components.json` only fall: files with glob imports, untyped JSON field
accesses, SQL outside a `store/` folder and statements built at run time.

## Server and protocol adapters

The server binary (`src/main.rs`, component `host`) declares modules and `main`. It builds
the router from the component routes, starts the worker roles, sets up the schema and
implements the ports. `App` only composes component-owned state (`veyndo_core::State`,
inference, the app runtime and identity state). The adapters of `protocols` translate their
inputs to the same component operations the HTTP routes call; they do not own a price, stock
or order rule.

One process can serve HTTP and run every worker (`PROCESS_ROLE=all`), or each role runs on
its own. Workers close billing periods, mark late obligations, execute payment commands,
deliver app events, run flows and project knowledge. [How to run them apart](quickstart.md#run-setup-http-and-workers-separately).

## Frontend

`frontend/` builds one tree. `frontend/src/` holds the entry, the Studio and storefront
shells, the operator console, shared building blocks and `kit/` (design tokens, UI parts,
the generated API client and the query layer). Every screen lives with its component in
`components/<name>/ui/{admin,storefront}/<area>`; thirteen components have screens.

- The navigation of Studio follows the active business models and the rights of the member
  ([Studio interface](studio-interface.md)).
- The request functions of the screens take an `ApiPath`, derived from the generated route
  catalogue, so a path the server does not mount does not compile. A few direct `fetch` calls,
  such as the health check, are outside this type.
- The architecture check refuses a component UI import against the `components.json`
  dependency direction. The order page shows payment commands through the first-party
  slot `admin.order.payment` instead of importing payment code.
- Stylesheets take their colours from design tokens; the check refuses colour literals.
- Generated pages run in a sealed frame. A version goes live only with a measured build and a
  signed browser audit of its digest ([Glass experiences](glass-experiences.md)).

See [frontend/README.md](../frontend/README.md) and the [kit](../frontend/src/kit/README.md).

## Data, queries and the schema

PostgreSQL holds all commerce state, connector configuration and queues. Every tenant
table forces row security ([tenant isolation](tenant-isolation.md)). It takes effect when the server
signs in as a non-owner, `NOBYPASSRLS` role, which the hosting setup in `deploy/compose.yaml`
requires. The local start scripts sign in as the database superuser, which bypasses it. Qdrant
holds knowledge vectors only.

- **Checked queries.** Store functions use `sqlx::query!`/`query_as!`, checked at compile time
  against the committed `.sqlx` cache (`SQLX_OFFLINE`); `scripts/sqlx_cache.py --write`
  regenerates it from the schema and the `sql_prepare` suite fails on drift. The few lists with
  free filters build their statement with `QueryBuilder`; every other static statement is
  prepared against the schema by `scripts/sql_prepare.py`.
- **Typed JSON.** Stored documents and request bodies are read through typed views
  (`veyndo_core::document::{view, lenient, Raw, merge}`); `scripts/testing/typed_inputs.py`
  refuses a new untyped reader.
- **One baseline per component.** `components/core/migrations/0000-foundation.sql` holds the
  extensions, the `veyndo_authority` schema and the shared functions; each component's
  `migrations/0001-baseline.sql` creates only its own tables. `src/migrations/schema.rs` lists
  the files by number, then in the global order: core first, then by `uses`.
- **Forward migrations upgrade production.** Since the 27 November go-live every schema
  change is a numbered file (`0002-…`) in the owning component, checksummed in the ledger
  and written expand/contract so the previous release keeps serving. Databases of the
  pre-baseline incremental release are still refused. Demo data lives in `fixtures/demo/`.

The `schema_baseline` suite proves that a fresh installation equals the normalized schema
and starting rows of "baselines + all forward migrations" (`fixtures/schema/reference.sql`);
`schema_upgrade` proves that the previous release's database reaches the same schema with
its data intact. Details: [Rust services](rust-services.md#forward-migrations).

## Events

Each component writes its events to the PostgreSQL outbox in the same transaction as
the change. Four lanes consume them, each with its own checkpoint: `flows` (Flow
Builder jobs), `apps` (leased app deliveries), `cognition` (order observations) and
`audit`. Connector actions are reached from those lanes through the app gateway; payment jobs
call the payment provider through an interface of their own (`src/payments/remote.rs`).

Events are a versioned contract:

- **Typed payloads.** Every event a component publishes is a struct declared with
  `veyndo_core::event!` in the producer's `types::events` module. The macro derives
  the serde shape and the JSON Schema from one field list. Rust code publishes only
  through `veyndo_core::events::emit`, `emit_as` or `emit_id_as`, which also refuse a
  kind the type does not declare. Database triggers write six kinds, for example
  `agreement.committed`; the registry declares them too. Each producer module has a test that
  compares the stored JSON with the expected one.
- **Registry.** `src/events.rs` collects the payload types of all components and derives
  each kind's consumers from their own sources: the Flow catalogue, the cognition lane
  and the bundled app manifests. It renders one schema per kind and version into
  [`contracts/events/`](../contracts/events/index.json) (`<kind>.v<N>.json`). A kind
  published by several producers gets one merged schema: the union of fields, the
  intersection of required fields and an `anyOf` of the producer variants. App-defined
  events (`app.{app}.{event}`) and the events of vendored app storage are listed as
  such in `index.json`. `veyndo --event-contracts` prints the files, and a unit test
  fails when the checked-in files drift.
- **Compatibility.** `scripts/event_contracts.py` records every published version in
  `contracts/events/published.json`. It fails on a removed or renamed field, a type
  change, a newly required field or a dropped guarantee, unless a new version is
  published next to the frozen one. A version 2 or later payload carries
  `schemaVersion`. New optional fields are compatible. The same check refuses outbox
  writes that bypass the typed functions. It runs in the quick job `admission` of
  `.github/workflows/verify.yml` and as the tooling suite `event_contracts`.

The [read-model plan](plans/2026-11-27-read-models.md) builds on these contracts to
replace the remaining cross-component table reads.

## Moving a business

A running shop can leave its installation: the archive is sealed for the key of the target,
which compares every row, balance and obligation and replays the kernel history before the
shop opens ([how a shop moves](managed-hosting.md#moving-a-running-shop-to-another-installation)).
`move-tables.json` states for every table whether it moves; the structure check fails for a
table without an entry.

## Connector service and apps

The connector binary (`src/bin/connectors.rs`) is process entry only. The service crate
`extensions/services/connectors` composes the shared runtime
(`extensions/services/connector-runtime`: encrypted store, queue, leases, pinned egress,
OAuth) and one `veyndo-provider-<app>` crate per bundled provider in `extensions/apps/<app>/`.
The commerce server calls its app actions through the app gateway and its payment provider
through the payment interface. Providers reach its OAuth
callback and its Stripe webhook directly. It keeps its own tables in its own baseline and
contains no Python. Apps run as bounded Wasm extensions, hosted services or provider crates
behind declared permissions. The Shopware Payments connector and Storyfront stay in their own
repositories; the PayPal adapter (`extensions/apps/paypal`) runs inside the commerce server. See [connectors](connector-component.md) and [app platform](app-platform.md).

## Tests

| Test set | What it shows |
| --- | --- |
| Domain unit tests | The pure rules in `domain/`, tested beside the code |
| Property tests | Money, stock, discounts, state machines, the kernel ledger and the merging of documents hold for generated inputs |
| Store isolation | `store_isolation`: store functions and every table of a shop under a non-owner `NOBYPASSRLS` login; a second shop sees and changes nothing |
| Port contracts | `crates/port-contracts`: one contract set per port, run against the test adapter and the real implementation of the server (four ports) |
| HTTP and MCP contracts | `schema_contracts`: a valid and an invalid case for every catalogued route and tool |
| Mutation testing | `scripts/testing/mutation_domain.py` on `domain/` of five components, on demand; survivors are listed with reasons |
| Coverage floors | A line floor per component for Rust and component UI that a change must not fall below |
| Browser journeys | Merchant, buyer, partner and operator flows in Chromium ([list](testing.md#browser-journeys)) |
| Schema | `schema_baseline`: a fresh installation equals the reference schema; `schema_upgrade`: an upgraded database keeps its rows and reaches the same schema; `schema_upgrade_load`: the previous release sells while the setup runs, is killed and runs out of time; `schema_upgrade_large`: the same with 40,000 orders |

The [testing guide](testing.md) names every registered suite and what it proves.

## Proofs

Lean proves small pure rules in `crates/kernel/src/verified_kernel/`, which some functions in
`domain/` and `store/` call. Among them are the per-order
stock bound, the order state machine over any sequence of requests, capture and refund
bounds, the reviewed checkout revision and total, shop-scoped credentials and signed offers.
Every `domain/` function of pricing, inventory, checkout, payments and orders is either bound
to a proved rule or listed as unproved with a reason. The `formal_differential` suite compares
the compiled Rust rules with the Lean versions on generated cases. Most of the code is not
proved: SQL, HTTP, providers and the screens stay with the tests above.
[What the proofs cover](formal-verification.md) · [Per file, with numbers](proof-coverage.md) ·
[Per domain function](formal-coverage.md).

## Component mirrors

The monorepo is the source of truth. `scripts/component_mirrors.py` generates a standalone
workspace for each of the 19 components with a crate (`target/mirrors/<component>/`).
`--check` shows that each one builds and tests alone, offline, and names every port without a
test adapter, normally because only the server implements it. The mirrors are not published yet. [Component mirrors](component-mirrors.md).

## What is still open

[Status](status.md) lists what the release as a whole still needs. In the architecture itself:

- The kernel does not decide on stock yet; the product row does.
- Provisioning and the host side of the app platform still live in `src/` instead of a component.
- Requests and responses have more than one contract source: typed Rust documents, operation
  contracts and the generated catalogue are kept equal by checks.
- The read accesses to tables of other components are not replaced by
  [read models](plans/2026-11-27-read-models.md) yet.
- Mirrors are generated and checked, but not published.
- Port contract tests cover four ports.
