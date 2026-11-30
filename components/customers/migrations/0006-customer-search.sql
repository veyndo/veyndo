-- veyndo:no-transaction
-- Customer search index (expand, R1 hot paths). Studio's customer directory searched with `strpos`
-- over every customer of a shop (640 ms on 50,000 customers); the existing
-- `customers_identity_lookup` index covers another expression (names, customer number). The
-- directory now adds an indexable `LIKE` on exactly this expression before the unchanged `strpos`
-- (studio/src/store/customer_directory_default.sql). Built CONCURRENTLY in its own step; a step
-- first drops an INVALID leftover of an interrupted build. Contract: none.
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'customer_directory_text' AND NOT i.indisvalid) THEN DROP INDEX public.customer_directory_text; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS customer_directory_text ON public.customers USING gin (lower(((((email || ' '::text) || COALESCE((profile ->> 'name'::text), ''::text)) || ' '::text) || COALESCE(company, ''::text))) public.gin_trgm_ops);
