# Storefront listing projection: list, category and search reads with facets

The storefront product list, category pages and search (`POST /store-api/product`, the MCP
catalogue read and every component that pages the storefront catalogue) select, filter, sort and
count facets from one projection, `storefront_listing` (catalog/0007), instead of joining
products, translations, channel visibility and category assignments for every request. The
elements of a page are the full product documents, read by primary key and priced by the same
quote path as every other read, so a page's JSON does not depend on which path answered.

## What one row holds

One row per **active root product** (a parent with its variants summarized) and per
**content-language chain** of the shop (the main language and every enabled content language, as a
storefront request in that language resolves its fallback chain). Sales channels do not multiply
rows: a row lists the channels that hide the product (`hidden_channels`).

| Column | Content |
| --- | --- |
| `search_text`, `name_sort` | Effective name and description, each field along the language chain and then the product's own text, lower-cased: the exact string the live search matched |
| `option_text` | Variant option value names in the chain's locales and base languages (`extra.optionValues`) |
| `document` | `tsvector` with the language's text search configuration (`german`, `english`, `french`, … , `simple` without a stemmer) |
| `category_ids`, `category` | Direct category assignments; the legacy category text |
| `prices`, `price_min`, `price_max` | Lowest and highest price of the root and its active variants in every enabled currency (`{"EUR":["9.5","19"]}`), converted by the same exact conversion the catalogue uses; `price_min`/`price_max` in the pricing currency |
| `available` | The root or an active variant has stock |
| `facets` | Facet keys of scalar properties and public [custom fields](custom-fields.md) (`p`, the latter as `custom:<field>`) and of variant options (`o`); option value names in the chain live in `storefront_listing_names` |
| `created_at`, `sales` | Sort keys *newest* and *bestseller* (units sold, from `order_product_sales`) |

## Keeping it current

```mermaid
flowchart LR
  W[Any writer: Studio, imports, MCP, apps, previous release, SQL] -->|statement trigger| D[(storefront_listing_dirty)]
  O[Checkout inserts orders] -->|statement trigger| S[(order_product_sales)]
  D --> K[memory-worker: 500 roots per transaction]
  S --> K
  K --> P[(storefront_listing)]
  R[Read with a new configuration] -->|digest differs| B[Rebuild by cursor, 2,000 roots per step]
  B --> D
```

- Statement-level triggers with transition tables on `products`, `product_translations`,
  `product_categories` and `product_channel_visibility` queue the affected root products once per
  statement. A product update that changes only stock within "in stock", clocks or unlisted columns
  queues nothing, so ordinary checkouts do not touch the queue. The trigger notifies the worker on
  commit; polling (5 s) repairs a lost notification.
- Every transaction leaves its own mark per root product (catalog/0049). Two writers of one product
  therefore never wait for each other in the queue, in whatever order they save, and the worker removes
  only the marks it has seen: a change that commits while its product is being projected keeps its mark.
- The worker (`PROCESS_ROLE=memory-worker` or `all`) takes the marks of up to 500 queued roots of one shop with
  `FOR UPDATE SKIP LOCKED`, reads the roots and their active variants, computes prices per currency,
  availability and facets in Rust and writes one row per language chain with the effective texts
  computed in SQL. Queue removal and the new rows commit together.
- Orders append their line quantities to `order_product_sales` (orders/0007). The worker folds and
  deletes those rows, so concurrent checkouts of one product never wait on a counter row.
