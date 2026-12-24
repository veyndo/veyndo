# Product feeds and shopping surfaces

A product feed publishes the products of one sales channel to one shopping surface: Google
Merchant Center, Meta Commerce Manager (the catalog Facebook, Instagram and Meta's AI shopping
read) or OpenAI's Agentic Commerce product feed (ChatGPT shopping). Veyndo keeps prices, stock
and checkout; a surface receives a projection of the catalogue, never a second commerce ledger.

Studio: **Products → Feeds & shopping surfaces**. API: `/api/merchant/feeds` (rights
`catalog.read` / `catalog.write`). Connecting a surface account happens on the surface app under
**Apps** (right `apps.manage`).

## Who owns what

| Part | Owner |
| --- | --- |
| Neutral feed model, rules, field mapping, validation, change tracking, exports, signed file, enrichment review | Catalog component: `components/catalog/src/{types,domain,store,service,http}/feeds.rs`, migration `catalog/0011-product-feeds` |
| Prices per currency and country | Pricing owner (`veyndo_pricing::service::conversion::{product_price, ancillary}`); feeds never convert money themselves |
| Model calls for enrichment | The shop's central inference routing (`structured_for("extraction")`) behind the catalog `FeedModel` port |
| Surface formats, API calls, credentials, diagnostics | One app each: `extensions/apps/google-merchant`, `extensions/apps/meta-catalog`, `extensions/apps/openai-feed`, hosted by the Rust connector service (`extensions/services/connectors/src/feeds.rs`) |
| Neutral item wire contract for apps | `veyndo_connector_runtime::feed` |

Core reaches a surface app only through the operator-configured, digest-approved app service
gateway (`FeedSurfaces` port → `service_call` → connector `/{app}/actions/{map|push|diagnostics}`).
The app's provider credential stays encrypted in the connector's configuration; Core never sees it.

## Set up

### Operator (once per deployment)

The three surface apps run in the Rust connector service
(`extensions/services/connectors`, image `extensions/services/connectors/Dockerfile`), next to
email, Slack and the other standard apps.

| Setting | Where | Value |
| --- | --- | --- |
| `APP_SERVICES` | Core | Add `google_merchant`, `meta_catalog` and `openai_feed` with the connector's URL (`<connector>/<app>`) and the shared `CONNECTOR_GATEWAY_TOKEN`, exactly as for the other standard apps. The bundled manifests are approved by their built-in digest; no extra pin is needed. |
| `COMMERCE_PUBLIC_ORIGIN` | Core | The public https origin of Core. Studio shows the signed file URL under it; surfaces fetch it from there. Without it Studio shows only the path. |
| `PRODUCT_FEEDS_PUBLISH` | Core (memory-worker role) | Default on. `off` stops every call to surface apps (mapping, pushes, diagnostics) while items keep being built and validated — an emergency stop that needs no shop change. |
| `CONNECTOR_SECRET_KEY`, `CONNECTOR_DATABASE_URL`, `CONNECTOR_GATEWAY_TOKEN` | Connector | The connector's own settings; it encrypts provider credentials with its key. |
| `CONNECTOR_TENANT_DAILY`, `CONNECTOR_TENANT_BACKLOG`, `CONNECTOR_TENANT_PER_MINUTE`, `CONNECTOR_TENANT_CONCURRENCY` | Connector | The per-shop job quotas of the connector; each push call of a feed is one job (at most 20 items). The defaults (10,000 jobs a day, 120 a minute) carry about 200,000 changed items a day per surface. |

The feed worker runs with the other projections in the memory-worker role (`PROCESS_ROLE=all`
or `memory-worker`). The statement triggers on the catalogue do nothing for shops without a feed.

### Merchant (per shop)

1. **Apps → Google Merchant Center / Meta Commerce Manager / OpenAI Agentic Commerce → Install**
   (native app consent). Each install is per shop; a shop without the app cannot publish there.
