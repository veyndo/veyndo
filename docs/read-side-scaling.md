# Read-side database scaling: replica reads, incremental projections, object-storage media

This page describes the building blocks of the read side and the steps to switch the optional
ones on in production. The read replica and object storage are off by default: without their
variables every read uses the primary and media comes from PostgreSQL. The projections are
always on.

| Building block | Owner | Switch |
| --- | --- | --- |
| Read replica for marked reads | `crates/runtime/src/read_replica.rs`, `scoped_pool.rs`; configuration in `components/core/src/store/config.rs` | `DATABASE_READ_URL` |
| Incremental order totals (merchant overview) | `components/orders` (`0008-order-totals.sql`, `store/order_totals.rs`, `service/order_totals.rs`) | always on (migration) |
| Incremental review aggregates (product detail) | `components/catalog` (`0008-review-stats.sql`) | always on (migration) |
| Object storage + CDN for media | `components/catalog/src/service/media_objects.rs`, `domain/object_signature.rs` | `MEDIA_STORAGE=object` |

## 1. Read replica

### What uses it

Only call sites that explicitly ask for it reach the replica:

- `ScopedPool::replica_reads()` / `begin_replica_read()` — public catalog listing with its
  facets, product page family/variant reads, the product page's review list and aggregate
  (`components/catalog/src/store/{catalog_reads,listing}.rs`,
  `components/checkout/src/http/product_detail.rs`) and the facts a category page selects by
  (`components/intelligence/src/store/category_facts.rs`);
- merchant reports: the overview facts (`components/intelligence/src/store/overview.rs`), the
  report snapshot (`components/studio/src/store/reports.rs`) and the agreement list of the
  replica check (`src/glass_ops.rs`).

Everything else — every write, checkout, cart lookups, merchant editors and every read that
must see the caller's own preceding write — keeps using `begin()` / the pool executor on the
primary. A replica transaction is `REPEATABLE READ READ ONLY`, so an accidental write fails
instead of reaching a wrong server.

Public reads are therefore **bounded-stale**: a merchant who edits a product sees the edit at
once in the editor (primary), while the public listing may show the previous state for at most
`DB_READ_MAX_LAG_MS`. Checkout always validates price, eligibility and stock on the primary.

### Lag bound and fallback

A monitor samples the primary's `pg_current_wal_lsn()` (one statement on the existing system
pool) and the replica's `pg_last_wal_replay_lsn()` every 500 ms. The lag is the age of the
oldest primary position the replica has not replayed (resolution: one sample). A marked read
uses the replica only when

- the last measurement is younger than 3 s, and
- the lag is at most `DB_READ_MAX_LAG_MS`, and
- the scope is a tenant/personal/actor scope (system and denied work always stays primary).

Otherwise it opens a read-only snapshot on the primary. The replica pool connects lazily, so an
unreachable replica never blocks startup; a replica URL that points at a primary (no recovery)
is measured as lag 0.

### Same signed scope on both pools

The replica must be a **physical** streaming replica of the primary: it then has the same roles,
the same forced row-level security and the same `veyndo_authority.keys`. `DATABASE_READ_URL`
uses the **tenant login** (the same user as `DATABASE_TENANT_URL`), and Core signs the same
role-bound ticket for both servers. Before using a replica transaction Core binds the ticket and
asks the replica's own `veyndo_scope_guard()` whether it accepts it for that tenant, in the same
statement. A replica that has not yet replayed a freshly rotated signing key would otherwise
answer with *empty* rows under forced RLS; instead the read falls back to the primary. The lag
bound (≤ 30 s) stays below the 60 s key refresh. If the replica's login is not the tenant login
the replica is disabled for the process.

### Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_READ_URL` | unset | Tenant login at the replica host; unset = no replica |
| `DB_READ_POOL_MAX` | 8 | Replica connections per process (lazy) |
| `DB_READ_CONNECTION_BUDGET` | 40 | Replica server budget; startup checks `DB_READ_POOL_MAX × DB_MAX_PROCESSES ≤ budget` |
| `DB_READ_MAX_LAG_MS` | 5000 | 100..30000; above it marked reads use the primary |

