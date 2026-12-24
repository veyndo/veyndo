# src/apps

The app platform at the server. The apps component (`components/apps/`) owns packages, records, jobs and permissions; this folder registers the routes, adds what only the server knows and calls the commerce owners.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`action_index.rs`](action_index.rs): Finds overlaps between installed packages, and between packages and native operations: the same port, shopper placement, cart hook, payment method, app route or call contract.
- [`asset_surfaces.rs`](asset_surfaces.rs): App file uploads reuse the product asset parser/store and require the current package plus either callback consent or a surface grant.
- [`capability_binding.rs`](capability_binding.rs): The package side of a capability report: every manifest fact no contract field can carry, keyed by contract id, and the inverse that rebuilds the exact manifest from contracts plus that binding.
- [`capability_contract_bridge.rs`](capability_contract_bridge.rs): Maps one installed app package to the `CapabilityContract`s it really implements: rights, approval, effects and channels come from the package owner's facts, every fact no contract can carry stays in the binding, and whatever is missing is named as a gap.
- [`capability_projection.rs`](capability_projection.rs): Turns capability contracts back into package source: a whole manifest, one new action in a draft, or an update of an existing draft action.
- [`cart_contributions.rs`](cart_contributions.rs): App cart contributions are owned by the apps component; the server projects the configured cart.
- [`configuration_selection.rs`](configuration_selection.rs): Saved selections resolve in the apps component; this module adds the main language of the shop.
- [`consent.rs`](consent.rs): Package approval binds all requested permissions to a reviewed digest; current actor rights apply before every installation path.
- [`core_callbacks.rs`](core_callbacks.rs): Narrow app callbacks delegate to the existing commerce owners and project PII only with separate consent.
- [`core_documents.rs`](core_documents.rs): Dedicated bounded order-document upload requires exact app capabilities, current actor rights and native receipt ownership.
- [`core_exchange.rs`](core_exchange.rs): Generic channel/product projections and imported sales delegate to native owners with explicit app capabilities.
- [`core_extensions.rs`](core_extensions.rs): Namespaced core-object extension contracts live in the apps component; this module adds the native projections.
- [`credentials.rs`](credentials.rs): App keys reuse the core integration-key store, current creator rights, expiry and immutable package digest.
- [`data.rs`](data.rs): Managed app records live in the apps component; this module supplies the record rules of the bundled site builder.
- [`distribution.rs`](distribution.rs): Signed publisher namespaces, package contracts and tenant-local dependency/version gates; the rules live in the apps component, this module supplies offline signing.
- [`egress.rs`](egress.rs): Pinned egress clients live in the apps component; this module supplies the operator's private service origins.
- [`events.rs`](events.rs): App event delivery lives in the apps component; this module supplies its state to the worker and the outbox.
- [`evidence.rs`](evidence.rs): Private provenance-bearing app exports feed merchant retrieval and durable app events; never public PDP answers.
- [`evidence_routes.rs`](evidence_routes.rs): Scoped merchant-only evidence retrieval; sources never enter public product answers.
- [`gateway.rs`](gateway.rs): One permission-aware action gateway serves HTTP, UI and MCP; service egress is operator configured.
- [`hosted.rs`](hosted.rs): Hosted-app installation lives in the apps component; this module adds the connected frontends and their local answers.
- [`install_host.rs`](install_host.rs): The commerce side of an app installation: the configuration lock, flows that survive a replacement, payment methods, price rules and what a replacement takes away from callers.
- [`job_import.rs`](job_import.rs): Reviewed job records use current creator rights and a locked live package; private targets never become app credentials.
- [`jobs.rs`](jobs.rs): Durable long actions piggyback on the existing outbox.
- [`manifest.rs`](manifest.rs): Strict package contract; identifiers and limits are checked before logical model registration.
- [`manifest_validation.rs`](manifest_validation.rs): The package compiler adapter lives in the apps component; this module supplies the operator's publisher keys.
- [`mod.rs`](mod.rs): Versioned app packages: managed data, UI slots, agent tools and isolated service calls.
- [`need_index.rs`](need_index.rs): What one caller may answer a need with: the entries of the shop's system index with their availability, the bundled packages the shop could still install and what other shops of this installation offer.
- [`need_match.rs`](need_match.rs): Compares a need in the merchant's own words with what an entry says about itself, in whatever languages it says it.
- [`observability.rs`](observability.rs): Bounded metadata-only app telemetry, sandbox transparency, explicit version rollback, typed port calls and explicitly approved cursor-based event replay.
- [`price_rules.rs`](price_rules.rs): Price rules of installed apps in the kernel registry of their shop.
- [`registry.rs`](registry.rs): Atomic installation and additive schema upgrades; immutable version digests preserve history.
- [`routes.rs`](routes.rs): Tenant-scoped package lifecycle, generated data endpoints and a shared action adapter.
- [`service_limits.rs`](service_limits.rs): Shared network-app admission lives in the apps component; this module builds its state from the server state.
- [`site_host.rs`](site_host.rs): The server side of the site builder port: shared state, model context, catalogue page, proposal application, page saves, surface registry, design references and the coding-agent connection.
- [`submissions.rs`](submissions.rs): Public append-only intake uses declared schemas, existing cart admission, quotas, records and outbox.
- [`surface_registry.rs`](surface_registry.rs): The surface projection lives in the apps component; this module adds the languages of the shop.
- [`surfaces.rs`](surfaces.rs): App-owned UI surfaces and namespaced HTTP routes reuse the authorized action gateway.
- [`swap_check.rs`](swap_check.rs): Compares two app packages with the host's swap check.
- [`system_index.rs`](system_index.rs): The system index of one shop: every native module, installed app and bundled package it could install, with availability, owned operations and origin, services by binding state, and overlaps a reviewer should look at.
- [`ui_documents.rs`](ui_documents.rs): Sandboxed app documents are served by the apps component; this module registers their routes.

