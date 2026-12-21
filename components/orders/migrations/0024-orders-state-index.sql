-- veyndo:no-transaction
-- Order state filter index (expand, query-plan guard). Studio's order list filters on
-- `o.data->>'state'` ordered by `(created_at DESC, id DESC)`; after removing the cart join,
-- PostgreSQL chose a sequential scan of `orders` (`studio.orders.state:86fbb36eb0d8d5ce`).
-- Built CONCURRENTLY in its own step so checkout keeps writing orders while it builds;
-- drops an INVALID leftover of an interrupted build first. Contract: none.
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'order_state_page' AND NOT i.indisvalid) THEN DROP INDEX public.order_state_page; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_state_page ON public.orders USING btree (tenant, ((data ->> 'state'::text)), created_at DESC, id DESC);