The replica is a separate server, so its pool does not count against the primary's
`DB_CLUSTER_CONNECTION_BUDGET`. When `DATABASE_READ_URL` points at the primary, set
`DB_READ_ON_PRIMARY=true` so that it does.

### Metrics

`GET /api/platform/metrics` (operator) carries a `database` object per process:
`primary.{size,idle,max}` and `replica.{configured,admitting,disabled,inRecovery,lagMs,maxLagMs,
measurementAgeMs,replicaReads,fallbacks{lag,unmeasured,scope,error,disabled},monitorErrors,
pool{size,idle,max}}`. The Prometheus text adds `veyndo_db_pool_connections`,
`veyndo_db_replica_lag_milliseconds` (−1 unmeasured), `veyndo_db_replica_admitting` and
`veyndo_db_marked_reads_total{pool,reason}`.

## 2. Incremental projections

### Merchant overview order totals

The overview reads its order counts and sums from a projection:

- a row trigger on `orders` appends one signed delta per inserted, deleted or re-priced order to
  `order_total_deltas` (append-only: concurrent checkouts never wait on a shared counter row);
- the memory worker (`PROCESS_ROLE=all|memory-worker`) folds deltas into `order_totals` (per
  invoice currency) and `order_daily_totals` (per UTC day and currency), at most 5,000 per shop
  and call;
- the overview reads folded rows plus the not yet folded deltas, so its figures are exact at any
  moment; folding only keeps the remainder small. Days are UTC days. The response carries
  `summary.totalsSource` (`incremental` or `rebuilding`).

**Rebuild per shop** (repair, or after a manual data correction):
`SELECT public.order_totals_rebuild_start('<shop>');` — the memory worker then recounts the shop
in keyset batches of 5,000 orders over `(created_at, id)`. While it runs, the overview of that
shop is aggregated live; deltas of orders the scan has not reached yet wait, and every batch
drops the deltas its own snapshot already reflects, so concurrent orders are neither lost nor
counted twice (`order_projections` suite).

The migration `orders/0008` backfills existing shops inside its transaction; `CREATE TRIGGER`
blocks order writes until it commits, so plan the deploy for a quiet minute on a very large
database.

### Product review aggregates

`product_review_stats` holds count and rating sum of the approved reviews per family (root
product with its variants). Row triggers on `product_reviews` (insert, delete, approval or rating
change) and on `products` (a product with reviews changes parent) keep it exact in the writing
transaction. Product detail reads one row instead of aggregating every review of the shop; its
latest-50 list visits only the family members' reviews.
`SELECT public.product_review_stats_rebuild('<shop>', <after>, <limit>)` recomputes a shop in
bounded batches of families (returns the cursor, NULL when done).

## 3. Media from object storage

With `MEDIA_STORAGE=object`, Core copies media bytes to an S3-compatible bucket under
content-addressed keys and answers deliveries with a redirect instead of streaming the bytes:

| Route | Checks (unchanged, in Core) | Redirect |
| --- | --- | --- |
| `/store-api/site-media/{id}` (page images) | shop scope | `MEDIA_PUBLIC_BASE_URL/public/<shop>/site-media/<sha256>`, `Cache-Control: public, max-age=3600` |
| `/store-api/assets/{id}` (product images, attachments, 3D models) | published, product context, sales-channel admission | signed URL to `private/<shop>/assets/<sha256>`, redirect `private, no-store` |
| `/api/merchant/assets/{id}` (model preview) | merchant + `catalog.read` | signed URL |
| `/store-api/orders/{order}/downloads/{asset}` | order ownership + confirmed payment | signed URL |

Signed URLs use AWS Signature V4 (implemented in `domain/object_signature.rs`, verified against
the published AWS example). The signing time is rounded down to a window of
`MEDIA_SIGNED_URL_SECONDS` and the URL is valid for two windows, so browsers and a CDN can cache
one URL per window. PostgreSQL keeps the bytes as the authoritative copy: a new upload is copied
at once, older files on first delivery; if the bucket is unavailable during that copy, Core
streams the bytes as before. A file that already has an object copy is redirected without
contacting the bucket.

