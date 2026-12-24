-- veyndo:no-transaction
-- One row per metered period of a subscription (expand): the list of periods and its number of matches read this table
-- instead of walking every reading.
--
-- * A period exists from its first reading or, without one, from its bill. `rated` tells that it is billed; a bill is
--   never taken back.
-- * Triggers keep the rows, so readings and bills the previous release writes count as well. The backfill follows, one
--   shop per transaction.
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
DROP POLICY IF EXISTS authenticated_scope ON public.usage_periods;
CREATE POLICY authenticated_scope ON public.usage_periods AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.usage_periods;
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
-- veyndo:step
DROP TRIGGER IF EXISTS usage_measurements_period ON public.usage_measurements;
CREATE TRIGGER usage_measurements_period AFTER INSERT ON public.usage_measurements FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();
-- veyndo:step
DROP TRIGGER IF EXISTS usage_period_ratings_period ON public.usage_period_ratings;
CREATE TRIGGER usage_period_ratings_period AFTER INSERT ON public.usage_period_ratings FOR EACH ROW EXECUTE FUNCTION public.pricing_keep_usage_period();
-- veyndo:step
DO $$
DECLARE
    shop text := '';
BEGIN
    LOOP
        SELECT min(tenant) INTO shop FROM (
            SELECT min(m.tenant) AS tenant FROM public.usage_measurements m WHERE m.tenant > shop
            UNION ALL SELECT min(r.tenant) FROM public.usage_period_ratings r WHERE r.tenant > shop) following;
        EXIT WHEN shop IS NULL;
        INSERT INTO public.usage_periods AS u(tenant, period_key, subscription_id, rated)
        SELECT shop, p.period_key, p.subscription_id, bool_or(p.rated) FROM (
            SELECT DISTINCT m.period_key, m.subscription_id, false AS rated FROM public.usage_measurements m WHERE m.tenant = shop
            UNION ALL SELECT r.period_key, r.subscription_id, true FROM public.usage_period_ratings r WHERE r.tenant = shop
        ) p GROUP BY p.period_key, p.subscription_id
        ON CONFLICT (tenant, period_key, subscription_id) DO UPDATE SET rated = true WHERE EXCLUDED.rated AND NOT u.rated;
        COMMIT;
    END LOOP;
END
$$;
