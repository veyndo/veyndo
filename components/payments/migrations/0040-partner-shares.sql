-- veyndo:no-transaction
-- The splits one partner has a share in, for the partner's own view of what the shop pays them (expand).
-- Built CONCURRENTLY in its own step so orders keep being divided while it builds; an INVALID leftover of an interrupted
-- build is dropped first. Compatibility: the previous release never reads it.
DO $$ BEGIN IF EXISTS (SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid WHERE c.relname = 'order_settlement_splits_party' AND NOT i.indisvalid) THEN DROP INDEX public.order_settlement_splits_party; END IF; END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_settlement_splits_party ON public.order_settlement_splits USING gin (shares jsonb_path_ops);
