-- veyndo:no-transaction
-- Custom field values on carts and their line items (expand, R5 extensibility). `custom` holds
-- `{"type": <id>, "fields": {...}, "revision": n, "lineItems": {<product id>: {"type", "fields"}}}`,
-- validated against the types (core/0013) before every write; NULL means none. It is kept apart
-- from the cart document so cart revisions, compaction and the buyer's token are unaffected; the
-- order insert copies it to `orders.custom`. Metadata-only column. Contract: none.
ALTER TABLE public.carts ADD COLUMN IF NOT EXISTS custom jsonb;
