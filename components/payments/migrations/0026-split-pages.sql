-- veyndo:no-transaction
-- When a split was recorded, so its list has an order that a payout does not change (expand).
-- Compatibility: the previous release inserts without the column and gets the default. Rows from before are listed at
-- the moment of this step; they keep `updated_at` as they had it.
ALTER TABLE public.order_settlement_splits ADD COLUMN IF NOT EXISTS created_at timestamp with time zone DEFAULT now() NOT NULL;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_settlement_splits_page ON public.order_settlement_splits USING btree (tenant, created_at DESC, order_id DESC);
