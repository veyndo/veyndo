-- veyndo:no-transaction
-- Economic time of held and booked windows (expand). Defaults follow `public.economic_now()` of core 0039; a live shop keeps the
-- system clock, and the previous release writes the same moments as before. One table per step.
ALTER TABLE public.capacity_allocations ALTER COLUMN created_at SET DEFAULT public.economic_now(), ALTER COLUMN expires_at SET DEFAULT (public.economic_now() + '24:00:00'::interval);
