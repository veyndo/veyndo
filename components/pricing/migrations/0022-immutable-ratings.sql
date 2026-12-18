-- Capture the exact tariff used to close a period. Legacy rows remain sealed with unknown terms.
ALTER TABLE public.usage_period_ratings ADD COLUMN pricing_terms jsonb;
