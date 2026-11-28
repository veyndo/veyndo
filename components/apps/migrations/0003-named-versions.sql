-- Named record versions (expand). A merchant can name a stored version of an app record (for example
-- a shop page) to find, restore or compare it later. A named version is a copy, so the bounded
-- recent history (app_record_versions keeps the newest 20) can never prune it. The previous release
-- never reads this table; the writer enforces 1–80 characters and at most 50 names per record.
CREATE TABLE public.app_record_named_versions (
    tenant text NOT NULL,
    app text NOT NULL,
    entity text NOT NULL,
    record_id text NOT NULL,
    revision bigint NOT NULL,
    label text NOT NULL,
    fields jsonb NOT NULL,
    read_scopes jsonb NOT NULL,
    actor text,
    source text NOT NULL,
    created_at timestamp with time zone NOT NULL,
    named_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT app_record_named_versions_pkey PRIMARY KEY (tenant, app, entity, record_id, revision),
    CONSTRAINT app_record_named_versions_label_check CHECK (char_length(label) BETWEEN 1 AND 80),
    CONSTRAINT app_record_named_versions_tenant_app_fkey FOREIGN KEY (tenant, app) REFERENCES public.app_packages(tenant, id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.app_record_named_versions FORCE ROW LEVEL SECURITY;
ALTER TABLE public.app_record_named_versions ENABLE ROW LEVEL SECURITY;
CREATE POLICY app_record_named_version_scope ON public.app_record_named_versions USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));
CREATE POLICY authenticated_scope ON public.app_record_named_versions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
