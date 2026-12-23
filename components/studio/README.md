# Studio component

Merchant workspace services: product, order and customer editors, grid plans,
reviewed work and proposals, imports and migration, history and restoration,
reports, bulk exports, the translation worker, saved views ([`saved_views.rs`](src/store/saved_views.rs)),
private sandbox shops (clone, diff, release) and the manifest of every release
([`manifest.rs`](src/service/staging/manifest.rs)).
Module ownership is listed in [the source map](../../docs/source-map.md); the
component boundary and its declared foreign tables are in `components.json`.

## Open JSON

The component reads and writes fields through typed views (`veyndo_core::document::view`),
typed `Serialize` documents or `veyndo_core::document::merge`. These values stay JSON
by contract:

| Place | Reason |
| --- | --- |
| Sandbox snapshots and the baseline (`service/staging.rs`, `service/staging/*`) | A snapshot maps release unit keys (`settings`, `channel:*`, `flow:*`, `appdata:*`, …) to the stored document of that unit's owner. Units are compared, hashed and published whole and looked up by runtime key; `Baseline` types only its `stage`/`live` sides. |
| History versions (`domain/history_access.rs`, `domain/product_restore.rs`) | A recorded version is the snapshot of an arbitrary entity at that time. Restoration reads the product fields it restores through typed views and writes the editor document through `merge`. |
| Operation input schemas (`domain/history_access.rs`, `service/imports.rs`, `domain/grid_criteria.rs`) | JSON Schema documents handed to the model contract and MCP; grid filters are built from a typed field list. |
| Import source records (`service/imports/*`) | `SourceRecord.data` is the foreign shop's record before mapping; mappers read it through typed views. |
| Editor and import documents passed to native owners (`http/product_editor.rs`, `service/imports/products.rs`) | The product owner (catalog) admits the document; Studio only adds the fields it owns. |

## Proposals and later edits

A proposal keeps the version of every document it changes (`AppChange.base`,
`Step.base`, never sent to clients). `service/proposal_merge.rs` merges an app record or
page and `service/work_plan.rs` the definitions of a work plan with the version saved
now; `POST /api/agent/tasks/{id}/merge` shows the result without writing, `/apply` writes
it. Open places are answered with `merge_conflict` and the documents; only a person may
decide them (`domain/decisions.rs`). A changed document without a starting version is
refused.

The starting version is the earliest one the assistant was shown: its planning context
or its own reads (`domain/read_versions.rs`), whatever revision the proposal names. An
existing record or definition it never read is refused. Parts that do not work together
after the merge are asked about as one larger place, at last as the whole document.
