# Benchmark datasets: M, L and XL shops through the real schema

`veyndo-dataset` (source in `tools/dataset`) creates one disposable shop and
loads a deterministic synthetic dataset into it. The R1 load harness and the
hot-path work use these shops. The tool is a development and operator tool.
It is built into its own image (`deploy/Dockerfile.dataset`) and never into
the commerce server image.

| Size | Products | Variants | Categories | Content languages | Customers | Orders (2 years) | B2B companies |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| M | 50,000 | 200,000 | 2,000 | 4 | 100,000 | 500,000 | 200 |
| L | 250,000 | 1,000,000 | 10,000 | 5 | 500,000 | 2,000,000 | 500 |
| XL | 1,000,000 | 5,000,000 | 50,000 | 5 | 2,000,000 | 10,000,000 | 1,000 |

`S` (500 products) exists to test the tool itself.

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
   reads through the storefront (category, common, rare and translated search)
   and Studio (product, order and customer lists). A failed check fails the run.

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

`--recreate` drops the previous dataset shop first. `veyndo-dataset purge
--shop r1-m` only drops it. Both refuse any shop whose id does not start with
`r1-` or whose name is not the dataset marker. They delete only rows whose
`tenant` is that shop, in foreign-key order and in batches of 5,000. The
operator audit entries stay. `DATASET_ENVIRONMENT` must be `local` or `staging`.

The tool writes `target/datasets/<size>/manifest.json` (counts, sample ids,
timings, table and index sizes, check results) and `load-dataset.json`, the
`veyndo-load-dataset/1` manifest of the load harness. `veyndo-dataset manifest
--size XL` prints the harness manifest without a database. The committed copies
are in `fixtures/load/datasets/`. `--merchant-key-file` creates a scoped
seven-day integration key for the harness and writes it with mode 0600.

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

MEASUREMENTS
