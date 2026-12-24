-- veyndo:no-transaction
-- Economic time of measured and billed usage (expand). Defaults follow `public.economic_now()` of core 0039; a live shop keeps the
-- system clock, and the previous release writes the same moments as before. One table per step.
ALTER TABLE public.usage_measurements ALTER COLUMN recorded_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.usage_period_ratings ALTER COLUMN rated_at SET DEFAULT public.economic_now();
