# Merchant workbench, knowledge and selective releases

The workbench connects merchant chat, Storyfront, app development and private
shop environments. Interface labels support English (`en-GB`), German (`de-DE`),
French (`fr-FR`) and Spanish (`es-ES`). Content editors use the enabled shop
languages and per-field inheritance from the shop main language.

## One merchant, several shops

Sign in with a personal account. **Team & access → Create shop** also creates
additional independent shops under the same account; the workspace picker shows
current memberships. Products, settings, orders, app records, documents and
observations are scoped to that shop. Membership/role changes apply on the next
request. Customer accounts are separate from merchant accounts.

Shops are tenants. **Sales channels** are storefront/headless catalogs inside one
shop; they share inventory and merchant/customer data. Select the channel using
`sw-sales-channel-id` or `?shop=SHOP&channel=CHANNEL` in the storefront address.
Each channel defines admitted locales and products; variants inherit visibility
from their parent. A cart is bound to its channel, including checkout handoff.
Channel IDs do not grant merchant authorization.

## Develop and release an app

1. Open **Staging & releases**, name a private sandbox and create it.
2. Open **Developers**, choose that sandbox, provider and model, and describe the
   feature. Local Ollama, OpenAI API and Anthropic API use the same structured
   generation contract. Providers need operator-configured credentials.
3. Inspect the generated manifest, four-language labels, version and SHA-256.
   Generation saves an immutable draft; it does not install or publish it.
4. Choose **Approve & install in sandbox**. The manifest registers actual typed logical app models,
   authorized API actions and native admin/storefront slots in that private shop.
5. Select the sandbox in the workbench header. Use **Apps** to edit
   app records, and **Preview** to inspect its shopper UI.
