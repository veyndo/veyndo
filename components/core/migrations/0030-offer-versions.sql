-- An offer has versions: a changed price is a new row beside the old one, and quotes and agreements keep theirs.
-- The release before this one names every row by (tenant, id, offer_version) too, so both serve side by side.
ALTER TABLE public.kernel_offers DROP CONSTRAINT IF EXISTS kernel_offers_pkey;
ALTER TABLE public.kernel_offers ADD CONSTRAINT kernel_offers_pkey PRIMARY KEY (tenant, id, offer_version);

-- One version of an offer is on sale at a time.
CREATE UNIQUE INDEX IF NOT EXISTS kernel_offers_on_sale ON public.kernel_offers USING btree (tenant, id) WHERE active;
