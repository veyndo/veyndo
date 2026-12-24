# src

The commerce server. It starts the processes, registers the routes and connects the components in `components/` and the crates in `crates/`; their rules and tables stay with them. The Store and Admin APIs, MCP, GraphQL and the purchase protocols call the same operations.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`agent_checkout.rs`](agent_checkout.rs): Shared glue of the agent purchase protocols (ACP, UCP): verify the agent's signature, find a payment method that charges its credential, set the native checkout selection and place the order through the native checkout with the purchase presented to the payments owner.
- [`agent_host.rs`](agent_host.rs): The server side of the agent port: native capabilities, installed app tools, consent-bound preferences, studio order facts, the native work vocabulary, proposal admission and the shop twin simulation.
- [`agent_runs.rs`](agent_runs.rs): Durable continuation extends native tasks; the intelligence component owns admission, controls and run storage, the server executes runs over its tools.
- [`bootstrap.rs`](bootstrap.rs): Startup, schema setup with release grants, persisted extensions and outbox worker.
- [`brand_redirect.rs`](brand_redirect.rs): Move browser pages to the configured domain while retaining integration and checkout endpoints.
- [`browser_reads.rs`](browser_reads.rs): Cross-origin calls of the public Store API, limited to the operations in contracts/browser-reads.json.
- [`capabilities.rs`](capabilities.rs): Shared HTTP/MCP capability dispatch and tool authorization.
- [`cart_mutation.rs`](cart_mutation.rs): Optimistic cart mutations and quantity normalization.
- [`cart_price.rs`](cart_price.rs): Authoritative quantity pricing and localized checkout quote assembly.
- [`cart_routes.rs`](cart_routes.rs): Store API cart and order route adapters.
- [`cart_storage.rs`](cart_storage.rs): Cart creation, loading and input validation.
- [`catalog_routes.rs`](catalog_routes.rs): Health and localized catalogue HTTP routes.
- [`checkout_handoff.rs`](checkout_handoff.rs): Single-use checkout transfer is owned by the checkout component; the server projects the redeemed cart.
- [`checkout_page.rs`](checkout_page.rs): The existing checkout may be framed only by its registered tenant/channel storefront.
- [`concierge.rs`](concierge.rs): Read-only storefront shopping advisor.
- [`customer.rs`](customer.rs): Buyer sign-in route and the server side of its port; the customers component owns credentials, cart binding and rotation.
- [`demo_catalog.rs`](demo_catalog.rs): Public synthetic fashion template; provisioning copies only this versioned fixture into a new tenant.
- [`eis_access.rs`](eis_access.rs): Who calls: resolves merchant credentials, customer sessions, employees of a company, linked agents and visitors to the kernel principal, role and proven agreement the EIS dispatcher enforces, and decides whose entitlements a storefront caller reads.
- [`events.rs`](events.rs): The outbox event schema registry: every component's typed payloads, their consumers and the contracts generated into `contracts/events/`.
- [`extensibility.rs`](extensibility.rs): Extensibility routes: custom types and values, webhook subscriptions, bulk exports and OAuth client credentials, each served by its owning component.
- [`extensions.rs`](extensions.rs): Merchant catalogue route and the business policy routes; the apps component owns policy activation and state.
- [`feeds.rs`](feeds.rs): Product feed routes: the Studio feed endpoints under the catalog rights and the signed public file that shopping surfaces pull.
- [`foundation.rs`](foundation.rs): Application dependencies, error responses and request context helpers.
- [`glass_ops.rs`](glass_ops.rs): Live side of Glass experiences (artifacts, atomic CAS promote and rollback, the served frame), the signed PSP webhook, traces of kernel calls kept in memory without personal data, and read-replica lag routing.
- [`glass_ops_build.rs`](glass_ops_build.rs): The one way to build a Glass experience: runs, resumed runs, SDK upgrades, custom frontends, studio edits and imports all derive mandatory operations, language and protected regions here and queue the result for measurement.
- [`glass_ops_checks.rs`](glass_ops_checks.rs): What is known about a Glass build run: the request, the source guard, the measured build and the browser audit.
- [`glass_ops_handover.rs`](glass_ops_handover.rs): Portable handover of a business without the fields that are named like a secret: signed export of models, offers, evaluators, pools and experiences, and the import that rebuilds the experiences for the receiving shop.
- [`glass_ops_psp.rs`](glass_ops_psp.rs): `effect.psp`: kernel effects that move money become commands of the shop's one payment ledger.
- [`glass_ops_quality.rs`](glass_ops_quality.rs): Protocol of the Glass quality runner (`scripts/glass_qa_runner.py`): it leases queued runs, returns the isolated build and the browser measurement of the exact digest, and only its signature is accepted.
- [`glass_ops_studio.rs`](glass_ops_studio.rs): HTTP routes for Glass Studio: custom frontends and targeted edits of single regions.
- [`lib.rs`](lib.rs): The crate root: declares the modules and reexports the pricing, context, sandbox, graph and inference crates.
- [`localization.rs`](localization.rs): Shop locale resolution, translated catalog hydration and non-mutating merchant quote.
- [`main.rs`](main.rs): Process lifetime only.
- [`mcp.rs`](mcp.rs): Typed MCP schemas and JSON-RPC transport.
- [`migrations.rs`](migrations.rs): Schema setup, separate from serving: applies the component baselines and then the forward migrations in their global order under one advisory lock, and records each one with its checksum.
- [`modular_commerce.rs`](modular_commerce.rs): Host HTTP routes uniting PostgreSQL-backed modular commerce primitives (models, agreements, capacities, entitlements, rentals, metered usage, settlement splits, reconciliation, live TaskSpecs, design plans, handover and release checks).
- [`modular_commerce_v4.rs`](modular_commerce_v4.rs): HTTP endpoints for capability validation, lifecycle scheduling, the model matrix summary and spec compilation.
- [`onx.rs`](onx.rs): onX (Order Network eXchange) 1.0.0 MCP server over streamable HTTP: partner admission, the onX tool catalogue and JSON-RPC; tools call the owning operations.
- [`order_checkout.rs`](order_checkout.rs): Native checkout entry used by Store API, Studio, agents and POS.
- [`order_routes.rs`](order_routes.rs): Merchant order read route; the orders component reads and projects the orders.
- [`outbox.rs`](outbox.rs): Durable outbox and audit projection worker.
- [`page_shell.rs`](page_shell.rs): The HTML document of the native interface, with the public addresses of this installation.
- [`ports.rs`](ports.rs): The server's implementations of component ports whose owners the declaring component may not depend on; one file per declaring component.
- [`project.rs`](project.rs): Validate the compiled module catalog against the canonical operation registry before host startup.
- [`proposal_routes.rs`](proposal_routes.rs): HTTP proposal approval and the merge a person reviews before it.
- [`provision.rs`](provision.rs): Release provisioning on the migration-owner connection (`--provision`, and the grant part after every migration): grants every schema object to the existing runtime group and connector login, configures and activates database authority, verifies the result and optionally bootstraps the first operator.
- [`relocation.rs`](relocation.rs): A running shop leaves its host with everything it owes.
- [`routes.rs`](routes.rs): HTTP transport registry; domain behavior lives in dedicated modules.
- [`runtime_config.rs`](runtime_config.rs): Immutable process configuration, validated once at startup.
- [`sandbox_cache.rs`](sandbox_cache.rs): Tenant business policy preparation; the apps component owns the policy and its bounded compilation cache.
- [`security_headers.rs`](security_headers.rs): Common browser defenses on successful responses and errors, including reverse-proxy HTTPS deployments.
- [`seed.rs`](seed.rs): Idempotent synthetic template catalogue initialization.
- [`shop_domains.rs`](shop_domains.rs): Resolve configured shop subdomains before authentication; reject unknown hosts and conflicting scopes.
- [`store.rs`](store.rs): The server's own SQL: shop provisioning across components, the operator control plane, the shops that move, the migration runner, release grants, process-level checks and the statement statistics view.
- [`storefront_islands.rs`](storefront_islands.rs): Server-rendered storefront-kit islands for deep-linked product pages.
- [`storefront_pages.rs`](storefront_pages.rs): Deep-link HTML transport for stable SKU URLs with optional localized SEO slugs.
- [`studio.rs`](studio.rs): Verified merchant overview facts consumed by the chat and activity views.
- [`workers.rs`](workers.rs): Independently deployable worker roles; leases and durable receipts coordinate replicas.

