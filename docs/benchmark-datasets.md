# Benchmark datasets: M, L and XL shops through the real schema

`veyndo-dataset` (source in `tools/dataset`) creates one disposable shop and
loads a deterministic synthetic dataset into it. The
[load harness](benchmarks.md#load-harness-open-model-runs-against-slos) and the
measurements of the read paths use these shops. The tool is a development and operator tool.
It is built into its own image (`deploy/Dockerfile.dataset`) and never into
the commerce server image.

| Size | Products | Variants | Categories | Content languages | Customers | Orders (2 years) | B2B companies |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M | 50,000 | 200,000 | 1,999 + root | 4 | 100,000 | 500,000 | 200 |
| L | 250,000 | 1,000,000 | 10,000 | 5 | 500,000 | 2,000,000 | 500 |
| XL | 1,000,000 | 5,000,000 | 50,000 | 5 | 2,000,000 | 10,000,000 | 1,000 |

`S` (500 products) exists to test the tool itself.

M keeps the whole category tree at 2,000 nodes including the root, which is the most
categories one navigation response returns. L and XL exceed it on purpose (10,000 and
50,000 categories). A `categoryId` filter reads its subtree from the `category_tree`
projection and works at every size; a larger navigation is read level by level with
`parentId`.

## What the data looks like

Every row is a pure function of the seed (default `20261130`), the size and the
row index. The same size and seed always give the same ids, names, prices and
sample ids, on any database.

- **Categories**: a tree under the shop's root category with seven levels.
  Level sizes grow geometrically, so most branches end at depth 5 to 7. Names
  exist in every content language; about 8 % of the non-main names are missing
  and inherit the main language.
- **Products**: parent products with skewed popularity per category. Variant
  counts per parent range from 0 to 48: 26 % of parents have no variants, a few
  have 24 or 48. Prices are log-normal (median about 39 EUR) with retail
  endings. 85 % use the standard tax rate and 15 % show a list price.
  Media are references (`/media/dataset/…`), not files.
- **Translations**: each non-main language has a translation row for 88 % of
  parents. Of those rows, 5 % leave the name and 15 % the description empty, so
  they inherit the main language. Variants have no translation rows of their own.
- **B2B**: 12 % of parents carry `business` quantity tiers. 6 % of customers
  are business customers. The first companies are created with their units and
  buyers through the native B2B onboarding API (`/api/b2b/company.create`,
  `member.save`).
- **Stock**: every catalogue row has at least 10,000 units, so load scenarios can
  buy for hours. The separate product `r1-hot-sku` starts at exactly 100 units
  and never appears in the order history.
- **Customers**: one or two addresses each, the first as default billing and
  shipping address. All share one Argon2id password hash of
  `DATASET_CUSTOMER_PASSWORD`.
- **Orders**: two years of history ending at the anchor date (default
  2026-11-30), growing volume with a November/December peak. Each order has one to
  seven lines with best-seller skew, 12 % are guest orders, 4 % are cancelled and
  older orders are paid and delivered. Each order has its completed cart, shaped
  like checkout's (the cart also embeds the placed order).

## How the load keeps the schema's rules

1. The shop is created through `POST /api/platform/shops` with a personal
   operator session (`seedCatalog: false`). Its settings, channel, roles, root
   category and automation come from the normal provisioning path. Missing
   content languages are enabled through `PUT /api/merchant/commerce`.
2. Rows are copied (`COPY`) into per-connection temporary tables and moved with
   `INSERT … SELECT` into the real tables. The insert runs in a transaction with
   the same tenant scope the server uses (`rac.tenant`, system scope off), so
   row security, constraints, foreign keys and every trigger apply. These
   triggers include entity history, product lexemes, the embedding queue and
   exact prices. With `DATASET_DB_ROLE=veyndo_runtime` each transaction also
   runs as the runtime role. A local superuser login does not bypass row
   security then.
3. History rows carry source `import`, the reason `r1-dataset <size> seed <seed>`
   and the operator as actor. Revisions and content clocks start at 1.
4. After the load the tool checks the counts, revisions, exact prices, default
   addresses, the history and lexeme projections and row-security isolation. It
   reads through the storefront (category, category id, common, rare and
   translated search) and Studio (product, order and customer lists), and saves
   the hot SKU unchanged through the product editor. A failed check fails the run.

The product embedding queue is left as the trigger filled it. The embedding
worker builds the semantic index with the platform's configured provider. On a
paid provider that is one embedding call per product row.

## Run it locally

Use a separate database. The tool needs the migration owner URL, a running Core
built from the same commit and a personal operator account
(`veyndo --bootstrap-operator`).

```bash
cargo build --release -p veyndo-dataset
```

```bash
DATASET_ENVIRONMENT=local DATABASE_URL=… CORE_URL=http://127.0.0.1:8831 \
DATASET_OPERATOR_EMAIL=… DATASET_OPERATOR_PASSWORD=… DATASET_CUSTOMER_PASSWORD=… \
DATASET_DB_ROLE=veyndo_runtime \
target/release/veyndo-dataset generate --size M --recreate --merchant-key-file .run/r1-m-merchant-key
```

`veyndo-dataset verify --size M` repeats the checks, samples and sizes on a shop
the tool already loaded, without reloading it. `--recreate` drops the previous
dataset shop first. `veyndo-dataset purge
--shop r1-m` only drops it. Both refuse any shop whose id does not start with
`r1-` or whose name is not the dataset marker. They delete only rows whose
`tenant` is that shop, in foreign-key order and in batches of 5,000. The
operator audit entries stay. `DATASET_ENVIRONMENT` must be `local` or `staging`.

The tool writes `target/datasets/<size>/manifest.json` (counts, sample ids,
timings, table and index sizes, check results) and `load-dataset.json`, the
`veyndo-load-dataset/1` manifest of the load harness. `veyndo-dataset manifest
--size XL` prints the harness manifest without a database. The committed copies
are in `fixtures/load/datasets/`. `--merchant-key-file` creates a seven-day
integration key for the harness (`catalog.read`, `catalog.write`, `orders.read`,
`customers.pii`, `apps.manage`) and writes it with mode 0600.

## Seed staging

The staging template defines the manual job `staging-dataset`. It builds
`deploy/Dockerfile.dataset` from `main` and uses the owner URL from
`staging-owner` and `DATASET_CUSTOMER_PASSWORD` from the restricted group
`staging-dataset`. It reaches Core at `http://staging-core:8787`. Per run, set
`DATASET_OPERATOR_EMAIL` and `DATASET_OPERATOR_PASSWORD` for a staging operator.
Never put them in the template. The default command seeds M:

```text
generate --size M --recreate --workers 4 --out /tmp/datasets
```

The manifest JSON is the job's last log line. Running the job again drops and
rebuilds only `r1-m` (or `r1-l`, `r1-xl` with `--size`).

## Measured generation

Measured on 30 November 2026 on a MacBook (32 cores, NVMe) with PostgreSQL 17 in
Docker (`shared_buffers=2GB`), release build of the tool, 12 loader connections,
`DATASET_DB_ROLE=veyndo_runtime` and a debug Core on the same machine. Each run
started from an empty shop and finished with every check passing.

| Phase | M seconds | L seconds | L rows per second |
| --- | ---: | ---: | ---: |
| Products (parents) | 33 | 182 | 1,374 |
| Variants | 143 | 686 | 1,458 |
| Translations | 4 | 24 | 35,854 |
| Product categories | 3 | 14 | 22,003 |
| Customers and addresses | 6 | 26 | 42,789 |
| Orders and their carts | 77 | 435 | 9,197 |
| B2B onboarding, ANALYZE, shop setup | 15 | 27 | |
| **Total** | **282** | **1,394** | |

In this run the product and variant phases used one connection: every product insert enqueued
an embedding job, and the queue's row trigger updated the shop's single `knowledge_index_status`
row, so all catalogue writes of one shop serialized on that row (12 loaders: 626 variant rows per
second, one loader: 1,399). The current schema (`intelligence/0007`) counts statements in an
append-only delta table and the phases run in parallel; see
[history and storage with compact rows](#history-and-storage-with-compact-rows).

Database growth, from `pg_database_size` before VACUUM (L is the difference
between the database with M and L and the database with M):

| Table | M table / indexes | L table / indexes |
| --- | ---: | ---: |
| `entity_history` | 3.0 / 0.5 GB | 11.9 / 1.0 GB |
| `carts` | 1.9 / 0.2 GB | 7.5 / 0.8 GB |
| `orders` | 1.8 / 0.4 GB | 7.2 / 1.5 GB |
| `knowledge_product_lexemes` | 0.3 / 0.5 GB | 1.6 / 2.4 GB |
| `products` | 0.3 / 0.2 GB | 1.2 / 0.6 GB |
| customers, addresses, translations, categories, queue | 0.3 / 0.4 GB | 1.1 / 1.1 GB |
| **Database** | **9.7 GB** | **37.5 GB** |

Order history dominated this run: each order was stored three times, in `orders`, in its
completed cart and in the history row of its insert. Compact history rows and compacted carts
[need far less](#history-and-storage-with-compact-rows). Dropping a shop runs the
delete triggers too. A partial M shop (1.5 million entities, 5.9 million
lexemes) took 8.5 minutes to purge.

## Sizing for XL

XL has 4.8 times L's catalogue rows, 4 times its customers and 5 times its
orders. Scaling the L tables accordingly gives about **180 GB** before VACUUM.
The load would need about 70 minutes for the catalogue alone at the measured
single-connection rate and about 36 minutes for the orders: close to two hours
on this machine. A staging database needs at least 250 GB of storage for XL
with headroom, and enough memory that the hot indexes fit
(`products`, `product_categories`, order indexes: several GB). Dropping and
reloading XL also has to delete about 140 million lexeme rows. Restoring a
database snapshot of the seeded shop is faster than a purge for repeated XL runs.

The current staging template gives `staging-postgres` 6 GB of storage on
`nf-compute-50`. That is too small even for M. Seeding staging needs a larger
addon first: about 15 GB for M, 50 GB for L and 250 GB for XL.

<a id="history-and-storage-after-r3"></a>

## History and storage with compact rows

Measured on 30 November 2026 on the same MacBook with a release Core and release tools, but a
smaller PostgreSQL 17 container (`shared_buffers=512MB`, the Docker VM's 7.6 GB were shared with
other benchmark databases), 6 loader connections. Before: the database above with the old triggers.

| | Before (old code) | After |
| --- | ---: | ---: |
| Product phase, 250,000 parents | serial, ≈1,400 rows/s | 5,988 rows/s (6 loaders; 8,548 with 8) |
| Variant phase, 1,000,000 rows | serial | 4,213 rows/s (6 loaders) |
| `entity_history` per row (table, TOAST, indexes) | 7,863 B (41.6 GB / 5.28 M rows) | 489 B (2.08 GB / 4.26 M rows) |
| History row of an update (5,000 price changes) | two full snapshots, ≈2 × 2,057 B compressed | 248 B (patch 148 B) |
| Completed cart, live tuple (compressed) | 3,352 B incl. the order copy | 1,260 B after compaction (worker: ≈740 carts/s) |
| `knowledge_index_status.pending_jobs` vs jobs after the load | drifted below the job count | equal (1,250,001) |

The import of 1,000,000 catalogue rows (250,000 products with three variants each, five content
languages, exact prices, stock, one category) through the staged import API
([catalogue imports](catalog-imports.md)) into a second shop of the same database while L was
loaded:

| Phase | Duration | Rows/s |
| --- | ---: | ---: |
| Upload, 1,000 rows per request, 4 clients | 55 s | 18,276 |
| Validation, 1,000 rows per step | 416 s | 2,402 |
| Publication, 500 rows per transaction | 1,229 s | 814 |
| **Total** | **1,700 s (28.3 min)** | **588** |

All 1,000,000 rows were published, the staging table was empty afterwards, the history holds one
211-byte row per product with the import as `batch_id`, the embedding queue holds exactly one job
per product and the status counter matches it, and 22 progress events were published.

Read latencies of the `normal` load profile at scale 0.2 (62 requests/s, 3 minutes) on `r1-l`, p95 in
ms; absolute values are above the SLOs on this constrained local database, the comparison is the
point:

| Endpoint | No import | During validation | During publication |
| --- | ---: | ---: | ---: |
| Product list | 36 | 41 | 45 |
| Category page | 41 | 53 | 58 |
| Product detail | 60 | 70 | 73 |
| Navigation subtree | 32 | 40 | 43 |
| Search | 896 | 914 | 804 |
| Cart add | 192 | 207 | 215 |
| Order placement | 127 | 138 | 146 |

No request failed in any run. p99 rose more during publication (product list 76 → 257 ms). Search
is slow without an import as well (the storefront listing projection is separate work).

