# Public response cache and edge readiness

Anonymous storefront reads are the same for every visitor of a shop, channel, language and
currency. Core caches them in each HTTP process (`src/performance/public_cache.rs`) and marks them
for an edge cache. Purchase decisions never use the cache: checkout, carts, accounts, B2B prices
and merchant reads keep their authoritative paths.

## What is cached

| Read | Route | Edge `Cache-Control` | Invalidated by |
|---|---|---|---|
| Product list / search / category page | `POST /store-api/product` | `public, max-age=0, s-maxage=2, stale-while-revalidate=3` | product, catalogue and shop changes |
| Product detail | `GET`/`POST /store-api/product/{id}` | same | product, catalogue and shop changes |
| Product page (HTML) | `GET /products/{id}[/{slug}]` | same | product, catalogue and shop changes |
| Navigation | `GET`/`POST /store-api/navigation` | `public, max-age=0, s-maxage=30, stale-while-revalidate=30` | catalogue and shop changes, merchant writes |
| Storefront app slots | `GET /store-api/apps/slots` | same | app activation/configuration, shop changes |
| Company facts, countries | `GET /store-api/company`, `/store-api/countries` | same | shop changes |
| Storefront GraphQL query of only `products`, `product`, `navigation`, `currencies` | `GET`/`POST /graphql` (`/store-api/graphql`) | as priced reads | product, catalogue, navigation and shop changes, merchant writes |