Owned by a component:

- [`native_views.rs`](../../components/apps/src/domain/native_views.rs): Shared view contracts of a package; actual grants, runtime execution and current rights remain with the server.
- [`presentation.rs`](../../components/apps/src/domain/presentation.rs): Adapt shared passive artwork validation; installation and trusted service UI remain native owners.
- [`upgrade_review.rs`](../../components/apps/src/service/upgrade_review.rs): Probe the actual transactional installer and roll it back; return admission metadata and what callers would lose, never app record contents.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

Rules every module here keeps:

- Settings are declared in the package and stored encrypted; a secret value has no browser read path
  ([`settings.rs`](../../components/apps/src/http/settings.rs)).
- A shop holds at most 128 registered packages
  ([`installation.rs`](../../extensions/services/app-storage/src/installation.rs)), a package at most
  64 declared indexes ([`package.rs`](../../extensions/services/app-storage/model/src/package.rs)).
- Input schemas are a bounded subset of JSON Schema. Native operations and app actions share one tool
  description ([`tool_contract.rs`](../../components/core/src/tool_contract.rs)); its hints never grant a right.
- A declared business capability carries commerce examples; the declaration authorizes no live data or effect
  ([`business_capability.rs`](../../extensions/services/app-storage/model/src/business_capability.rs)).

## Record history

[`record_history.rs`](../../extensions/services/app-storage/src/record_history.rs) of the shared storage crate owns
the immutable snapshots, their reads and retention, and the order of a restoration.
[`record_restore.rs`](../../components/apps/src/store/record_restore.rs) supplies the current read rights and the normal
managed save on the same transaction; [`record_history.rs`](../../components/apps/src/http/record_history.rs) is the
API and MCP side. A restoration never rewinds fields directly and never passes by package, reference, lifecycle,
revision, history or outbox rules. Every error rolls the whole change back.

## Activation

[`activation.rs`](../../extensions/services/app-storage/src/activation.rs) of the shared storage crate owns the state
change of a package and the check for active dependants. The component's
[`activation.rs`](../../components/apps/src/store/activation.rs) supplies the admission on that transaction:
configuration, current actor, consent, trust, dependencies, commerce, lifecycle and connected frontends.
Keep the lock order (configuration before shop and app). Do not add a hook that does nothing, direct state SQL or a
second event.

## Views in assistants

[`mcp_views.rs`](../../components/apps/src/domain/mcp_views.rs) publishes the installed native views as versioned MCP App
resources and decides which views and tools a caller reaches; [`mcp_views.rs`](mcp_views.rs) adds the caller's language
and the gateway calls. The frame is delivered under the document policy of all app documents.
[Guided app contracts](../../docs/app-assistants.md) describe the views.