| Variable | Meaning |
| --- | --- |
| `MEDIA_STORAGE` | `database` (default) or `object` |
| `MEDIA_OBJECT_ENDPOINT` | `https://host[:port]` of the S3 API (path-style requests) |
| `MEDIA_OBJECT_BUCKET` | bucket name |
| `MEDIA_OBJECT_REGION` | signing region, default `us-east-1` |
| `MEDIA_OBJECT_ACCESS_KEY_ID`, `MEDIA_OBJECT_SECRET_ACCESS_KEY` | bucket credentials (secret group) |
| `MEDIA_PUBLIC_BASE_URL` | CDN origin URL that serves the bucket's `public/` prefix |
| `MEDIA_SIGNED_URL_SECONDS` | signing window, 30..3600, default 300 |

The bucket's `public/` prefix must be anonymously readable (it is the CDN origin);
`private/` must not be. The `media_objects` suite checks both against a local MinIO.
When the locked copy of a [moved shop](managed-hosting.md#the-locked-copy) is deleted, Core lists the two prefixes of the
shop and removes every object in them, so its key also needs `ListBucket` and `DeleteObject`. Each installation has a
bucket of its own.
The database bytes stay required: PostgreSQL is the authoritative copy of every file.

## 4. Northflank steps (operator action)

Order: deploy the release with both switches off, let the migration job apply every pending
migration, then enable the replica, then media.

### 4.1 Read replica for `postgres-compatibility`

1. Project `vendune` → addon `postgres-compatibility` → *Settings / Resources*: raise the number
   of replicas from 1 to 2 (Northflank runs the extra instance as a streaming replica of the
   primary). Same plan size as the primary is recommended.
2. After the replica is healthy, open the addon's *Connection details*: Northflank shows a
   read-only (replica) host next to the primary host. Verify the variable name in the addon's
   secret output; it is the one that resolves to the replica service.
3. Build `DATABASE_READ_URL` from `DATABASE_TENANT_URL` by replacing only the host with the
   replica host (same tenant login, password, database and `sslmode`). Store it in the Core's
   secret group (not in `staging-shared`).
4. Add to the Core service: `DB_READ_POOL_MAX=8`, `DB_READ_CONNECTION_BUDGET` ≤ the replica's
   `max_connections` minus headroom (e.g. 40 for two Core instances), `DB_READ_MAX_LAG_MS=5000`.
5. Restart both Core instances. Check `GET /api/platform/metrics`: `database.replica.inRecovery`
   true, `admitting` true, `lagMs` small, `replicaReads` growing under storefront traffic; the
   Prometheus series `veyndo_db_replica_lag_milliseconds` for alerting (e.g. > 5000 for 5 min).
6. Rollback: remove `DATABASE_READ_URL` and restart; nothing else changes.

### 4.2 Object storage and CDN for media

1. Create an S3-compatible bucket: either a Northflank MinIO addon in `vendune` (internal S3 API
   plus a public port for the CDN origin) or an external S3/R2 bucket in the EU region.
2. Bucket `veyndo-media`; anonymous **read** only on prefix `public/`
   (`mc anonymous set download <alias>/veyndo-media/public`); no anonymous access to `private/`.
3. Create an access key limited to that bucket (PutObject, GetObject, DeleteObject, ListBucket).
4. Put a CDN in front of the public origin (e.g. `media.veyndo.ai` → bucket URL); cache by full
   URL, honour origin `Cache-Control`.
5. Core secret group: `MEDIA_OBJECT_ACCESS_KEY_ID`, `MEDIA_OBJECT_SECRET_ACCESS_KEY`; Core env:
   `MEDIA_STORAGE=object`, `MEDIA_OBJECT_ENDPOINT=https://<s3 api host>`,
   `MEDIA_OBJECT_BUCKET=veyndo-media`, `MEDIA_OBJECT_REGION=<region>`,
   `MEDIA_PUBLIC_BASE_URL=https://media.veyndo.ai/veyndo-media` (path that maps to the bucket root),
   `MEDIA_SIGNED_URL_SECONDS=300`.
6. Restart Core; open a product page and a designed page: image requests answer `302` to the
   CDN / signed bucket URL. Existing files are copied on their first request.
7. Rollback: `MEDIA_STORAGE=database` (bytes never left PostgreSQL).

Related: [scalability](scalability.md), [observability](observability.md),
[tenant isolation](tenant-isolation.md), [authenticated database scope](authenticated-database-scope.md).