6. Let the [five reviews](app-studio.md#five-reviews-before-a-release) check exactly this version: architecture,
   security, behaviour, interface and economics. A generated app is released only with their results.
7. Return to **Staging & releases**. Review before/after data, select exact changes and
   publish. App installation and individual app records are separate selections.

Codex and Claude Code can use the exported task, schema and local MCP bridge.
`developer.builds`, `developer.import`, `developer.stage` and `developer.task`
are exposed only to permitted merchant roles. Set `COMMERCE_SESSION_TOKEN`
locally in the client configuration; exported tasks contain a placeholder, never
credentials. Run the exported helper from a local repository checkout;
`COMMERCE_PUBLIC_ORIGIN` selects the HTTPS backend for deployed installations.
The developer tab does not log into a consumer ChatGPT/Claude
account or run arbitrary shell code. Model API integration and external coding
client integration are distinct mechanisms.

The generated runtime supports declarative entities, translated string fields,
string/integer/boolean validation, native forms/lists and list/save actions. A checkout rule
is written as a small TypeScript program and [built in a locked container](app-studio.md).
Reviewed service manifests can also be imported/staged with own UI surfaces, API aliases and selected AI context; in a sandbox they reach only a separate [test service](app-platform.md#service-apps-in-a-sandbox) the operator sets. [Full app contract](app-platform.md).
Services with their own source code, destructive migrations, custom React components,
Git commits and deployment of new service executables require an external build.
A reviewed version can be offered to the other shops of the installation as a
[shared capability](shared-capabilities.md).
Database versions/digests are immutable and exportable JSON, not a hosted Git IDE.

## What a sandbox contains

A sandbox clones product content/translations/metadata, commerce settings,
experience configuration, rules, campaigns, flows, channels, declarative apps,
published business models with their offers and capacity pools,
public app records, source documents/chunks and B2B company/unit policies/catalog selections. It has a separate tenant ID and
inherits access from current live-shop memberships. Unauthenticated access to
the private tenant is rejected. An authorized member can exercise synthetic guest
checkout in a full sandbox; personal read-only previews cannot order. The
[customer simulator](customer-scenarios.md) uses the same native private commerce
path. App payment methods and event deliveries are disabled, and no live external service is called.

Inventory is a simulation copy. Live customers, orders, payment credentials,
payment attempts, agreements, bookings, behavior signals, learned order observations and B2B employees/spending/approvals/quotes/lists are excluded.
Publishing a product preserves live inventory. Private app records are not copied
because arbitrary app records can contain customer or order data. An app entity with more than 1,000 public records cannot be cloned or compared; a release is never silently shortened.

Selectable units are `product:ID`, `app:ID`, `appdata:APP:ENTITY:RECORD`,
`document:ID`, `rule:ID`, `promotion:ID`, `flow:ID`, `channel:ID`, `settings` and
`experience`, `category:ID`, `company`, `company-channel:ID`,
`settings-channel:ID`, `b2b-company:ID`, `b2b-unit:ID`, `order-workflow`, `asset:ID`, `sitemedia:ID`,
`input:NAME`, `experiment:ID`, `model:ID@VERSION`, `offer:ID` and `pool:KEY`. One release takes at most
2,000 changes. The entire selected release is transactional. Staged digests and
current live content are checked against the baseline; a conflicting live edit
rejects the release. A release receipt records actor, selections and time, and a
[manifest](model-digests.md#release-manifests) states every unit of the live shop with its digest.
No partial success is silently reported. New products/categories can be
selectively released in dependency order; live stock remains live-owned. Product
deletion, destructive schema changes, automatic conflict merging and one-click
rollback are not available. A new sandbox can be created after a conflict. Which contents a release
had, and what differs between two of them, is listed under [release contents](model-digests.md#release-manifests).
In Studio, **Show contents** under **Release history** opens [the contents of one release](assets/screens/release-contents.jpg).
Taking a whole shop to another installation is a [move](managed-hosting.md#moving-a-running-shop-to-another-installation), not a release.

![Comparison of a sandbox with the live shop: a new price per engine hour, and two open agreements that keep the old version](assets/screens/release-comparison.jpg)

*The changes of a sandbox, each with its old and new value. The price per engine hour rises from 950 to 1100 cents; two open agreements keep the old version.*

## Product knowledge and intelligence

**Shop intelligence** accepts UTF-8 text through an API or file upload, and
searchable PDFs up to 2 MiB. The parser runs in a credential-free child with
CPU/time limits (and a 512 MiB address-space limit on Linux); no OCR is provided. This is bounded process isolation,
not a microVM or protection against every parser vulnerability.

Documents are private initially. An explicit revision-bound publication makes a
source available to product questions. Content hashes, chunks and transactional
PostgreSQL product/document relations retain provenance. Published
relations are shown in the knowledge view. Private source content is excluded
from customer retrieval. A source can also be prepared/published through a
selected staging release.

A customer asks a question on the product detail page. The model receives the
current product snapshot and up to eight eligible chunks. Retrieval merges
lexical and optional private Qdrant similarity ranks, hydrated against current
PostgreSQL ownership, publication and source digests; an unavailable embedding
service falls back to lexical search. The answer returns validated source IDs,
exact excerpts and hashes. Unsupported claims/citations are rejected where
structurally detectable; factual answer quality still depends on the model.

The LLM's weights remain fixed. Intelligence comes from persisted sources,
observations, approved associations, bounded context, proposals and actual
consumer paths. **Personalization** is a shopper toggle: owned-cart view signals
update an anonymous shop/session affinity profile; ranked, available channel
products immediately change order within bounded candidate pages (at most 100). Events are deduplicated, bounded and can be
cleared. This is category affinity, not demonstrated causal sales uplift or
universal hyper-personalization. Shipping and price are recalculated by the core.

## Rules, flows, campaigns and customers

**Rules & flows** has rule, campaign and connected event-flow workspaces.
**Sales channels** is a separate Studio workspace. Typed source conditions and nested AND/OR/NOT/XOR trees are editable
in the graphical builder; exact JSON is available for inspection. The reflected
catalog has 114 production rule classes, 108 native scope bindings and 16 Core
action names. Conditions can use [named inputs](automation.md) you define yourself. See [the exact automation contract](automation.md).

Campaigns support percentage/fixed discounts, coupons, automatic application,
free shipping, priority/exclusivity, time windows and global usage limits.
Discount allocation conserves integer cents; tax is recalculated. Usage is
recorded in the order transaction, including concurrent checkout protection.

Flows consume native order/payment/delivery events, events of an agreement such as an overdue
return, and namespaced app events.
Graphs connect conditions, true/false branches, consecutive domain/app actions,
durable delays and stop nodes. Current rights are rechecked on continuation;
confirmed actions have reusable receipts and uncertain external effects are not
blindly repeated. Saved referenced rules are frozen per event. AI nodes create
reviewable proposals; no model response applies itself. Native metadata/status,
invoice/delivery-note, download and configured mail-app actions are connected.
Original trigger coverage, arbitrary source mail/document/group configurations,
promotion groups, script rules, cross-flow recursion and full upstream
FlowSequence interchange remain incomplete.

[Create the provider-free playground and try both branches](playground.md).

Shopper accounts support registration, login/logout, name/address editing,
password changes and own order history. New carts reuse the customer's trusted
identity/group. Customers cannot self-assign a group; history excludes reusable
cart tokens. A shopper cannot change the account's email or recover a password by mail. Erasing a customer or
guest is described in [European operation](european-operation.md#erase-a-customer).

Product metadata supports enabled-shop-language names/descriptions, SEO metadata,
translated specifications, cross-selling IDs and a free-shipping flag consumed
by checkout. Existing SKU quantity prices and delivery timing remain shared
between detail and cart. Stable SKU/product HTML routes and optional localized SEO
slugs use `src/storefront_pages.rs` with ordinary tenant/channel visibility. They
serve the existing SPA shell; this is not full server rendering. [Current currency and price behavior](currencies.md).

## Verification

- `scripts/staging.py`: private scope, typed apps/records, selected releases,
  conflicting live versions and role/cross-shop denial.
- `scripts/business_release.py`: a business model with a new price goes through sandbox,
  comparison and release; earlier agreements keep their terms; every release is recorded
  and checked by `scripts/release_manifest.py`.
- `scripts/developer_documents.py`: actual OpenAI/Anthropic protocol adapters
  using local fixtures, shared app records/slots, document publication,
  semantic retrieval consumer, PDF parsing and order-triggered AI approval.
- `scripts/marketing_accounts.py`: additional shops, customer authority/history,
  concurrent limited coupons, tax/free shipping, order flows, channels,
  metadata/document releases and persisted personalization.
- `scripts/automation.py`: real branching/actions/delays, frozen rules, actor
  revocation, isolated failing flows and repeatable playground setup.
- `frontend/tests/locales.mjs`: equal nonempty locale dictionaries and translated
  transport errors; strict frontend build covers typed component contracts.

Fixtures verify protocol/authority/consumer behavior, not real-model quality.
See [feature overview](features.md), [source map](source-map.md) and
[deployment preparation](deployment.md) for implementation and remaining work.

## Storyfront import

The independent Storyfront connector imports root/variant pages up to its cap of 250 SKUs,
with their existing names and descriptions in every imported language. Imported translations are
source facts, not generated guesses. [Storyfront](storyfront.md).

## Domain rights on publication

Environment management never substitutes for catalog/app/B2B permissions.
Every selected unit requires its current native domain write right; Flow actions
add their own permissions and use the publishing actor. Channel release uses the
native validator and POS cash/pickup setup. B2B configuration release preserves
live employee and spending state.
