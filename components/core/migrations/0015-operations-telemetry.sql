-- Operations telemetry and expiring operator overrides (expand, R8a operator console).
--
-- * `channel_metrics_hourly`: the same per-shop, per-channel HTTP counters as `channel_metrics`,
--   bucketed by UTC hour, so the operator console and Studio can show the traffic, error rate and
--   mean latency of the last hour, day or month instead of lifetime totals. The flush that adds to
--   `channel_metrics` adds the same interval to its hour in the same statement. Rows older than
--   35 days are deleted by the hourly capacity sample.
-- * `platform_capacity_samples`: one row per UTC hour with the database size and the live process
--   and HTTP replica leases, written by the first HTTP replica that notices a new hour. Database
--   growth is the difference between samples; nothing is extrapolated.
-- * `tenant_rate_limits.overrides_expire_at`: an operator override (for example an incident
--   throttle) stops applying at this time; the plan stays. Null keeps the override until changed.
-- * `tenant_resource_limits.import_rows`: the most rows one catalogue import of the shop may hold;
--   null uses the platform default. The server validates the range on write.
-- Compatibility: new tables and nullable columns only; the previous release neither reads nor
-- writes them and keeps serving. Contract: none.
CREATE TABLE IF NOT EXISTS public.channel_metrics_hourly (
    tenant text NOT NULL,
    channel text NOT NULL,
    hour timestamp with time zone NOT NULL,
    calls bigint DEFAULT 0 NOT NULL,
    failures bigint DEFAULT 0 NOT NULL,
    timed_calls bigint DEFAULT 0 NOT NULL,
    total_ms bigint DEFAULT 0 NOT NULL,
    max_ms bigint DEFAULT 0 NOT NULL,
    response_counts jsonb DEFAULT '{}'::jsonb NOT NULL,
    CONSTRAINT channel_metrics_hourly_pkey PRIMARY KEY (tenant, channel, hour)
);

CREATE INDEX IF NOT EXISTS channel_metrics_hourly_time ON public.channel_metrics_hourly USING btree (hour);

ALTER TABLE ONLY public.channel_metrics_hourly FORCE ROW LEVEL SECURITY;

ALTER TABLE public.channel_metrics_hourly ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.channel_metrics_hourly;

CREATE POLICY authenticated_scope ON public.channel_metrics_hourly AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.channel_metrics_hourly;

CREATE POLICY core_tenant_scope ON public.channel_metrics_hourly USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE IF NOT EXISTS public.platform_capacity_samples (
    tenant text DEFAULT '__runtime'::text NOT NULL,
    hour timestamp with time zone NOT NULL,
    database_bytes bigint NOT NULL,
    processes integer DEFAULT 0 NOT NULL,
    process_slots integer DEFAULT 0 NOT NULL,
    http_replicas integer DEFAULT 0 NOT NULL,
    CONSTRAINT platform_capacity_samples_pkey PRIMARY KEY (tenant, hour)
);

ALTER TABLE ONLY public.platform_capacity_samples FORCE ROW LEVEL SECURITY;

ALTER TABLE public.platform_capacity_samples ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.platform_capacity_samples;

CREATE POLICY authenticated_scope ON public.platform_capacity_samples AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.platform_capacity_samples;

CREATE POLICY core_tenant_scope ON public.platform_capacity_samples USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));

ALTER TABLE public.tenant_rate_limits ADD COLUMN IF NOT EXISTS overrides_expire_at timestamp with time zone;

ALTER TABLE public.tenant_resource_limits ADD COLUMN IF NOT EXISTS import_rows bigint;
