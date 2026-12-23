-- Economic time of company quotes (expand). Defaults follow `public.economic_now()` of core 0039; a live shop keeps the
-- system clock, and the previous release writes the same moments as before.
ALTER TABLE public.b2b_quotes ALTER COLUMN created_at SET DEFAULT public.economic_now();
