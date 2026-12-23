# Fast commerce reads and a scalable database boundary

Rust removes PHP runtime overhead; it cannot remove a network round trip, an
unbounded query or a contended database row. VEYNDO's fast path therefore reuses
immutable decoded context, reduces SQL statements, bounds work and preserves
authoritative purchase decisions. This document separates delivered changes
from the next architecture stages.

## Delivered

| Layer | Behavior | Correctness boundary |
|---|---|---|
| Request context | One settings/language read per scope in an explicit read request; up to eight tenant/channel contexts | No request memoization around write routes or checkout completion; explicit MCP read tools share the same implementation |
| Rust decoded cache | Settings by tenant + sales channel; global language registry; LRU eviction, 256 settings entries, 32 MiB serialized-size-based weight budget | Every new request probes the authoritative primary version; no time-based stale allowance |
| Atomic version check | One SQL statement checks base/override versions and channel existence; unchanged JSON is not returned | UUID identity changes within the write transaction, including direct SQL, restore and delete/recreate |
| Pure read settings | No `BEGIN`, `FOR SHARE`, `COMMIT` around a public configuration preview | Locked transactional settings resolution remains in order placement and mutation paths |
| Browser transport | Identical simultaneous core reads share one request in Studio and storefront | Full tenant, channel, locale, cart, customer and merchant identity in the key; no completed-response cache; mutation admission barriers |
| Static frontend | Fingerprinted JS/CSS gets immutable one-year browser caching; shell revalidates; deterministic gzip/Brotli sidecars | Native variants include `Vary: Accept-Encoding`; dynamic API responses default to `no-store` |
| Fresh admission snapshot | Domain, tenant existence, staging parent, status and channel share one SQL statement per anonymous/bootstrap request; personal identity lookup joins its selected channel | Server-owned request extension; no cross-request status/rights cache; hosted proxies retain the originally admitted mount |
| Public asset admission | Native public shell/assets skip SQL identity checks, including an expired bearer | Hosted/private shop assets, scoped uploads, product pages and previews still require current admission |
| HTTP compression | Gzip/Brotli for explicitly selected secret-free read models | Credentials, customer/cart/order/payment responses, MCP/UCP, arbitrary hosted HTML, SSE and ranges retain their security/delivery boundary |
| Inventory batching | One statement per stock deduction/allocation/release phase, rather than per item | Checkout retains sorted product locks; release locks in the same order and uses persisted quantities exactly once |
| Overview facts | One SQL statement for bounded recent activity, order/revenue/learning facts; at most three independent read branches | Historical currencies stay separate; history aggregates still need incremental projections for very large shops (4–5 s at 200,000 orders, see R1) |
| Category tree | `category_tree` projection; one level, breadcrumb, search or chosen IDs per read | Navigation without parameters stops after 2,000 entries at a complete level; whole-tree merchant read only within 2,000 categories |
| Studio searches | Trigram candidates (`order_search_text`, `customer_directory_text`, `order_guest_contact_text`) before the unchanged exact `strpos` filters | Orders without an order email stay candidates (their email lives in the cart) |
| Decoded settings ownership | Warm reads borrow `Arc<Settings>`; mutations clone only at their actual mutable boundary | Existing version checks, checkout locks and cache weight limits remain authoritative |
| SQL pool | Validated max/min connection count and queue deadline per process; overload returns HTTP 503; acquire-wait and saturation metrics | One fleet budget formula, checked against the server at startup ([capacity](capacity.md#connection-budget)) |

The cache's byte budget is an estimate based on serialized payload size, not a
proof of exact allocator/RSS usage. Cold concurrent misses can duplicate decoding;
there is no distributed single-flight mechanism. Actual query execution, not
cache membership, determines channel existence on every new request.

The [shop baseline](../components/shop/migrations/0001-baseline.sql) stamps basis/override rows
before every insert/update. The global language registry changes version on actual
inserts, updates, deletes and truncation. Conflict-only registration does not
invalidate the fleet or lock the global version row. Cache state is local to one
process and discarded on restart. Authoritative version probes observe committed
changes even if the new outbox notification listener is unavailable. The SQL statement uses PostgreSQL's
[MVCC snapshot](https://www.postgresql.org/docs/current/mvcc-intro.html).

Within an admitted read request the first loaded context is reused. A concurrent
change is observed by the next request; this is not a whole-request transactional
snapshot of products, carts and every other table. Anonymous catalogue reads are
response-cached for at most 5 s with event invalidation
([public response cache](public-response-cache.md)); carts, accounts and orders are not. Checkout validates current canonical data under its existing
transaction and locks. Authentication, membership, revocation and app action
permissions continue to use their current checks.

## Local matched result, 5 October 2026

Median of each workload's three round-level p95 values; SQL counts include
transaction statements and exclude the asynchronous diagnostic counter write.
The before/after JSON responses are identical. All 7,200 timed requests completed
and validated without an error.

| Workload | SQL statements before / after | p95 before / after | p95 reduction |
|---|---:|---:|---:|
| storefront-list | 10 / 5 | 57.47 / 28.61 ms | 50.2% |
| storefront-detail | 23 / 13 | 112.76 / 63.20 ms | 44.0% |
| admin-catalog | 13 / 8 | 72.57 / 41.99 ms | 42.1% |
| mcp-catalog | 10 / 5 | 53.91 / 33.20 ms | 38.4% |

[Raw samples, hashes and scope](assets/read-performance-2026-10-05.json).
The after build was measured from the recorded working tree; its source-tree
digest is retained. SQL tracing was enabled for separate statement counts and
disabled during timing. These figures measure the shared backend path, not
browser rendering or AI latency.

## Local matched hotpath result, 8 October 2026

Baseline source: `769b5d3524692842609bf1e29391ad88ae9ca54e` (already includes the
earlier reset-query removal and identity/grant consolidation). Same debug profile,
local PostgreSQL 17, six synthetic products, 16 clients, three 300-request rounds
for five workloads on each binary: **9,000 timed requests, zero errors**. Median
of three round-level p95 values below; all raw rounds and response fingerprints
are retained. Some rounds have substantial outliers; these short closed-loop
samples do not establish fleet tail-latency guarantees.

| Workload | Measured SQL statements before / after | Median round p95 before / after |
|---|---:|---:|
| storefront-list | 19 / 16 | 17.37 / 18.93 ms |
| storefront-detail | 40 / 36 | 27.20 / 21.59 ms |
| host-catalog | 24 / 16 | 17.12 / 14.05 ms |
| admin-catalog | 16 / 16 | 14.15 / 14.49 ms |
| mcp-catalog | 20 / 16 | 21.90 / 20.20 ms |

SQL counts are medians of seven independently traced samples; timing runs disable
SQL tracing. Counts include pool scope-binding and transaction statements, exclude
the asynchronous diagnostic counter write, and can vary slightly with background
connection work. They are observed statements, not the number of business queries.

| Delivered response | SQL before / after | Wire bytes before / after (gzip) |
|---|---:|---:|
| asset | 2 / 0 | 262,763 / 84,112 |
| host-catalog | 24 / 16 | 7,378 / 1,607 |
| dashboard | 41 / 23 | 12,518 / 3,018 |

The JavaScript entry is byte-identical after decompression. All five business
responses retain equal fingerprints. The overview contains three actual synthetic
orders in EUR/EUR/USD; currency-separated totals and mixed-currency-day null totals
match. Only changing HTTP activity counters are excluded from its fingerprint.
Brotli variants, range/MIME/cache negotiation, uncompressed auth and hosted assets
are separately exercised on real HTTP. No model, payment provider or external
message is involved.

[Raw samples, binary/source hashes and delivery checks](assets/read-performance-2026-10-08.json).
The changed build was measured from a working tree with its source-tree digest
retained. These figures do not measure browser rendering, slow AI requests, cold
database behavior, large shops or production capacity.

## R1 hot paths on an L-sized shop, 30 November 2026

One shop with 150,000 root products, 50,000 variants, 150,000 translations, 56,424
categories four levels deep, 300,000 category assignments, 200,000 orders and 50,000
customers (synthetic, local). Debug build against PostgreSQL 17 in Docker on the same
machine, `PROCESS_ROLE=http`, closed loop: 200 requests at 8 clients after 20 warm-up
requests (16 at 4 clients when one serial request took at least 200 ms; checkout: 60 at 4
clients). SQL is `pg_stat_statements` calls per request, including transaction control and
scope `SET`s. Baseline: main `784ce703`. [Raw results and dataset](assets/read-performance-2026-11-30.json).

| Workload | SLO p95/p99 ms | Before p95 (SQL) | After p95 / p99 (SQL) | Change |
|---|---:|---:|---:|---|
| Storefront list | 50/100 | 44 (28) | 51 / 85 (28) | unchanged path |
| Storefront list of a category | 50/100 | HTTP 400 after 418 | 63 / 71 (32) | admission reads one projected path instead of the whole tree |
| Product detail | 60/120 | 67 (46) | 67 / 71 (46) | unchanged |
| Search, rare term | 120/250 | 87 (26) | 39 / 43 (26) | option-value branch uses `product_option_value_roots` |
| Search, common term (18,000 hits) | 120/250 | 235 (29) | 271 / 297 (29) | **missed**, see below |
| Navigation without parameters | 40/80 | HTTP 400 after 438 | 107 / 154 (26) | cut after the last complete level (424 entries, 53 KB) |
| Navigation level (`parentId`) | 40/80 | — | 24 / 28 (28) | new |
| Navigation breadcrumb (`categoryId`) | 40/80 | — | 23 / 26 (26) | new |
| Cart line item | 60/120 | 262 (291) | 180 / 182 (292) | unchanged path, **missed** |
| Order placement | 150/300 | 125 (129, partly 409) | 174 / 183 (129) | unchanged path, **missed** at p95 |
| Studio products | 120/250 | 47 (36) | 58 / 63 (36) | `product_category_scope` serves the per-row category IDs |
| Studio products sorted by name | 120/250 | 633 (38) | 620 / 620 (38) | **missed**, see below |
| Studio categories: level / search / breadcrumb | 120/250 | HTTP 400 after 109 (whole tree) | 14 / 26 / 17 | new bounded reads; Studio loads levels lazily |
| Studio orders | 120/250 | 268 (22) | 146 / 167 (22) | **missed** at p95: 509 KB for 50 orders |
| Studio order search | 120/250 | 24,055 (26) | 186 / 238 (22) | trigram candidates by primary key; same response bytes |
| Studio customers search | 120/250 | 686 (24) | 54 / 93 (22) | `customer_directory_text`, `order_guest_contact_text` |
| Studio overview (dashboard) | — | 8,856 (41) | 11,009 (39) | **missed**: scans the order history |

The search, list and Studio search responses are byte-identical before and after.

**Still missed, input for R2/R3.**

1. *Studio overview* totals and revenue read every order of the shop (4–5 s serial at 200,000
   orders). It needs the incremental per-tenant/day/currency order read model of the next
   stages below; a trigger-maintained counter row would serialize concurrent checkouts.
2. *Cart line item* (≈23 scoped transactions, 290 statements) and *order placement* (129):
   the cost is the number of transactions per request (each binds its scope in one round
   trip plus the ticket), not a slow statement. Fewer, shared read transactions per request.
3. *Studio order list* returns each full order document including its cart (≈10 KB per
   order). A summary projection for the list is an API change for Studio, apps and MCP.
4. *Studio products sorted by localized name* computes the translated name of every root
   product before sorting; it needs a maintained localized sort key per content language.
5. *Storefront search for a very common term*: the trigram estimate (48 rows for 18,000
   matches) picks a bitmap scan over all hits instead of the ID-ordered scan that would stop
   after one page. A search projection or a two-phase query is needed.
   **R2:** the [storefront listing projection](storefront-listing.md) answers it: `cotton` with
   75,897 hits on L went from 692 to 33 ms p95 (one client), with facets, sorts and typo tolerance.
6. *Navigation without parameters* still returns up to 2,000 entries (53 KB here) for
   storefronts that render the whole tree; `CatalogNavigation.tsx` and the remaining Studio
   pickers (product categories, catalogue filter, channel root, automation, agent views) still
   read whole trees within 2,000 categories and should move to the bounded reads.

## Bounded category reads

`category_tree` (catalog/0006) is a projection of `categories`: the path from the top
category, the depth and the direct (and active, visible) child counts. A row trigger keeps it
current for every writer, including the previous release during a rolling deploy and direct
SQL; a move re-paths the moved subtree, counts are recounted per parent. Reads are bounded:

| Read | Rows |
|---|---|
| `GET /api/merchant/categories?parentId={id}` (`parentId=` for the top) | one level, ≤200 per page, `nextCursor` |
| `?search=text` | ≤50 names in any content language (`category_name_search`) |
| `?ids=a,b` / `?pathOf={id}` | ≤200 chosen / one breadcrumb |
| `/store-api/navigation?parentId=` / `?categoryId=` | one active level / one active breadcrumb |
| `/store-api/navigation` (`?depth=`) | breadth first, ≤2,000 entries, cut after the last complete level (`complete`) |

A category listing admits its category by the projected path: the channel root must be on
it and every category from the root down must be active and linked to its parent. A stale or
broken path (a deleted ancestor) refuses. Without parameters the merchant read still returns
the whole tree of shops within 2,000 categories (`complete: true`).

## Query plan regression guard

The provider suite `query_plans` (`scripts/query_plans.py`) loads dataset M
(`scripts/testing/query_plans_dataset.sql`: 20,000 root products, 5,110 categories, 20,000
orders, 5,000 customers and 50,000 records of each kind a business model leads) into its own
database, enables `auto_explain` (JSON, no ANALYZE)
for that database only and sends the requests of the SLO table plus the Studio lists
(anonymous requests with `Cache-Control: no-cache`, so the public response cache does not
answer them without SQL). It
reads the plans of the statements the code actually runs from the container log and compares
them with `scripts/testing/query-plans.json`, the 40 most expensive distinct statements:

- it fails on a sequential scan of a large table (at least 5,000 rows in M) unless the
  snapshot allows it with a reason: the Studio overview's live aggregation, which runs only
  while the incremental order totals are being rebuilt, and the record lists, which count and
  order every record their filter matches in a dataset of one shop;
- it fails when a statement of a record list with a model filter (rentals, reservations, access
  rights, shares of partners, metered periods) takes 100 ms or longer at the best of five runs;
- it fails when a recorded plan's shape (node types, tables and indexes in pre-order) has a
  similarity below 0.75 to the snapshot; statements cheaper than planner cost 20 (lookups on
  tiny tables whose index choice flips on ties) and smaller changes are reported;
- it fails when fewer than 20 recorded statements were captured.

Plans are repeatable because M's statistics read every row (`default_statistics_target`
1000), `VACUUM (ANALYZE)` sets the visibility map and the database forces custom plans; the
generic plans PostgreSQL may switch to after five executions are not covered. A deliberate
change re-records the snapshot:

```sh
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only query_plans
TEST_DB_CONTAINER=… DATABASE_URL=… python3 scripts/query_plans.py --write
```

Dropping `order_search_text` and `category_children` in the dataset makes the guard fail with
seven regressions (negative control); `--self-test` checks the log parser and comparison
without a database. The suite needs a superuser `DATABASE_URL` (to set `auto_explain` per
database) and the Docker container's log.

## Configuration and reproduction

```dotenv
DB_POOL_MAX=20
DB_POOL_MIN=0
DB_POOL_WAIT_MS=5000
READ_CONTEXT_CACHE=true
```

Set `READ_CONTEXT_CACHE=false` to disable decoded caches and request memoization.
The SQL read optimization still works without a cache. The pool deadline bounds
waiting for a connection; it does not cancel every executing SQL statement or
provide tenant fairness. A pool maximum of one can serve serial reads but is
inappropriate for paths holding a transaction while acquiring another connection.

`/api/runtime` exposes aggregate cache/pool diagnostics only to the existing
instance bootstrap credential when bootstrap authentication is enabled. Personal
merchant sessions receive `performance: null`, preserving fleet activity privacy.
Public production hosting disables that credential. The authenticated platform
infrastructure API now exposes pool/cache diagnostics, process admission metrics
and strict-runtime configuration status; external telemetry export remains open.

Run the real two-replica regression against a disposable database:

```sh
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only read_performance
```

It checks committed writes, overrides and deletion, settings delete/recreate
without a revision bump, transaction rollback, language registration, unchanged
conflict inserts, tenancy, immediate membership revocation, cache-disabled mode,
cold process restart, HTTP cache policies and overload/recovery with a one-slot
pool. It also checks zero-SQL native assets, byte-identical precompressed variants,
MIME/range/negotiation behavior, secret-safe compression exclusions and immediate
shop pause/private-channel changes on both warmed replicas. It contacts no model or payment provider and sends no external messages.

Optional baseline measurement: retain an original binary and its exact source
commit before building the change, then run the same script with:

```sh
PERFORMANCE_BASELINE_BIN=/absolute/path/to/before-binary \
PERFORMANCE_BASELINE_REF=original-source-commit \
python3 scripts/verify_integration.py --container veyndo-postgres-1 --only read_performance
```

The baseline must support the same business contract and be built with the same
profile. Reports include binary/source hashes, all raw samples, SQL statement
counts measured separately from latency, and equal-response fingerprints.
Local probes use six synthetic root products, three rounds of 300 requests per
workload, 16 clients, debug binaries and a shared local PostgreSQL instance.
They are a closed-loop comparison, not a saturation or production capacity test.
The [million-product benchmark](benchmarks.md) is a separate prior measurement;
do not transfer the small-fixture percentage improvement to that dataset.

## Next architecture stages

1. **Incremental read models.** Publish per-tenant/day/channel order and support
   aggregates through the durable outbox instead of scanning the full order
   history whenever a dashboard opens. Keep idempotent event IDs, replay/rebuild,
   an exposed update watermark and a canonical drill-down path. The knowledge
   workspace uses bounded evidence retrieval; graph/vector projections do not
   replace transactional product or payment authority.
2. **Versioned public content projections.** Separate descriptions/media/category
   content from live stock and customer-specific pricing. An edge cache key must
   include tenant/domain, channel, effective locale, currency and relevant
   content/app/configuration revisions. Never place personalized B2B responses,
   cart tokens or private knowledge in a public cache. Content invalidation comes
   from committed events; cache failure falls back to the origin. **Delivered as
   an in-process public response cache with edge headers**, see
   [public response cache](public-response-cache.md); separate content
   projections and an edge cache remain open.
3. **One fleet connection budget.** Keep PostgreSQL as the transactional primary;
   avoid multiplying connections indefinitely with Rust replicas. For example,
   four HTTP replicas with 12 connections and three workers with four connections
   reserve 60 application connections, before operator/setup/failover headroom.
   A shared pooler is a deployment option, not an automatic speed improvement.
   Validate prepared statements, session `SET` values and advisory locks against
   the [PgBouncer mode compatibility table](https://www.pgbouncer.org/features.html).
   Existing setup uses a dedicated session; do not route migration/session-lock
   work through an untested transaction pooler.
4. **Fair admission and independent cells.** Bound per-tenant in-flight work and
   queue length at the gateway; preserve separate checkout and AI/background
   budgets. Distribute shops into independently operated PostgreSQL/Rust/search
   cells; grant very large shops dedicated capacity. Partition event/order history
   by measured access/retention needs. PostgreSQL
   [partitioning](https://www.postgresql.org/docs/current/ddl-partitioning.html)
   does not itself distribute writes across machines. Tenant movement requires
   copy/catch-up, single-writer fencing and tested cutover/restore.
5. **Optional shared cache when measured useful.** A self-hosted Valkey cache can
   share public projections and burst protection across replicas. Keep durable
   authority in PostgreSQL and define miss/failure behavior. The
   [Valkey cluster design](https://valkey.io/topics/cluster-spec/) documents
   asynchronous replication and possible acknowledged-write loss: do not use it
   as the sole order, inventory or payment ledger. It is proposed, not installed.
6. **Measure the full buyer/admin path.** Track DB wait vs execution, per-route
   p95/p99, payload/serialization costs, cache hit/miss, outbox lag, browser
   navigation-to-content and retained component requests. Run release builds at
   fixed arrivals against realistic million-product/many-tenant data, then
   import/slow-app/AI interference and failure cases. The current frontend already
   splits workspaces; its rich editor and shared language bundles still need
   bundle-specific profiling. No browser navigation latency improvement was timed
   in the API probe.

See [the broader scalability plan](scalability.md) for the fault-isolation, inventory,
backup and cost contract. Async cache/SQL correctness is tested here; the existing
Lean policy extraction does not prove database, browser or distributed behavior.

## Production foundation update

Committed outbox events now notify every replica to evict the affected tenant's
settings cache. Configuration writes emit an explicit event. Reconnect clears the
cache, and authoritative versions remain the correctness gate; notification delivery
is not durable business delivery. HTTP/worker processes reserve their pool plus two listeners against a database-backed
fleet budget. Identity/grants/status are consolidated into one current lookup, and
session mode removes the extra reset query. The subsequent request-hotpath change
shares one fresh domain/environment/status/channel/mount snapshot and joins the
selected channel into personal identity resolution. Transaction-mode PgBouncer is supported
through `ScopedPool` and SET LOCAL, with direct/session notification listeners.
The dated latency baseline above predates these changes; do not reuse it as a
measurement of the hardened path. Admission leases also add real SQL work.

HTTP has bounded local and shared tenant permits, reserved checkout capacity,
429/Retry-After saturation responses, persistent login throttles, daily interactive
AI quotas and operator histogram buckets. Actual model calls and app/provider work
have shared concurrency caps. Token/spend quotas and telemetry export remain open.
[Security and database configuration](security.md).

## CPU and RLS changes deliberately requiring measurement

The extra session-mode reset was removed by the earlier core-hardening change,
not measured as part of this comparison. Every borrow still binds its current
server-derived scope; transaction-mode poolers use `SET LOCAL`. Retaining a pool
connection for an entire HTTP request would also retain it during nested reads or
external calls and can starve/deadlock small pools. It was not introduced.

An alternative allocator, fat LTO and `target-cpu=x86-64-v3` are hypotheses, not
risk-free improvements. No allocator throughput percentage has been established;
CPU-specific binaries can fail on a different hosting architecture. Profile
release allocations/serialization and compare representative deployment hardware
before choosing these changes. Existing portable release settings remain in use.
