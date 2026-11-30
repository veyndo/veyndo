-- Per-shop request rate plans and operator overrides (expand, R3 capacity).
--
-- * One row per shop that has a non-default plan or an operator override; a shop without a
--   row uses the `standard` plan. The plan names a fleet-wide token-bucket default per API
--   surface (Store API, Admin API, MCP) in `veyndo_core::rate_limit`; `overrides` replaces
--   single values of it: `{"store": {"rate": 300, "burst": 600, "clientRate": 30,
--   "clientBurst": 90}}`. The server validates the document on write and ignores a stored
--   value it cannot read.
-- * `revision` serializes operator edits (optimistic concurrency, audited in platform_audit).
-- * A new table only: the previous release never reads it, so both serve together.
-- * Contract: none needed.
CREATE TABLE IF NOT EXISTS public.tenant_rate_limits (
    tenant text NOT NULL,
    plan text DEFAULT 'standard'::text NOT NULL,
    overrides jsonb DEFAULT '{}'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT tenant_rate_limits_pkey PRIMARY KEY (tenant),
    CONSTRAINT tenant_rate_limits_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id),
    CONSTRAINT tenant_rate_limits_plan_check CHECK ((plan = ANY (ARRAY['starter'::text, 'standard'::text, 'growth'::text, 'enterprise'::text]))),
    CONSTRAINT tenant_rate_limits_overrides_check CHECK ((jsonb_typeof(overrides) = 'object'::text)),
    CONSTRAINT tenant_rate_limits_revision_check CHECK ((revision > 0))
);

ALTER TABLE ONLY public.tenant_rate_limits FORCE ROW LEVEL SECURITY;

ALTER TABLE public.tenant_rate_limits ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.tenant_rate_limits;

CREATE POLICY authenticated_scope ON public.tenant_rate_limits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.tenant_rate_limits;

CREATE POLICY core_tenant_scope ON public.tenant_rate_limits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK ((current_setting('rac.system'::text, true) = 'on'::text));
