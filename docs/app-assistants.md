# Guided apps and embedded commerce editors

App Studio offers nine assistants: **Storefront app**, **Admin app**, **Connected experience** for both together, **Payment connector**, **Shipping connector**, **ERP & external systems**, **Events & flow actions**, **Incoming webhook** and **Scheduled automation**. Each assistant creates an ordinary versioned Manifest, editable visually or by a coding agent. It never hides provider-specific code behind a template.

![The nine kinds of app in App Studio, from Storefront app to Scheduled automation](assets/screens/app-kinds.jpg)

*The nine assistants stand below the working patterns on the start page.*

Follow [five illustrated app-building workshops](app-tutorials/README.md) for
concrete input values, data bindings, access decisions and expected results. The start
page also takes a [description of the app in words](assets/screens/app-studio-start.jpg) and
offers five complete example apps under **Start with a working pattern**.

## Build and try an app

1. Open **Developers → New app**, choose a kind of app and its placements.
2. Edit one content language at a time. Names, field labels, choice labels and view text support inherited shop languages. Built-in assistant labels ship in English, German, French and Spanish.
3. Choose an independent admin module, a product-general section, a new product tab, customer/order fields, a product-detail surface or a storefront page. Choose explicit public reads and MCP exposure.
4. Edit the resulting data models, choices, context bindings, routes, team scopes and automations. Select a sandbox, choose **Save new version** and install it under **Versions & releases**.
5. Select the sandbox in the top bar and open the app at its placement, for example at a product, customer or order. Save a record, reopen it and verify its revision.
6. Run the [five reviews](app-studio.md#five-reviews-before-a-release) and publish the version. App data has a separate selective release path ([all steps](app-tutorials/README.md#the-same-release-steps-for-every-workshop)).

Existing apps open from **My apps**. Regeneration preserves the access settings of actions with the same app/action identity. New generated actions default to MCP off. External agent JSON is reviewed and validated before it can be installed.

## Editor extensions with actual ownership

`coreReference: "product" | "customer" | "order"` declares a required/indexable plain string holding an existing object's ID in the same shop. Native blocks bind that field with `contextBinding: {field: "product_id", key: "productId"}` (or customerId/orderId). The server validates the reference on each write. The host filters reads by its selected object. Missing context does not trigger an unfiltered read. A bound form updates the saved row with its optimistic revision; a model may also support multiple records per object through table/card blocks.

Supported editor mounts are `admin.product.general`, `admin.product.tab`, `admin.product`, `admin.customer`, `admin.order` and `admin.order.general`. Product tabs appear in the central product editor; new fields reside in namespaced app records in the fixed shared store, rather than becoming ad hoc columns on core tables. `choices: [{value, label}]` creates a server-validated selection field with localized labels. Public customer/order references are rejected.

![The working sandbox preview of the Product advisor with three saved care notes for the Harbor Wool Coat](assets/screens/app-preview-record.jpg)

*A table and a form bound to the product chosen under **Core object**. Both show only the notes of this product, and the form edits the selected one.*

## Four access checks

| Decision | Manifest / enforcement |
| --- | --- |
| Who can see/edit the admin module? | Surface permission plus per-action team permission; unreadable blocks disappear and read-only users receive cards instead of editable forms. |
| Is the data public in the storefront API? | Entity publicRead **and** explicit public list action; authenticated writes remain separate. |
| Can MCP discover/call this action? | Action mcp flag plus the same team authorization. An action without the flag is available to MCP; the assistants set it to false unless you switch MCP access on. |
| Can merchant AI use this action as a selected planning tool? | Action mcp must not be false, intelligence.tools must select it when declared, and current action permissions must admit it. |

The direct entity routes also enforce the matching action scopes. Merchant planning filters app grounding/actions by current rights and rechecks selected actions both when binding a proposal and when committing it; a model cannot invent a disabled tool to bypass the gateway. Explicit MCP/agent opt-out blocks both planning and direct tool calls; ordinary HTTP and visual editors retain their separate current team authorization. UI visibility alone grants no backend access. Do not put secrets into records, prompts or manifests.

## Events, cron and incoming webhooks

Event subscribers use the existing durable app event worker. Flow-enabled actions appear in the graphical Flow Builder. Emitted app events use `app.APP_ID.ACTION`; flow rules can inspect their payload. Service calls use the configured operator service, bearer secret, deadline and per-process resource bulkheads.

Schedules declare id, six-field UTC cron, a declared **emit** action, typed input and enabled. They support at most eight jobs per app; seconds must be a single number, bounding execution to once per minute per schedule. The worker processes claim due rows transactionally with SKIP LOCKED. The schedule tick and outbox event commit together; duplicate ticks are prevented across restarts/replicas. Missed ticks coalesce; native private sandboxes never execute schedules. This does not promise exactly-once external effects: consumers remain at-least-once and must use stable idempotency keys.

Incoming webhooks use `POST /webhooks/apps/TENANT/APP/WEBHOOK`. The secret of an installed app is set under **Apps → the app → Service & webhook secrets**; an operator can set a default in the server-only `APP_WEBHOOK_KEYS` as `{ "tenant": { "app": "secret of at least 32 bytes" } }`. Headers are `x-app-timestamp` (Unix seconds within five minutes), `x-app-event-id` (bounded stable ASCII identifier) and `x-app-signature` (hex HMAC-SHA256). Sign the newline-separated tenant, app, webhook ID, timestamp, event ID and SHA256 hex of the exact UTF-8 JSON bytes. Bodies are bounded to 16 KiB and checked against the declared action schema. The declared action must emit. Identical repeats return the persisted event receipt; reusing an event ID for different bytes fails. Foreign-shop signatures and private-stage delivery fail. HTTPS is required when exposed outside a local trusted environment; public ingress/network hardening remains an operator deployment responsibility.

## Common shop extensions and what they need

The table names well-known extensions of other shop systems as examples of a need. It does not claim that Veyndo replaces them or runs their code.

| Representative apps | Needed behavior | Veyndo support and boundary |
| --- | --- | --- |
| PayPal, Mollie, Stripe, Adyen, Klarna, Amazon Pay | Payment initiation, capture/refund, callbacks, account credentials | Bundled packages for PayPal and Stripe, and an integration contract for Shopware Payments, whose connector is private. For another provider, the payment assistant creates the typed contract and native settings; onboarding, signatures, disputes and reconciliation are work of the provider service. |
| Pickware ERP/WMS/POS | Product/customer/order mappings, owned extension data, synchronization and reconciliation | App-owned models, scoped core references, private editor fields, routes, events, schedules and isolated services. An app cannot change core tables. |
| Sendcloud | Shipment creation, label/tracking API, order UI, callbacks | Shipping assistant plus order placements, action rights, events and webhooks. No carrier service is bundled; label handling is custom service code. |
| magnalister, Channable | Marketplace/feed export, mapping, queued updates | Bundled [marketplaces](../extensions/apps/marketplaces/README.md) package and [product feeds](product-feeds.md) for Google, Meta and OpenAI. Other channels are app implementations. |
| Klaviyo, Brevo, CleverReach | Marketing event/customer sync and consent-aware segmentation | Bundled Klaviyo package. For others: customer fields, private context and event/Flow service calls; consent semantics and campaigns are provider work. |
| Trusted Shops | Review/trust widgets and order follow-up | Public cards or sandboxed custom UI, scoped order events and service calls. Native JSX of an app is not permitted. |
| Usercentrics / Cookiebot | Consent UI and control of trackers | Consent-aware storefront integration plus custom app UI. Assistant fields alone do not intercept every third-party tracker. |

The native editor has table/cards/form/text blocks plus input, selection, checkbox, date, button, image, frame/tabs and metric/chart controls. Custom scripts, sophisticated widgets, long-running external jobs and provider algorithms use the isolated app-service/UI SDK path. The assistants do not deploy server code. Service endpoints and credentials remain operator configured.

## Source and verification

- `components/apps/ui/admin/developer/assistant-model.ts` and `assistant-placements.ts`: construction of the Manifest; other `App*.tsx` modules own the editors.
- `components/apps/src/domain/entity_access.rs`, `components/apps/src/domain/surfaces.rs`, `components/apps/src/store/managed_data.rs`: reference, choice, scope and context enforcement.
- `components/apps/src/store/schedules.rs`, `components/apps/src/http/webhooks.rs`: persistent clock ticks and signed deduplicated ingress.
- `components/apps/src/service/gateway.rs`, `src/mcp.rs`: independent tool exposure and real action authorization.
- `extensions/apps/assistant-examples/`: installable contracts for the nine types and additional product/customer/order placements.
- `scripts/app_assistants.py`: PostgreSQL/HTTP import, installation, private data, scoped rights, public/MCP boundaries, local service call, signed webhook→rule→Flow→saved record, concurrent replay, cron and cold restart.
- Frontend unit tests exercise wizard compilation, rights controls, missing-context prevention and hydrated revision-bound fields. Rust tests reject invalid manifests and signatures. Lean covers only two extracted pure access decisions with production bindings, not the browser, scheduler, provider service or async database behavior.
