-- veyndo:no-transaction
-- Indexes behind the paged lists of rentals, access rights and agreements (expand). Each list reads one shop newest
-- first, alone or by state, order or model. Built CONCURRENTLY one per step so checkout keeps writing; an INVALID
-- leftover of an interrupted build is dropped first. The previous release does not read them. Contract: none.
-- A rental also gets the time it was agreed for (expand): a rented thing without a capacity pool holds no window and
-- still has to come back. The previous release writes neither column; a reader then falls back to the held window.
DO $$ DECLARE broken text; BEGIN
  FOR broken IN SELECT c.relname FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
    WHERE NOT i.indisvalid AND c.relname IN ('order_rentals_page', 'order_rentals_state_page', 'order_rentals_order',
      'order_entitlements_page', 'order_entitlements_state_page', 'order_entitlements_order',
      'business_model_agreements_page', 'business_model_agreements_model_page')
  LOOP EXECUTE format('DROP INDEX public.%I', broken); END LOOP;
END $$;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_rentals_page ON public.order_rentals USING btree (tenant, created_at DESC, id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_rentals_state_page ON public.order_rentals USING btree (tenant, state, created_at DESC, id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_rentals_order ON public.order_rentals USING btree (tenant, order_id);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_entitlements_page ON public.order_entitlements USING btree (tenant, created_at DESC, id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_entitlements_state_page ON public.order_entitlements USING btree (tenant, state, created_at DESC, id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS order_entitlements_order ON public.order_entitlements USING btree (tenant, order_id);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS business_model_agreements_page ON public.business_model_agreements USING btree (tenant, created_at DESC, agreement_id DESC);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS business_model_agreements_model_page ON public.business_model_agreements USING btree (tenant, model_id, created_at DESC, agreement_id DESC);
-- veyndo:step
ALTER TABLE public.order_rentals ADD COLUMN IF NOT EXISTS starts_at bigint, ADD COLUMN IF NOT EXISTS ends_at bigint;
