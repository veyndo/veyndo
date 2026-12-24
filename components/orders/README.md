# Orders component

Order state, fulfilment, receipts, documents, company master data, merchant
order work and the records of business models (`veyndo-orders`): the published
definitions, their agreements, access rights and rentals
([`commerce_models.rs`](src/store/commerce_models.rs)) and the paged lists over them
([`record_lists.rs`](src/store/record_lists.rs)). The agreement itself, its obligations and
its ledger belong to the kernel; orders reaches them through the `OrderKernel` port.

Order transitions, splits, carrier documents and
receipts change the order document with typed patches
(`domain::order_patches` and per-file `#[derive(Serialize)]` structs merged through
`veyndo_core::document::merge`). `store::placement` holds the order rows the
checkout purchase transaction places and replays on its connection. Orders owns
`company_logos` and `company_overrides` with `receipt_settings`: it is the only
component with SQL on them.

## Remaining foreign tables

All of them are read only. `components.json` states the statement of each. Carts are reached
through the `OrderCarts` port, because checkout builds on orders.

| Table | Why it stays |
| --- | --- |
| `kernel_agreements`, `kernel_agreement_names`, `kernel_obligations`, `kernel_quotes`, `capacity_allocations` | The record lists filter and page by the model of an agreement, its open steps, the currency of a deposit and the end of a booked window in one statement. |
| `kernel_billing_schedule`, `kernel_state_events`, `kernel_meter_readings` | How far a shop is behind with billing, and what an agreement has not billed yet, for rules and flows. |
| `order_downloads`, `product_assets` | The download list and file reads join the grant and asset with the order in one statement. |
| `sales_channels` | Existence checks of company data (`company.rs`, `company_logos.rs`); orders does not depend on marketing and these handlers have no port. |

## Open JSON

| Place | Reason |
| --- | --- |
| The order document (`orders.data`) | The order contract carries the frozen quote, legal snapshot, deliveries and app fields; transitions patch only the fields they own. |
| Deliveries (`deliveries[i]`), split parcels | Shipping-owned allocation documents (`veyndo_orders::ports::ParcelAllocation`). |
| Company master data (`company_model::resolve`, `public`) | Field lists are data-driven (`LOCALIZED`, the public key list); localized fields are maps per locale. |
| Receipt snapshots (`order_receipts.snapshot`) | Immutable fiscal documents; `paymentInstructions` and `delivery` are copied in as received. |
| Activity `data` and the workflow projection | Audit entries and lifecycle projections whose shape belongs to each change kind. |