- `storefront_listing_state` stores the configuration the shop was projected for (a digest of the
  language chains and the default channel's currency configuration, rates included). A read that
  sees another configuration starts a rebuild: every root product is queued by cursor, then rows
  older than the rebuild and rows of removed chains are swept in batches, then the shop is `ready`.
  `SELECT storefront_listing_rebuild('<shop>')` starts one by hand (after a bulk import that should
  not be projected product by product, or after an incident).
- A shop that was never read from the projection is not projected; its queue marks are dropped and
  its first storefront read starts the rebuild.

## When a read uses the projection

| Request | Projection | Live queries |
| --- | --- | --- |
| No sort, facet, price or availability parameter (the existing contract) | when the shop's chain is completely projected **and** nothing of the shop is queued | otherwise: read-your-writes for every existing client and test |
| `sort`, `filters`, `minPrice`/`maxPrice`, `available` or `facets` | always, once the chain was completely projected (bounded lag) | never; before the first complete projection the request answers 503 (retryable) |
| A B2B buyer with a unit catalogue | no | live; the new parameters answer 400 (private prices are not projected) |
| A category page whose tree selects products by a saved fact query | no | live; the new parameters answer 400 |
| A request language that is not a content language of the shop | no | live; the new parameters answer 503 |

During a rebuild (for example after an exchange rate refresh) reads keep the completely projected
chains; prices in converted currencies may lag until the rebuild ends. Price filters, the price sort
and the price facet are refused (400) in a sales channel whose currency configuration differs from
the default channel's.

## Request fields (all optional)

`POST /store-api/product` accepts, besides `limit`, `after`, `search`, `category`, `categoryId` and
`ids`:

| Field | Meaning |
| --- | --- |
| `sort` | `id` (default, the live order), `relevance` (needs `search`), `price-asc`, `price-desc`, `newest`, `bestseller`, `name-asc` |
| `filters` | `{"properties": {"brand": ["Acme"]}, "options": {"color": ["red", "blue"]}}`: values of one group match any, groups match all |
| `minPrice`, `maxPrice` | Inclusive bounds of the lowest price, in the selected currency |
| `available` | `true` only buyable now, `false` only sold out |
| `facets` | `true` adds `facets` and the exact `total` |

The response adds `facets` (`properties` and `options` groups with values, counts and option
names in the request language; `price` with the selected currency, lowest and highest price and
counts per 1-2-5 bucket; `available` count), `searchMode` (`exact`, `relevance` or `fuzzy`) and
`listingSource: "projection"`. A value of a selected group is counted as if that group were not
selected (disjunctive facets), so a shopper sees how many products another brand would add.

Each product carries the price the cart of the reader will charge for it. `withoutDelivery` or `withDelivery` is added for a
buyer whose two addresses are taxed differently ([What is delivered, and when](checkout.md#what-is-delivered-and-when)).

Known limit: `minPrice` and `maxPrice`, the sorts `price-asc` and `price-desc` and the `price` facet work with the price as it
is stored, not with the tax of the buyer's country. Where that tax differs, a product close to a bound can show a price just
outside it, two products with different tax rates can stand in the wrong order, and the facet counts by the stored prices.

Cursors stay opaque: ID order keeps the product ID; the keyset sorts encode their key and the
product ID; relevance pages by offset up to 10,000 products.

**Search semantics.** The default search keeps the exact live semantics: the search text is a
substring of the effective name and description or of an option value name. `sort: "relevance"`
also matches stemmed words (`chairs` finds `chair` in English) and ranks by text rank, with a name
match first; when it finds nothing on the first page it shows one page of similar words instead
(typo tolerance through trigram word similarity on the effective product name, threshold 0.3,
`searchMode: "fuzzy"`).

## Verification

The `storefront_listing` suite (HTTP + PostgreSQL) compares every page of 17 list, category and
search requests in five request languages with the live answers before the projection existed
(cursors included), and checks language fallback per field, channel visibility, facets against SQL
counts, every sort by complete keyset traversal, price and availability filters, relevance and
fuzzy search, incremental updates (price, stock, translation, description, category, deletion,
variant option, channel visibility, order sales), a rebuild that reproduces the incrementally
maintained rows, and two shops with equal product IDs under forced row security. It also changes two
products in two open transactions in opposite order, and commits a change after the worker took an earlier mark
of the same product: nobody waits in the queue, and no change is lost.

## Measured on L, 30 November 2026 {: #measured-on-l }

Dataset L (`L-v1-seed20261130`: 250,001 root products, 1,000,000 variants, 873,624 translations,
312,586 category assignments, five content languages; catalogue phases only). Debug build, local
PostgreSQL 17 in Docker on a laptop whose Docker VM (7.65 GB) was shared with four other sessions
loading L datasets: PostgreSQL was OOM-killed twice and runs with `shared_buffers=384MB`. Treat the
absolute numbers as an upper bound; the A/B pairs ran back to back under the same conditions.
[Raw results](assets/storefront-listing-2026-11-30.json).

**Projection.** 1,250,005 rows (one per root product and language chain), 1.0 GB table and 1.5 GB
indexes, 6.7 facet keys per product on average. A full rebuild projected about 1,400 rows (280 root
products × 5 chains) per second while the machine was loaded; L takes about 15 minutes.

**One client, 40 requests per case** (p95 ms; *live* means the same request while a queued change
forces the live read):

| Request | Live | Projection |
| --- | ---: | ---: |
| List, 50 products | 27 | 30 |
| Category page (9,307 products) | 33 | 25 |
| Search `cotton`, 75,897 hits | **692** | **33** |
| Search `chair`, 7,695 hits | 106 | 30 |
| Search without a hit | 20 | 15 |
| List sorted by newest | — | 21 |
| Search `chair` + facets (exact, 7,695 counted) | — | 94 |
| Search `cotton` + facets (10,000 counted of 75,897) | — | 132 |
| Search `oak` + facets + material filter | — | 135 |
| Category page + facets, sorted by price | — | 145 |
| Relevance search `chairs` (stemmed) | — | 62 |
| Typo-tolerant search `chiar` | — | 93 |

**`veyndo-load`, profile `listing`, 40 requests per second for 120 s** (p95 / p99 ms, no errors):
search 97 / 149 (SLO 120/250, met), search with facets 152 / 194 (p95 missed), category page with
facets sorted by price 292 / 410 (missed), category page 101 / 228, product list 57 / 86 and product
detail 67 / 95 (both on other read paths; an [earlier run](read-performance.md) measured 51 and 67
on the same dataset shape).

Two plan problems found by the measurement are fixed: an option-name `OR` arm without its partial
index predicate turned a search without hits into a sequential scan (289 ms → 0.9 ms), and typo
tolerance compared the search with whole descriptions (582 ms → 67 ms after limiting it to product names).
Facet counts read at most 10,000 matching products: for a search like `cotton` they describe the
first 10,000 matches (`complete: false`, `total: null`) instead of reading 75,897 wide rows, which
took 1.4–9 s under load and, materialized, drove the database into the memory limit.

### Extrapolation to XL

- **Pages** (list, category, search; ID order and keyset sorts) stop after `limit + 1` matching rows
  in index order, or read a trigram bitmap proportional to the hits for rare terms. They do not grow
  with the catalogue: expect the L values at XL (search 30–35 ms single client, within 120/250 under
  load). The projection grows linearly: about 5 M rows, 4 GB table and 6 GB indexes; the database
  needs memory for the hot part of that. A rebuild at the measured rate takes about an hour; more
  memory-worker replicas share the queue (`SKIP LOCKED`).
- **Facets** are bounded by the 10,000-product sample for very common terms (a sequential scan that
  stops early: 33 ms server time for `cotton`). Medium result sets (5,000–40,000 per language) take
  the bitmap path, whose GIN and tenant/chain bitmaps cover all five language chains and grow with
  the catalogue: the category facet read spends 71 ms of server time at L (28 ms of it in the
  tenant/chain bitmap) and is expected at roughly 200–300 ms at XL, before HTTP and pool queueing.

### Decision

PostgreSQL meets the search SLO (p95 120 ms / p99 250 ms) for **search, list and category pages**
at L and, by construction, at XL. It does **not** reliably meet it for **search and category pages
with facets**: missed at p95 under load at L (152 and 292 ms), and the extrapolation puts XL well
above it. Two PostgreSQL steps remain before an external engine, each one change and one measurement:

1. Hash-partition `storefront_listing` by `chain_key` so each GIN index and bitmap covers one language
   chain instead of five (expected to remove most of the bitmap work above).
2. Count facets from a narrow per-chain facet table (product, facet key) that an index-only scan reads,
   instead of the wide projection row.

If those do not bring faceted reads within the SLO on XL, the next step is an external search
service behind the interface below. **Not implemented**; it needs the owner's decision.

### Interface for an external search service (proposal)

The service replaces the projection's *reads*; the queue, the worker, the language chains, prices
and facet keys stay as they are. The worker sends what it writes today; the reads hand over the same
`ListingQuery` they run today.

```rust
/// A search index for the storefront listing; one implementation per deployment (cell).
pub trait ListingIndex: Send + Sync {
    /// Upserts projected documents (same fields as a `storefront_listing` row) of one shop and chain.
    fn upsert<'a>(&'a self, tenant: &'a str, chain: &'a str, docs: &'a [ListingDocument]) -> PortFuture<'a, ()>;
    /// Removes products (all chains) that are no longer active roots.
    fn remove<'a>(&'a self, tenant: &'a str, products: &'a [String]) -> PortFuture<'a, ()>;
    /// Replaces a shop's documents after a rebuild: everything written before `generation` goes.
    fn finish_rebuild<'a>(&'a self, tenant: &'a str, generation: i64) -> PortFuture<'a, ()>;
    /// One page and, when asked, exact facet counts for a query.
    fn query<'a>(&'a self, q: &'a ListingQuery<'a>, facets: bool) -> PortFuture<'a, (Vec<ListingHit>, Option<Facets>, Option<i64>)>;
}
```

Contract: every call carries the tenant and the service filters by it (an index per cell, tenant as
a mandatory filter, no cross-tenant query); language chains are separate documents with the
language's analyzer; the worker acknowledges a queue batch only after `upsert` succeeded (the queue
stays the source of retries); plain requests keep the read-your-writes rule (live while changes are
queued); cursors and facet semantics (disjunctive per group) stay as documented above; prices, stock
and B2B prices are never authoritative there — checkout re-validates as today.
