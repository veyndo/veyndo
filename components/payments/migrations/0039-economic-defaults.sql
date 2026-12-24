-- veyndo:no-transaction
-- Economic time of subscriptions and shares (expand). Defaults follow `public.economic_now()` of core 0039; a live shop keeps the
-- system clock, and the previous release writes the same moments as before. One table per step.
ALTER TABLE public.payment_subscriptions ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.payment_subscription_cycles ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.order_settlement_splits ALTER COLUMN created_at SET DEFAULT public.economic_now();
