-- Development attempts that ended without a build (expand, V5 INT2).
--
-- * One row per attempt: which app it was for when the request named one, the problem that ended it
--   and what it cost. The brief is not kept; `brief_digest` only recognizes the same brief again.
-- * `run_id` names the agent run the attempt belonged to; an attempt from App Studio has none.
-- * `detail` is the scrubbed problem text of the server, never model output or merchant text.
-- * A shop keeps its latest attempts only; the writer removes older ones.
-- Compatibility: the previous release neither reads nor writes the table. Contract: none.
CREATE TABLE IF NOT EXISTS public.failed_builds (
    tenant text NOT NULL,
    id text NOT NULL,
    run_id text,
    app text,
    brief_digest text NOT NULL,
    status integer NOT NULL,
    kind text NOT NULL,
    pointer text,
    detail text,
    cost jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT failed_builds_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT failed_builds_app_check CHECK ((app ~ '^[a-z][a-z0-9_]{0,31}$'::text)),
    CONSTRAINT failed_builds_cost_check CHECK ((jsonb_typeof(cost) = 'object'::text)),
    CONSTRAINT failed_builds_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS failed_builds_recent ON public.failed_builds USING btree (tenant, created_at DESC);

ALTER TABLE ONLY public.failed_builds FORCE ROW LEVEL SECURITY;

ALTER TABLE public.failed_builds ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.failed_builds;

CREATE POLICY authenticated_scope ON public.failed_builds AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.failed_builds;

CREATE POLICY core_tenant_scope ON public.failed_builds USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
