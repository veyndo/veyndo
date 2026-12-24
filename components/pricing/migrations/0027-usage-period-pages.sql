-- veyndo:no-transaction
-- Index behind the paged list of metered periods (expand): it holds the periods of a shop newest first, so the list steps
-- from one period and subscription to the next without reading every measurement. Built CONCURRENTLY so readings keep
-- being recorded; an INVALID leftover of an interrupted build is dropped first. Contract: none.
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'usage_measurements_period_page' AND NOT i.indisvalid) THEN DROP INDEX public.usage_measurements_period_page; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS usage_measurements_period_page ON public.usage_measurements USING btree (tenant, period_key DESC, subscription_id DESC);
