-- Metered usage measurements and tariffed period ratings (C04, C05).
-- Compatibility: new tables only; the previous release neither reads nor writes them.
CREATE TABLE public.usage_measurements (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    external_event_id text NOT NULL,
    source text NOT NULL,
    meter_unit text NOT NULL,
    quantity bigint NOT NULL,
    period_key text NOT NULL,
    recorded_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT usage_measurements_quantity_check CHECK ((quantity >= 0))
);

ALTER TABLE ONLY public.usage_measurements ADD CONSTRAINT usage_measurements_pkey PRIMARY KEY (tenant, subscription_id, external_event_id);

CREATE INDEX usage_measurements_period_idx ON public.usage_measurements USING btree (tenant, subscription_id, period_key);

ALTER TABLE ONLY public.usage_measurements FORCE ROW LEVEL SECURITY;

ALTER TABLE public.usage_measurements ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.usage_measurements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.usage_measurements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.usage_period_ratings (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    period_key text NOT NULL,
    tariff_version text NOT NULL,
    currency text NOT NULL,
    base_minor bigint NOT NULL,
    total_units bigint NOT NULL,
    included_units bigint NOT NULL,
    overage_units bigint NOT NULL,
    overage_minor bigint NOT NULL,
    total_minor bigint NOT NULL,
    rated_at timestamp with time zone DEFAULT now() NOT NULL
);

ALTER TABLE ONLY public.usage_period_ratings ADD CONSTRAINT usage_period_ratings_pkey PRIMARY KEY (tenant, subscription_id, period_key);

ALTER TABLE ONLY public.usage_period_ratings FORCE ROW LEVEL SECURITY;

ALTER TABLE public.usage_period_ratings ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.usage_period_ratings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.usage_period_ratings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