Folders with their own page: [accounts](accounts/README.md), [apps](apps/README.md), [assets](assets/README.md),
[auth](auth/README.md), [b2b](b2b/README.md), [bin](bin/README.md), [capabilities](capabilities/README.md),
[categories](categories/README.md), [checkout](checkout/README.md), [cognition](cognition/README.md),
[commerce](commerce/README.md), [currencies](currencies/README.md), [developer](developer/README.md),
[documents](documents/README.md), [history](history/README.md), [legal](legal/README.md),
[marketing](marketing/README.md), [mcp](mcp/README.md), [operations](operations/README.md),
[payments](payments/README.md), [performance](performance/README.md), [platform](platform/README.md),
[pos](pos/README.md), [staging](staging/README.md), [studio](studio/README.md),
[translations](translations/README.md), [ucp](ucp/README.md).

The other folders:

- `acp/`, `agent_gateway/`, `onx/`: the Agentic Commerce Protocol, the gateway for personal agents and the onX order network, each as an adapter of the native operations.
- `agent_runs/`: executes saved agent runs, simulated roles and reviewed work with the server's tools.
- `api_v1/`: translates `/v1` requests into the existing routes ([API style](../docs/api-style.md)).
- `eis_access/`: which agreements and orders a caller has proven as their own.
- `extensibility/`: custom types and custom field values.
- `graphql/`: the storefront and merchant schemas.
- `migrations/`, `store/`, `workers/`: the schema order, the server's own SQL and the worker roles.
- `modular_commerce/`: business models, offers, agreements, mandates, records, due work and record lists ([owners](../docs/source-map.md#business-models-agreements-and-their-owners)).
- `outbox/`: retention of delivered events.
- `ports/`: what components need from owners they may not depend on, one file per declaring component.
- `project/`: the compiled modules, the installed apps and their capability contracts.
- `relocation/`: a shop that moves to another installation.
- `sharing/`: capabilities a shop shares with the other shops of an installation.
- `shop_domains/`: hosted frontends and their editor.

The [source inventory](../docs/module-inventory.md) is checked in CI. [The source map](../docs/source-map.md) names the owners, and [testing](../docs/testing.md) describes actual coverage and limits.

## Open JSON

Server files read and write stored documents through typed views (`veyndo_core::document::view`,
lenient fields) and typed patches (`document::merge`). The following values stay `serde_json::Value` because their shape is open by contract;
the typed views carry them through unchanged:

- `history/restore.rs` `Snapshot.data`: an audited row snapshot of any entity; each entity's own
  save handler validates it on replay.
- `apps/data.rs` `SiteRecord.fields`, `marketing/app_flows.rs` `InputSchema.properties` and the event
  an app action receives: app-declared data and schemas, validated by the app platform.
- `apps/job_import.rs` `ImportInput.record` / `options`: the source record and approved options of
  an import job, admitted by the native import operations.
- `developer/generation.rs` and `developer/routes.rs` `manifest`: model output or an agent's app
  definition, repaired and validated by the app generation contract before it is saved.
- `marketing/flow_actions.rs` order action arguments: the merchant's stored action configuration,
  validated by the flow action schema; the flow adds the typed `OrderActionArgs`.
- Passthrough parts of projections (`studio.rs` overview facts, `checkout/session_quote.rs`,
  `cart_mutation.rs` and `catalog_routes.rs` quote parts, `catalog_routes.rs` product elements):
  documents owned and shaped by another component, forwarded without interpretation.
- `bin/` conformance and comparison drivers: test-case values handed to the policy under test.