A GraphQL request is shared only when its selected operation is a query whose root fields are all
public reads ([GraphQL](reference/graphql.md#caching)); carts, accounts, checkout, mutations and mixed
queries bypass. A GraphQL response with errors carries `private, no-store` and is never stored.
Merchant GraphQL reads (`POST /api/graphql`) do not drop entries; its successful write operations send
the same shop-wide notice as a merchant REST write, except product saves, which publish their own event.

Every other route keeps `no-store`. A response is stored only when it is `200`, has an exact body
of at most 1 MiB, no `Set-Cookie`, no own `Cache-Control` and no content encoding.

**Private requests are never served from or stored in the cache** (`x-veyndo-cache: bypass`,
no ETag or surrogate keys): any `Authorization`, `sw-context-token` (cart, so also B2B and customer
groups), `x-customer-token`, `x-veyndo-customer-session`, `x-channel-preview` or geo token header,
any cookie whose name starts with `veyndo` (also `__Host-`/`__Secure-`), and any request whose
authenticated principal is a user, role, app, platform operator or agent key.

The layer runs **inside** authentication and admission: every hit is admitted like an origin read
(domain, shop status, private channels, rate limits). A paused shop or a private channel refuses at
once, cached or not.

## Cache key

SHA-256 over length-prefixed parts: shop, hosted-domain alias, channel, configuration version,
method, path and query, the headers `host`, `x-tenant`, `sw-sales-channel-id`, `x-commerce-locale`,
`sw-language-id`, `x-commerce-currency`, and the request body (POST criteria). Each entry also keeps
its shop, and a hit with another shop is refused.

The **configuration version** comes from one SQL statement per cacheable read
(`components/shop/src/store/public_version.sql`): the settings and channel-override UUIDs (stamped
by triggers on every write, including direct SQL), the sales channel revision and the language
registry version. A tax, currency, locale or channel change is a new key on every replica without
waiting for any notice.

## Separate revisions for content, price and stock

Each entry carries generations of tags, per shop: `all`, `channel:{id}`, `lists`, `details`,
`product:{id}`, `navigation`, `apps`. A committed change bumps only the tags it affects
(`veyndo_core::public_reads::change` + `public_cache::bumped`):

| Change | Event kinds | Bumps |
|---|---|---|
| Product content or price | `product.created`, `product.updated`, `product.published` | `lists`, `details`, `product:{id}` |
| Catalogue without one product | `migration.record.imported`, `merchant.change.applied`, `ai.autonomy.reverted` | `lists`, `details`, `navigation` |
| Apps | `app.activated`, `app.deactivated`, `app.configuration.changed` | `apps` |
| Shop | `commerce.configured`, `settings.master_data_changed`, `frontend.configured`, `frontend.disconnected`, `shop.release.published`, `merchant.write` | `all` |
| Operator purge | `cache.purge` | exactly the tags it names |
| Sale, payment, customer, B2B, … | everything else | nothing |

An operator purges from the [console](operations-console.md). A sale never invalidates descriptions, media, navigation or apps. **Public stock is
bounded-stale**: it is refreshed by the freshness bound, not by every order. Checkout always
validates price, eligibility and inventory against PostgreSQL under its own locks. A product edit
drops every detail page of the shop (not only the edited one) because a variant edit changes its
parent's page.

## Freshness

- **Committed notices.** `outbox::publish_on`/`publish_id_on` queue a `pg_notify` on
  `veyndo_public_invalidation` *in the same statement* as the outbox row for the kinds above; it is
  delivered only on commit. Merchant mutations without their own event (for example categories,
  imports, channels) send a `merchant.write` notice after a successful response and bump the
  writing replica immediately (read-your-writes). The settings listener listens on both channels.
- **Freshness bound.** Every entry expires after `PUBLIC_CACHE_FRESH_MS` (default and maximum
  5,000 ms). Writers that publish nothing (direct SQL, background stock changes) are therefore
  visible within 5 s; a price change through the editor is visible on all replicas within the
  notice latency (milliseconds locally).
- **Renders racing a change.** Generations are captured before rendering; a change committed while
  a miss renders makes the stored copy stale immediately.

## Failure behaviour

The cache steps aside instead of serving possibly stale data:

- while the change listener is not connected (startup, lost connection) nothing is served from or
  stored in the cache; reconnecting drops all entries;
- a poisoned cache mutex, an unreadable notice, an oversized or streamed body or a failed version
  probe falls back to the origin response;
- concurrent misses of one key wait up to 2 s for the first render, then render themselves;
- `PUBLIC_RESPONSE_CACHE=false` turns it off; responses are byte-identical to the cached ones.

Counters (`hits`, `misses`, `coalesced`, `notModified`, `bypasses`, `unavailable`, `notices`,
`merchantWrites`, `failures`, entries and bytes) are in `process.publicCache` of the platform
infrastructure API. Responses carry `x-veyndo-cache: hit|miss|bypass`.

| Setting | Default | Range |
|---|---|---|
| `PUBLIC_RESPONSE_CACHE` | `true` | `true`/`false` |
| `PUBLIC_CACHE_FRESH_MS` | `5000` | 100–5000 |
| `PUBLIC_CACHE_ENTRIES` | `20000` | 1–1,000,000 |
| `PUBLIC_CACHE_BYTES` | 64 MiB | 1 MiB–4 GiB |

## HTTP semantics

- `ETag: W/"…"` (first 128 bits of the SHA-256 of the uncompressed body; weak because gzip/brotli
  variants share it). `If-None-Match` with a matching tag (or `*`) answers `304` with the same
  validators and no body, on hits and on misses, so independently rendered replicas agree.
- `Vary: x-tenant, sw-sales-channel-id, x-commerce-locale, sw-language-id, x-commerce-currency,
  sw-context-token, x-customer-token, authorization, accept-encoding`. The credential headers are
  in `Vary` so a standards-compliant shared cache never answers a personal request with the
  anonymous copy.
- `Surrogate-Key` (space-separated, Fastly style) and `Cache-Tag` (comma-separated, Cloudflare
  style): `t:{shop}:all`, `t:{shop}:lists|details|navigation|apps`, `t:{shop}:channel:{id}`,
  `t:{shop}:product:{id}`.
- Browsers get `max-age=0`: they revalidate every time and receive cheap `304`s.
- A request with `Cache-Control: no-cache` or `Pragma: no-cache` (a hard reload, or a test of the
  source stock after a sale) is rendered from the origin and refreshes the entry; it is never
  answered from a stored copy.
- Responses on hosted shop domains keep the existing `private, no-store` override of
  authentication (the in-process cache still serves them); opening custom domains to an edge cache
  is a separate decision.

## CDN options (prepared, not provisioned)

The product list is a `POST`. CDNs cache `GET`; for the list to be edge-cacheable it needs a
`GET` form (criteria in the query) or an edge rule that keys on the body. Detail, product pages,
navigation, apps and company facts are `GET` already.

| | Northflank edge (CDN on a Northflank subdomain) | External CDN in front of `api.veyndo.ai` (Fastly, Cloudflare, …) |
|---|---|---|
| Setup | Enable CDN on the domain in Northflank; no new vendor | DNS to the CDN, origin = Northflank load balancer, TLS at the CDN |
| Purge | [`POST /v1/domains/{domain}/subdomains/{subdomain}/cdn/purge`](https://northflank.com/docs/v1/api/team/domains/purge-cdn-cache-for-a-subdomain) with `{"provider":"northflank"}` — the whole subdomain | By tag: Fastly `POST /service/{id}/purge` with `Surrogate-Key`; Cloudflare `POST /zones/{id}/purge_cache` with `{"tags":[…]}` (check plan limits) |
| Targeted invalidation | No; freshness relies on `s-maxage` (2 s priced, 30 s content) | Yes: purge `t:{shop}:lists`, `t:{shop}:details`, … from the same notices |
| Header needs | `Cache-Control` `s-maxage`/`stale-while-revalidate`, `Vary` | as left, plus `Surrogate-Key`/`Cache-Tag` (stripped at the edge) |
| Personal requests | Must honour `Vary` on the credential headers, or bypass on them by rule | Bypass rule on `Authorization`, `sw-context-token`, `x-customer-token`, `veyndo*` cookies |

**Recommendation.** Start without an edge cache: the in-process layer already serves hits in
about 10 ms locally, origin reads 20–45 ms (see the measurement below). When edge offload is needed, prefer an **external CDN
with tag purge**: it allows longer `s-maxage` with exact invalidation from the existing notices (a
small purge subscriber maps each notice to its surrogate keys, the same table as above), while a
whole-subdomain purge on the Northflank edge would flush every shop on `api.veyndo.ai` for each
product edit and so only works with the short TTLs. The Northflank edge is a reasonable first step
if no second vendor is wanted; keep the TTLs above. Either option needs the owner's decision and
budget; nothing is provisioned.

## Measurement, 30 November 2026 (local, not SLO evidence)

Release build of this branch, dataset **M** (`r1-m`: 50,000 root products, 200,000 variants,
1,999 categories) in its own local PostgreSQL 17 database, `PROCESS_ROLE=http`, pool 10, default
tenant admission; `veyndo-load` profile `production-reads` (browse, search, navigation).
Cache off and on are the same binary (`PUBLIC_RESPONSE_CACHE=false`), measured back to back, then
off again. [Raw results](assets/public-cache-2026-11-30.json).

**Dataset L was not measurable locally**: its database lacks `orders/0006-order-search`, and
building those indexes at Core startup was OOM-killed twice in the shared Docker VM while five other
sessions ran their own databases and loads. Those loads also inflate every absolute number below;
compare columns, not against the SLO table. A staging run (`staging-load`, dataset L/XL) is the
SLO evidence.

Hit path versus origin, 200 sequential requests per read (one key, after 20 warm-up requests):

| Read | Origin p50 / p95 ms | Hit p50 / p95 ms |
|---|---:|---:|
| Product list (50) | 38.8 / 113.0 | 10.5 / 44.7 |
| Product detail | 42.5 / 190.5 | 10.5 / 37.9 |
| Category page | 35.4 / 126.5 | 10.2 / 38.3 |
| Navigation level | 21.7 / 100.1 | 10.4 / 40.1 |

A hit still pays admission (domain, shop status, channel, tenant permit) and the one-statement
configuration probe; that is most of its ~10 ms.

Open-loop `production-reads` at 40 arrivals/s (scale 10), 60 s per phase, p95 ms:

| Endpoint | Off | On, cold | On, warm | Off again |
|---|---:|---:|---:|---:|
| Product list | 191.9 | 131.8 | 98.9 | 182.2 |
| Category page | 236.7 | 163.6 | 125.8 | 177.6 |
| Product detail | 256.2 | 215.4 | 175.2 | 220.9 |
| Search | 240.9 | 198.4 | 165.0 | 269.7 |
| Navigation level | 211.3 | 183.3 | 126.7 | 186.2 |

Hit ratio 45 % (cold 1,055 of 2,339 incl. coalesced misses; warm phase about the same): random
product details across 50,000 products, random search/category combinations and the 5 s bound keep
most keys cold at 40 requests/s; lists and navigation of popular categories hit. At 200 arrivals/s
(scale 50) tenant admission rejects part of the load with 429 before the cache; the cache raised
the achieved rate from 95–110/s to 140–147/s and lowered the rejected share from 44–53 % to
25–30 % (warm hit ratio 61 %).

## Verification

- Rust unit tests in `public_cache.rs`, `core::public_reads` and `core::cache`: key separation,
  private detection, tag invalidation, freshness bound, listener loss, poisoned mutex, validators,
  coalesced misses, merchant writes.
- Provider suite `public_cache` (`scripts/public_cache.py`): two real replicas and one with the
  cache disabled; shop/channel/language/currency isolation, private bypass, 304, product edit
  across replicas, a real sale keeping content cached with bounded-stale stock, category write
  without an event, direct-SQL settings and catalogue changes, listener termination, identical
  bodies with the cache off.
