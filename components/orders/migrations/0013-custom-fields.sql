-- veyndo:no-transaction
-- Custom field values on orders and their line items (expand, R5 extensibility). `custom` holds
-- `{"type": <id>, "fields": {...}, "revision": n, "lineItems": {<product id>: {"type", "fields"}}}`,
-- validated against the types (core/0013) before every write; NULL means none. Placing an order
-- copies the cart's `custom` (checkout/0013) in the inserting statement, so cart fields travel
-- to the order. The order document `data`, its fingerprint and amounts are never touched. The GIN
-- index answers exact filters of indexed fields. Contract: none.
ALTER TABLE public.orders ADD COLUMN IF NOT EXISTS custom jsonb;
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'orders_custom' AND NOT i.indisvalid) THEN DROP INDEX public.orders_custom; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS orders_custom ON public.orders USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);
