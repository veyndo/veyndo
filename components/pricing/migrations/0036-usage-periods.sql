-- One row per metered period of a subscription (expand): the list of periods and its number of matches read this table
-- instead of walking every reading.
--
-- * A period exists from its first reading or, without one, from its bill. `rated` tells that it is billed; a bill is
--   never taken back.
-- * Triggers keep the rows, so readings and bills the previous release writes count as well. The backfill runs in this
--   transaction behind the locks CREATE TRIGGER takes.
-- * The previous release never reads the table. Contract: none needed.
CREATE TABLE IF NOT EXISTS public.usage_periods (
    tenant text NOT NULL,
    period_key text NOT NULL,
    subscription_id text NOT NULL,
    rated boolean DEFAULT false NOT NULL,
    CONSTRAINT usage_periods_pkey PRIMARY KEY (tenant, period_key, subscription_id)
);

CREATE INDEX IF NOT EXISTS usage_periods_subscription ON public.usage_periods USING btree (tenant, subscription_id, period_key);

ALTER TABLE ONLY public.usage_periods FORCE ROW LEVEL SECURITY;
ALTER TABLE public.usage_periods ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.usage_periods AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.usage_periods USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- It writes with the rights of its owner: the release that still serves during the migrations has none on this table yet.
CREATE OR REPLACE FUNCTION public.pricing_keep_usage_period() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 IF TG_TABLE_NAME = 'usage_period_ratings' THEN
  INSERT INTO public.usage_periods(tenant, period_key, subscription_id, rated)
  VALUES (NEW.tenant, NEW.period_key, NEW.subscription_id, true)
  ON CONFLICT (tenant, period_key, subscription_id) DO UPDATE SET rated = true;
 ELSE
  INSERT INTO public.usage_periods(tenant, period_key, subscription_id)
  VALUES (NEW.tenant, NEW.period_key, NEW.subscription_id) ON CONFLICT DO NOTHING;
 END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS usage_measurements_period ON public.usage_measurements;
CREATE TRIGGER usage_measurements_period AFTER INSERT ON public.usage_measurements FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();
DROP TRIGGER IF EXISTS usage_period_ratings_period ON public.usage_period_ratings;
CREATE TRIGGER usage_period_ratings_period AFTER INSERT ON public.usage_period_ratings FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();

INSERT INTO public.usage_periods(tenant, period_key, subscription_id, rated)
SELECT tenant, period_key, subscription_id, bool_or(rated) FROM (
 SELECT DISTINCT tenant, period_key, subscription_id, false AS rated FROM public.usage_measurements
 UNION ALL SELECT tenant, period_key, subscription_id, true FROM public.usage_period_ratings
) p GROUP BY tenant, period_key, subscription_id
ON CONFLICT DO NOTHING;
