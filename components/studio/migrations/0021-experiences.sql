-- Append-only previews, bounded personal approvals and atomic live selections.
-- A deployment consumes exactly one approval and advances the generation once.
-- Tenant and profile scope every link. A rollback is another deployment.
CREATE TABLE IF NOT EXISTS public.experience_revisions (
    tenant text NOT NULL REFERENCES public.tenants(id) ON DELETE CASCADE,
    profile_id text NOT NULL,
    revision text NOT NULL,
    artifact_digest text NOT NULL,
    model_digest text NOT NULL,
    html text NOT NULL CHECK (octet_length(html) BETWEEN 1 AND 1048576),
    metadata jsonb NOT NULL,
    author text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, revision),
    UNIQUE (tenant, profile_id, revision)
);

CREATE TABLE IF NOT EXISTS public.experience_approvals (
    tenant text NOT NULL,
    profile_id text NOT NULL,
    revision text NOT NULL,
    id text NOT NULL,
    actor text NOT NULL,
    environment text NOT NULL,
    diff_digest text NOT NULL,
    generation bigint NOT NULL CHECK (generation > 0),
    rollback boolean NOT NULL,
    expires_at timestamptz NOT NULL DEFAULT (statement_timestamp() + interval '10 minutes'),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, profile_id, environment, generation, revision, id),
    FOREIGN KEY (tenant, profile_id, revision) REFERENCES public.experience_revisions(tenant, profile_id, revision) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS public.experience_deployments (
    tenant text NOT NULL,
    profile_id text NOT NULL,
    environment text NOT NULL,
    generation bigint NOT NULL,
    revision text NOT NULL,
    approval_id text NOT NULL,
    deployed_at timestamptz NOT NULL DEFAULT statement_timestamp(),
    PRIMARY KEY (tenant, profile_id, environment, generation),
    FOREIGN KEY (tenant, profile_id, environment, generation, revision, approval_id)
        REFERENCES public.experience_approvals(tenant, profile_id, environment, generation, revision, id) ON DELETE CASCADE
);

ALTER TABLE ONLY public.experience_revisions FORCE ROW LEVEL SECURITY;

ALTER TABLE public.experience_revisions ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.experience_revisions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.experience_revisions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.experience_approvals FORCE ROW LEVEL SECURITY;

ALTER TABLE public.experience_approvals ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.experience_approvals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.experience_approvals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.experience_deployments FORCE ROW LEVEL SECURITY;

ALTER TABLE public.experience_deployments ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.experience_deployments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.experience_deployments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