2. Connect the account (Google and Meta only; OpenAI needs no credential):
   - **Google Merchant Center:** *Merchant Center account ID* (the numeric ID in Merchant Center),
     *API data source ID* (Merchant Center → Settings → Data sources → add an **API** source; its
     numeric ID) and the *service-account key*: create a service account in Google Cloud, enable
     the Merchant API, add the service account's e-mail as a user of the Merchant Center account
     with the *Standard* role and paste the whole JSON key. Switch *Enable provider operations* on.
   - **Meta Commerce Manager:** *Catalog ID* (Commerce Manager → Catalog → Settings) and a
     *system-user access token* with `catalog_management` and access to that catalog (Business
     settings → System users). Switch *Enable provider operations* on.
3. **Products → Feeds & shopping surfaces → New feed:** choose surface, sales channel, target
   country, currency, language and the https storefront address; set shipping rates and seller
   facts (privacy policy and terms of service are required for OpenAI checkout). A new feed is
   paused until you switch *Feed active* on.
4. Check **Items**: errors keep items out; fix them in the product or decide per product. Use
   *Suggest missing attributes* for reviewed enrichment.
5. Publish: either switch *Push changes to the surface* on (Google, Meta) or register the signed
   feed URL at the surface (Merchant Center file data source with a schedule, Commerce Manager
   *scheduled feed*, OpenAI merchant portal *hosted URL*).

## The neutral feed model

A feed (`product_feeds`) belongs to a sales channel and a surface and targets **one country,
currency and content language**. Create one feed per surface and target country. Its
configuration (`FeedConfig`):

- `country` (ISO 3166-1 alpha-2), `currency` (an enabled shop currency), `language` (an enabled
  content language; texts fall back to the main language per field, as the storefront does),
  `shopUrl` (the https storefront origin product links and images are published under);
- `rules`: categories to include (empty: all), categories to leave out, only products in stock;
- `mapping`: which product properties hold brand, GTIN, colour, size, material, gender and age
  group (identifiers first come from the product's `ean`, `manufacturer` and
  `manufacturerNumber`), the default condition, an optional own-brand default and an optional
  default Google product category;
- `shipping` rates (service and price in the feed currency), `seller` facts (name, privacy policy,
  terms of service, return policy, returns accepted and window);
- `enableSearch` / `enableCheckout` defaults and the `schedule` (`deltaMinutes`, default 15;
  `fullHours`, default 24; `push`).

Per product (`product_feed_products`) the merchant can include or exclude a family, switch search
and checkout enablement and set approved attribute overrides (`googleProductCategory`, `brand`,
`color`, `material`, `gender`, `ageGroup`, a merchant-entered `gtin` with a valid check digit).

Every included family becomes items (`FeedItem`): one per variant with the root as `groupId`, or
the product itself without variants. Option values carry their localized names. Prices: the
catalogue (gross) price converted into the feed currency by the pricing owner; a list price above
it becomes the regular price and the current price the sale price. For the United States and
Canada the price is sent without the product's tax rate (`taxExclusive`), as those surfaces
expect; Veyndo does not send separate tax attributes, so US sales tax must be configured in the
surface account. Products hidden in the feed's sales channel are never included.

### Validation

Each item carries findings with a severity. Errors keep the item out of the file and out of pushes:
`id_too_long` (above 50 characters), `title_missing`, `description_missing`, `link_invalid`,
`image_missing`, `price_invalid`, `gtin_invalid` (wrong GS1 check digit). Warnings inform:
`title_too_long` / `description_too_long` (shortened to 150 / 5000 characters), `brand_missing`,
`identifiers_missing` (sent with `identifierExists = false`), `google_category_missing`,
`shipping_missing`, `seller_missing` and `checkout_policies_missing` — checkout is then switched
off on the item, because the OpenAI feed requires the privacy policy and terms of service for it.
Surface apps add their own findings when mapping (for example Meta and OpenAI require a brand;
OpenAI requires the seller name) and report the surface's diagnostics later.

