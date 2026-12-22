-- Payment effects whose result nobody heard are followed up (expand): since when a job is unclear, how often the
-- provider was asked about it, whether it had answered with a refusal, and since when a person has to decide.
-- Compatibility: the previous release leaves `uncertain` jobs alone and reads none of these columns. Its uncertain
-- captures, authorizations, voids and refunds are asked about by this release, counted from the first question.
ALTER TABLE public.payment_jobs ADD COLUMN IF NOT EXISTS unclear_since timestamp with time zone;
ALTER TABLE public.payment_jobs ADD COLUMN IF NOT EXISTS checks integer DEFAULT 0 NOT NULL;
ALTER TABLE public.payment_jobs ADD COLUMN IF NOT EXISTS refused boolean DEFAULT false NOT NULL;
ALTER TABLE public.payment_jobs ADD COLUMN IF NOT EXISTS review_since timestamp with time zone;

CREATE INDEX IF NOT EXISTS payment_jobs_unclear ON public.payment_jobs USING btree (tenant, available_at) WHERE (state = 'uncertain'::text);
