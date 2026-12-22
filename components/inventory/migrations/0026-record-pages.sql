-- veyndo:no-transaction
-- Indexes behind the paged list of booked windows (expand): one shop newest first, and the windows of one order. Built
-- CONCURRENTLY one per step so bookings keep being written; an INVALID leftover of an interrupted build is dropped
-- first. The previous release does not read them. Contract: none.
DO $$ DECLARE broken text; BEGIN
  FOR broken IN SELECT c.relname FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
    WHERE NOT i.indisvalid AND c.relname IN ('capacity_allocations_page', 'capacity_allocations_order')
  LOOP EXECUTE format('DROP INDEX public.%I', broken); END LOOP;
END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_page ON public.capacity_allocations USING btree (tenant, created_at DESC, id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_order ON public.capacity_allocations USING btree (tenant, order_id) WHERE order_id IS NOT NULL;
