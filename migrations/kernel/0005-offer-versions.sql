-- Standalone kernel migration 0005: an offer has versions and one of them is on sale.
-- Same objects as components/core/migrations/0030-offer-versions.sql; the server also starts on a database that has them.
ALTER TABLE public.kernel_offers DROP CONSTRAINT IF EXISTS kernel_offers_pkey;
ALTER TABLE public.kernel_offers ADD CONSTRAINT kernel_offers_pkey PRIMARY KEY (tenant, id, offer_version);

CREATE UNIQUE INDEX IF NOT EXISTS kernel_offers_on_sale ON public.kernel_offers USING btree (tenant, id) WHERE active;
