-- veyndo:no-transaction
-- Economic time of orders and what they granted (expand). Defaults follow `public.economic_now()` of core 0039; a live shop keeps the
-- system clock, and the previous release writes the same moments as before. One table per step.
ALTER TABLE public.orders ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.order_receipts ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.order_entitlements ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.order_rentals ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.business_model_agreements ALTER COLUMN created_at SET DEFAULT public.economic_now();
