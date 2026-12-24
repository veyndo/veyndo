# src/operations

Merchant CRM, receipts and company settings. The components `orders`, `customers`, `shop` and `studio` own the data; this folder keeps rights and the server side.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`company_model.rs`](company_model.rs): Company profile admission, sparse channel inheritance and structured-address print projection.
- [`company_public.rs`](company_public.rs): Explicit public legal/brand projection; bank account, domestic tax ID and unlinked uploads remain private.
- [`creation_schema.rs`](creation_schema.rs): Domain-owned MCP schemas for safe CRM creation choices and explicitly reviewed manual orders.
- [`manual_orders.rs`](manual_orders.rs): Manual order route; the studio component owns the draft, review and approved completion through assisted checkout.
- [`mod.rs`](mod.rs): Merchant CRM and fulfillment APIs, shared verbatim with MCP operations capabilities.
- [`order_documents.rs`](order_documents.rs): Immutable private carrier documents belong to the existing order receipt store, never product assets.
- [`receipt_pdf.rs`](receipt_pdf.rs): Minimal paginated PDF serializer with WinAnsi Helvetica; snapshot retains complete Unicode originals.
- [`receipts.rs`](receipts.rs): Idempotent immutable invoices/delivery notes with transactional per-shop number ranges.
- [`redacted_reads.rs`](redacted_reads.rs): Explicit non-PII domain read views for separately scoped app callbacks; never elevate an identity.
- [`routes.rs`](routes.rs): HTTP/MCP rights for merchant CRM, fulfillment and company settings.

Owned by a component:

- [`company_logo.rs`](../../components/orders/src/http/company_logo.rs): Company logo transport: one multipart upload, a merchant preview and the public delivery of linked logos.
- [`workflow.rs`](../../components/studio/src/http/workflow.rs): Revision-bound order workflow configuration used by installed apps and selective sandbox releases.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

Company profiles belong to the orders component: [`company_model.rs`](../../components/orders/src/domain/company_model.rs) (admission and inheritance), [`company.rs`](../../components/orders/src/store/company.rs) (the locked basis and its channel overrides) and [`company_logos.rs`](../../components/orders/src/store/company_logos.rs) (immutable validated bytes). [`company_public.rs`](company_public.rs) is the public projection. Receipts read the same resolved profile. See [company settings](../../docs/company-settings.md).

Customer saves accept configured group IDs under the checkout-settings lock, revoke sessions and expose immutable order identity. Validated customer history restoration preserves current identity/login/purchase metadata. See [entity history](../../docs/entity-history.md).

## Grid reads and model plans

[`list_criteria.rs`](../../components/orders/src/types/list_criteria.rs) owns bounded order and customer filters and allowlisted sort fields;
[`order_list.rs`](../../components/orders/src/store/order_list.rs) binds values and stable tenant-local cursors. The default customer
email path preserves branch limits; additional sorts share the native contact union.
[`grid_criteria.rs`](../../components/studio/src/domain/grid_criteria.rs) owns the fields HTTP, MCP, model plans and saved views may use.
[`grid_plan.rs`](grid_plan.rs) lends the planner a model and returns read-only suggestions, checked against the caller's
rights to the assistant, the records and personal data. A model never supplies SQL.
See [the grid contract](../../docs/agentic-grids.md).
