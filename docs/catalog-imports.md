# Staged catalogue imports

A catalogue import creates many products with their variants, exact prices, translations,
categories, channels and stock as one durable job. It is built for hundreds of thousands of rows
per shop without blocking other shops or the shop's own reads.

## Flow

| Step | Request | Job state |
| --- | --- | --- |
| Create | `POST /api/merchant/catalog-imports` `{"source":"chairs.csv"}` | `uploading` |
| Upload | `POST /api/merchant/catalog-imports/{id}/rows` `{"offset":0,"rows":[…]}`, 1–1,000 rows each | `uploading` |
| Validate | `POST /api/merchant/catalog-imports/{id}/validate` | `validating` → `prepared` |
| Review | `GET /api/merchant/catalog-imports/{id}` and `…/errors?after=` | `prepared` |
| Publish | `POST /api/merchant/catalog-imports/{id}/publish` `{"approve":true}` | `publishing` → `published` |
| Stop | `POST /api/merchant/catalog-imports/{id}/cancel` | `cancelled` |
| A step that cannot succeed | none, the worker ends the job | `failed`, with the reason in `error` |

Reading needs `catalog.read`, every other step `catalog.write`. A row is the document the product
editor creates a product from (`POST /api/merchant/products`): `id`, `translations` per content
language key, `extra`, `catalog` (`productNumber`, `categoryIds`, optional `salesChannelIds`,
`parentId` and `options` for a variant) and `commerce` (price, tax rate, stock, purchase limits,
tiers, media, properties). Uploading the same row number again replaces the row, so a client
retries a chunk safely.

## Import centre

![Import centre with an import that is ready to publish and its three rejected rows with the reasons](assets/screens/import-centre.jpg)

*A checked import before publication: 21 of 24 rows are valid, the three rejected ones are listed with their reason.*

Studio → **Import centre** (`catalog.read`) runs this flow in the browser. A CSV file, a product page
or a description goes through the [assistant's catalogue setup](merchant-catalogue-setup.md) instead.

- **Upload**: a JSON array or NDJSON file of product documents, sent in chunks of 1,000 rows.
  If the upload stops, choosing the same file again resumes after `rows.total`.
- **Progress**: uploaded, valid, rejected and published rows. The list refreshes every two
  seconds while a job is running.
- **Rejected rows**: paged with their messages; **Download error rows (CSV)** saves them. Cells that start with
  `=`, `+`, `-`, `@`, a tab or a carriage return get a leading `'`, so a spreadsheet does not run
  them as formulas.
- **Publish valid rows** and **Cancel import** ask for confirmation. Without `catalog.write` the page is read-only.

Each shop has a row limit, by default 2,000,000. The operator sets it per shop in the console
([shop controls](operations-console.md#shop-controls)). An upload beyond the limit is refused
with 413, and `GET /api/merchant/catalog-imports` reports it as `rowLimit`. Imports and exports
cannot be scheduled. Exporting products, customers and orders is described in [bulk exports](bulk-exports.md).

## Validation and publication

The worker (`translation-worker` lane, or `all`) advances one bounded batch per step and always
picks the job that advanced least recently, so imports of several shops take turns and one large
import never blocks another shop.

- **Validate** (1,000 rows per step): every row passes the product editor's own rules
  (`Edit` validators, price currencies, legal product data, automation metadata, field limits),
  then batch checks against the shop: product ID and number not taken and not repeated by an
  earlier row, variant parent existing or a main product of this import, unique option
  combination, existing categories and cross-selling targets, existing sales channels, stored 3D
  media. The message names the sales channels the shop does not have. Rejected rows
  keep their error messages (`…/errors`).
- **Publish** (500 rows per transaction, main products before variants): the rows are checked
  again under the editor's per-shop product lock and the settings of the shop, also for a sales channel
  that was deleted since the validation, and created set-based by the catalogue owner
  (`veyndo_catalog::store::product_bulk`): one statement each for products, texts, categories and
  channel visibility. The same transaction emits `product.created` per product, records one
  compact history version per product with `batch_id` = the import, and deletes the published
  rows. A crash loses at most the open batch, which the next lease repeats.
- **Failure**: a step that is refused for a reason that stays (400, 403, 404, 413, 422) ends the import at
  once. After any other failure the worker tries the step again after 30 seconds and doubles the pause up to
  an hour; the tenth failure in a row ends the import. Validation and publication count their failures
  separately. A failed import keeps what it already published and
  the reason in `error`, emits `catalog.import.progressed` with the state `failed`, and is counted by the
  shop health of its merchant (`importFailed`). Start a new import for the remaining rows.
- **Progress**: `catalog.import.progressed` when validation finishes and for every further five
  percent of published rows, `catalog.import.completed` at the end.
- **Search and AI**: product inserts queue embedding jobs per statement
  (`cognitive_products_changed`); the embedding worker gives every shop a turn
  (`embedding_turns`), so an imported catalogue is indexed at a fair share afterwards.

Imports only create products. Changing existing products stays with the product editor, which
checks revisions and never writes an untouched stock quantity.

Measured on dataset L locally (release build, constrained database): 1,000,000 rows in 28 minutes, see [benchmark datasets](benchmark-datasets.md#history-and-storage-with-compact-rows).
