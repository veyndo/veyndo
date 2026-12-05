-- veyndo:no-transaction
-- Custom field values on customers (expand, R5 extensibility). `custom` holds
-- `{"type": <custom type id>, "fields": {...}, "revision": n}`, validated against the type
-- (core/0013) before every write; NULL means none. Writing it leaves the customer `revision`
-- unchanged. The GIN index answers exact filters of indexed fields. Contract: none.
ALTER TABLE public.customers ADD COLUMN IF NOT EXISTS custom jsonb;
-- veyndo:step
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'customers_custom' AND NOT i.indisvalid) THEN DROP INDEX public.customers_custom; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS customers_custom ON public.customers USING gin (custom jsonb_path_ops) WHERE (custom IS NOT NULL);