### Change tracking, full and delta exports

Statement-level triggers on products, translations, category assignments and channel visibility
queue changed root products in `product_feed_dirty`, but only for shops that have a feed. As in the
[listing queue](storefront-listing.md#keeping-it-current), every transaction leaves its own mark, so two
writers of one product do not wait for each other here. The feed
worker (memory-worker role, next to the storefront listing projection) rebuilds those families for
every feed of the shop, compares each item's content hash and writes only changed items, each with
a new number from one sequence; vanished items become tombstones. A configuration change (or a
shop language/currency change, via the listing digest) starts a rebuild that walks all root
products in batches of 200.

- `GET /api/merchant/feeds/{id}/export?since=0` — a full export of valid items, in pages of 500.
- `GET /api/merchant/feeds/{id}/export?since=N` — a delta: changed items and deleted IDs after
  sequence number `N`; `nextSince` continues it.

## Publication

**Pull (all surfaces).** Each feed has a signed public file URL,
`/feeds/{shop}/{feed}/{signature}`; the signature is an HMAC of shop and feed under a per-feed
secret. `POST …/rotate` replaces the secret and invalidates every earlier URL. The file is served
only while the shop is active and the feed is enabled, from the rows the surface app mapped:
Google receives a tab-separated file with the Merchant Center column names, Meta a CSV file,
OpenAI JSONL. Register this URL as a scheduled fetch (Merchant Center file data source, Commerce
Manager scheduled data feed, OpenAI hosted feed URL).

**Push (Google, Meta).** With `schedule.push` the worker publishes changed items every
`deltaMinutes` (minimum 5) and everything every `fullHours`, in calls below the gateway's
64 KiB limit. Each call becomes a durable connector job keyed by feed and sequence range, so a
repeated call cannot send twice; the job is fenced by the connection's configuration revision.

- Google Merchant Center (Merchant API `products_v1`): one `productInputs:insert` per item
  (`offerId` = item ID, `feedLabel` = country, `contentLanguage` = primary language subtag) and a
  delete for removed or search-disabled items. Authorization is a service-account key; the app
  signs a JWT (RS256) and exchanges it for an access token with the `content` scope.
- Meta (Catalog Batch API, Graph version pinned in the app): `items_batch` with item type
  `PRODUCT_ITEM`, UPDATE (upsert) and DELETE requests; search-disabled items stay as `archived`.
  Authorization is a system-user access token.
- OpenAI documents full snapshots through its merchant portal (upload, hosted URL or SFTP) and no
  push API, so the OpenAI feed is pull-only. Core keeps the file current from committed changes;
  re-mapping changed items runs continuously, well within a 15-minute refresh.

A failed surface call records the error on the feed (`lastError`), waits (5 minutes for mapping,
15 for pushes) and retries; an ambiguous provider outcome stays `uncertain` in the connector and is
never resent automatically.

**Diagnostics.** Every 30 minutes a pushed feed asks its app for the oldest-checked items:
Google's `productStatus.itemLevelIssues` (`DISAPPROVED` → error, `DEMOTED` → warning), Meta's
immediate `validation_status` and `check_batch_request_status` of recent batches. Studio shows
them next to Veyndo's own findings; OpenAI reports upload errors only in its portal.

## Monitoring and limits

- **Merchant:** each feed card shows valid items, items with errors, items rejected by the
  surface, pending suggestions, the last sync and the last problem; **Last syncs** lists the
  latest 20 runs (full, changes, diagnostics) with counts and errors.
- **Operator:** `GET /api/platform/feeds` (platform-operator session) returns per surface the
  number of feeds, enabled, rebuilding, failing and retrying feeds, failed runs in the last 24
  hours and the age of the oldest push publication, plus the queue of product changes not yet
  applied (`changes.pending`, `changes.oldestSeconds`). `?format=prometheus` exposes
  `veyndo_feeds_total`, `veyndo_feeds_enabled`, `veyndo_feeds_building`, `veyndo_feeds_failing`,
  `veyndo_feeds_waiting_retry`, `veyndo_feeds_failed_runs_24h`,
  `veyndo_feeds_oldest_delta_seconds` (label `surface`), `veyndo_feed_changes_pending` and
  `veyndo_feed_changes_oldest_seconds`. Alert on a growing `veyndo_feed_changes_oldest_seconds`
  (the worker stopped) and on `veyndo_feeds_failing` (a credential expired or a surface refuses).
  The HTTP endpoints appear in the normal route metrics ([observability](observability.md)).
- **Errors:** a failed surface call never loses data: the items stay current, the feed records
  `lastError`, waits and retries; the connector keeps ambiguous outcomes as `uncertain` and does
  not resend them. Rejected single items (Google 4xx) are listed in the job result.
- **Limits:** 20 feeds per shop; one target country, currency and language per feed; at most
  100,000 rows in a served file; 20 items or 48 KB per surface call; enrichment of 10 products
  per request; 50 runs kept per feed.

## Security

- Studio and API use the catalog rights (`catalog.read` to view, `catalog.write` to change,
  publish, rotate or enrich); connecting an account uses `apps.manage`. Every feed request is
  scoped to the signed-in shop; a feed ID of another shop answers 404.
- The public file URL carries an HMAC signature under a per-feed secret. It is checked, together
  with the shop being active and the feed enabled, before any file work, so an unsigned request
  costs one indexed lookup; the rendered file is cached per process for 60 seconds per file
  version. The file contains only what the surface receives anyway (no stock counts, no costs,
  no customer data). Rotate the URL if it leaks.
- Provider credentials are stored encrypted by the connector and never returned; the Google key
  only signs short-lived access tokens with the `content` scope. Core reaches the apps only through
  the digest-approved app gateway, so a changed app package stops publication.
- Model output is untrusted: it is bounded by a schema, proposals need evidence from the
  product's own text, and nothing reaches a surface before the merchant approves it.

## Enrichment before syndication

`POST /api/merchant/feeds/{id}/enrich` with up to ten product IDs asks the shop's model for
missing attributes. The model sees the item's own title and description as untrusted data and
may propose a Google product category, brand, colour, material, gender or age group. Except for the
category, a proposal needs a quote that occurs in the product's text and contains the value; GTIN
and MPN are never proposed. Admissible proposals are stored as **pending suggestions**; nothing is
published until the merchant approves a suggestion (`PUT …/suggestions`), which writes the value as
an attribute override of that product in that feed only. Product master data is not changed.
GTIN plausibility is deterministic: the check digit is verified on every build.

## Tests

- Unit tests: `components/catalog/src/domain/feeds.rs`, `components/catalog/src/service/feeds.rs`,
  `extensions/services/connector-runtime/src/feed.rs` and each app's `src/provider.rs`.
- Suite `product_feeds` (`scripts/product_feeds.py`): real HTTP and PostgreSQL with the commerce
  server, two connector processes and local fixtures for Google, Meta and the model. It compares the
  three file formats and the recorded API requests with `fixtures/product-feeds/`, and covers
  variants, language fallback, prices, validation, deltas and tombstones, push and diagnostics,
  signed URL rotation, per-product decisions, reviewed enrichment and tenant isolation.

## What needs real merchant accounts

Nothing in the repository calls Google, Meta or OpenAI. Before relying on a surface in production,
verify with the merchant's own account: the enum spellings Merchant API accepts and its delete
path, Merchant Center UCP checkout eligibility (`native_commerce`), Meta's availability values
for preorder/backorder and its current Graph version and rate limits, and that OpenAI's portal
accepts the hosted JSONL URL with the merchant's checkout integration. Image size rules (Google:
500 × 500 px from 31 January 2027) are not checked by Veyndo.
