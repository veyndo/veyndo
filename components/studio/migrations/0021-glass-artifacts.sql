-- Expand migration 0021 (studio): Durable crash-resumable Glass build runs (PG lease + role separation),
-- signed immutable ExperienceArtifacts (with @veyndo:locked regions & SBOM), and CAS deployment promotion/rollback.
-- Additive tables only; forced tenant RLS and composite tenant foreign keys enforced.
CREATE TABLE IF NOT EXISTS public.glass_build_runs (
    tenant text NOT NULL,
    id text NOT NULL,
    role text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    step_cursor text DEFAULT 'planned'::text NOT NULL,
    lease_owner text,
    lease_until timestamp with time zone,
    model_lock_id text NOT NULL,
    model_lock_digest text NOT NULL,
    project_lock_digest text NOT NULL,
    contract_digest text NOT NULL,
    direction_id text NOT NULL,
    surface text NOT NULL,
    sandbox_driver text DEFAULT 'e2b-compatible'::text NOT NULL,
    checks jsonb DEFAULT '{}'::jsonb NOT NULL,
    candidate_digest text,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT glass_build_runs_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT glass_build_runs_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT glass_build_runs_role_check CHECK ((role = ANY (ARRAY['builder'::text, 'operator'::text]))),
    CONSTRAINT glass_build_runs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'verified'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT glass_build_runs_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

CREATE TABLE IF NOT EXISTS public.glass_experience_artifacts (
    tenant text NOT NULL,
    digest text NOT NULL,
    build_run_id text NOT NULL,
    project_lock_digest text NOT NULL,
    model_lock_digest text NOT NULL,
    contract_digest text NOT NULL,
    sdk_version text NOT NULL,
    surface text NOT NULL,
    direction_id text NOT NULL,
    locked_regions jsonb DEFAULT '{}'::jsonb NOT NULL,
    source_files jsonb DEFAULT '{}'::jsonb NOT NULL,
    sbom jsonb DEFAULT '{}'::jsonb NOT NULL,
    audit_report jsonb DEFAULT '{}'::jsonb NOT NULL,
    signature text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT glass_experience_artifacts_pkey PRIMARY KEY (tenant, digest),
    CONSTRAINT glass_experience_artifacts_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT glass_experience_artifacts_run_fkey FOREIGN KEY (tenant, build_run_id) REFERENCES public.glass_build_runs(tenant, id) ON DELETE CASCADE,
    CONSTRAINT glass_experience_artifacts_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

CREATE TABLE IF NOT EXISTS public.glass_deployments (
    tenant text NOT NULL,
    surface text NOT NULL,
    active_digest text NOT NULL,
    previous_digest text,
    promoted_by text NOT NULL,
    promoted_at timestamp with time zone DEFAULT now() NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    CONSTRAINT glass_deployments_pkey PRIMARY KEY (tenant, surface),
    CONSTRAINT glass_deployments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT glass_deployments_active_fkey FOREIGN KEY (tenant, active_digest) REFERENCES public.glass_experience_artifacts(tenant, digest) ON DELETE RESTRICT,
    CONSTRAINT glass_deployments_surface_check CHECK ((surface = ANY (ARRAY['storefront'::text, 'admin'::text, 'embed'::text])))
);

ALTER TABLE ONLY public.glass_build_runs FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.glass_build_runs ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.glass_build_runs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.glass_build_runs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.glass_experience_artifacts FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.glass_experience_artifacts ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.glass_experience_artifacts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.glass_experience_artifacts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.glass_deployments FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.glass_deployments ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.glass_deployments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.glass_deployments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
