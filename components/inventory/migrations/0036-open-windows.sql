-- veyndo:no-transaction
-- The booked windows of one resource that end after a moment (expand): whether a rental is needed again and what is taken
-- in a window read only bookings that still matter, however long the history of the resource is. Built CONCURRENTLY so
-- bookings keep being written; an INVALID leftover of an interrupted build is dropped first. The previous release does
-- not depend on it. Contract: none.
DO $$ DECLARE broken text; BEGIN
  FOR broken IN SELECT c.relname FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
    WHERE NOT i.indisvalid AND c.relname = 'capacity_allocations_open'
  LOOP EXECUTE format('DROP INDEX public.%I', broken); END LOOP;
END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS capacity_allocations_open ON public.capacity_allocations USING btree (tenant, resource_key, ends_at, starts_at) INCLUDE (id, quantity, order_id, expires_at) WHERE (state <> 'released'::text);
