# src/marketing

Rules, coupons, flows and sales channels at the server. The marketing component owns them; this folder supplies the actions, rights and records only the server knows. [The automation guide](../../docs/automation.md) describes the contracts. HTTP and MCP use the same operations.

- [`app_flows.rs`](app_flows.rs): App flow dispatch uses the same permission/schema gateway as HTTP/MCP, with a stable job key; admission lives in the app platform.
- [`configuration_host.rs`](configuration_host.rs): The server side of saving marketing configuration: actor-private work templates, installed app actions and POS channel setup.
- [`coupons.rs`](coupons.rs): Coupon selection is owned by the marketing component; the server supplies the guarded, priced cart.
- [`flow_access.rs`](flow_access.rs): Every queued flow step rehydrates current membership; stored definitions never preserve revoked privileges.
- [`flow_actions.rs`](flow_actions.rs): Native action schema and permissions use original Core names; no arbitrary SQL, shell or unguarded payment transitions.
- [`flow_jobs.rs`](flow_jobs.rs): PostgreSQL ownership of Flow claims, cursor checkpoints and terminal results.
- [`flow_mutations.rs`](flow_mutations.rs): Local flow mutations journal the effect in the same transaction; customer authority changes revoke existing sessions.
- [`flow_policy.rs`](flow_policy.rs): Flow configuration policy lives in the marketing component; the server lends it templates, apps and channel setup.
- [`flow_text.rs`](flow_text.rs): Shop-language validation and main-language fallback for both simple flows and graphical action nodes.
- [`flows.rs`](flows.rs): Durable order-event flows: conditions, shop notes and AI proposals; no unapproved model mutations.
- [`gateway.rs`](gateway.rs): MCP automation tools call the same tenant-bound handlers and validators as HTTP; no separate mutation semantics.
- [`lifecycle.rs`](lifecycle.rs): Revision-bound deletion and reference admission share HTTP/MCP authorization and tenant locks.
- [`metadata.rs`](metadata.rs): Rule facts of products, customers and orders are saved by the marketing component; this module registers the route.
- [`mod.rs`](mod.rs): Native rule conditions, coupons, durable flows and headless/storefront sales-channel boundaries.
- [`pipeline_runtime.rs`](pipeline_runtime.rs): The pipeline runner is owned by the marketing component; the server supplies the action effects.
- [`routes.rs`](routes.rs): Routes of typed configuration CRUD, rule preview and coupon edits; the marketing component owns their rules.

Owned by a component:

- [`channel_config.rs`](../../components/marketing/src/store/channel_config.rs): Shared transactional channel validation for merchant edits, history restoration and selective release.
- [`customer_facts.rs`](../../components/marketing/src/store/customer_facts.rs): Customer rule authority is loaded by tenant and stable customer ID, with aggregate history and calendar age.
- [`dependencies.rs`](../../components/marketing/src/store/dependencies.rs): Inspect tenant-owned definition references and durable uses before configuration deletion.
- [`line_facts.rs`](../../components/marketing/src/domain/line_facts.rs): Rule line facts use immutable priced lines plus current tenant product metadata; protected values override metadata.
- [`pipeline.rs`](../../components/marketing/src/domain/pipeline.rs): A bounded acyclic flow graph models source-style true/false branches, ordered actions, delays and stop nodes.
- [`promotions.rs`](../../components/marketing/src/store/promotions.rs): Server-authoritative coupons and automatic campaigns, with deterministic discounts and atomic usage limits.
- [`rule_match.rs`](../../components/marketing/src/domain/rule_match.rs): Evaluate typed rule trees against server-owned cart, customer and event facts.

The [source inventory](../../docs/module-inventory.md) lists every module. A listing is not a claim of complete test coverage.

Knowledge source lifecycle and approval events use `veyndo_flow_graph::catalog::EVENTS` for admission, catalog discovery and non-order event projection. Their translated Flow Builder labels come from the knowledge vocabulary. `knowledge_workspace.py` follows real ingestion through an event-field rule into a completed durable flow.

The graphical `knowledge.extract` action uses the document and evidence
owner and the durable pipeline. Optional source/product IDs override
event defaults; quotes remain proposed and require merchant review. Current
rights and the shared daily AI budget apply before provider work.
