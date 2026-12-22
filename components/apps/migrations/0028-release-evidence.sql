-- Expand migration 0028 (apps): what App Studio needs before a build may go live. Additive only; releases before
-- this one ignore the new tables.
-- * `developer_jobs`: work the signed runner does outside of the server: compiling a hook program in the locked
--   container and measuring the native views of a build in Chromium. One row per shop, kind and subject; `subject`
--   is the digest of everything the result depends on, so an equal request reuses the finished result.
CREATE TABLE IF NOT EXISTS public.developer_jobs (
    tenant text NOT NULL,
    id text NOT NULL,
    kind text NOT NULL,
    subject text NOT NULL,
    request jsonb NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_owner text,
    lease_until timestamp with time zone,
    result jsonb,
    error text,
    runner_id text,
    runner_signature text,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT developer_jobs_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT developer_jobs_subject_key UNIQUE (tenant, kind, subject),
    CONSTRAINT developer_jobs_kind_check CHECK ((kind = ANY (ARRAY['hook_build'::text, 'interface_review'::text]))),
    CONSTRAINT developer_jobs_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'done'::text, 'failed'::text]))),
    CONSTRAINT developer_jobs_subject_check CHECK ((subject ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT developer_jobs_result_check CHECK (((state = 'done'::text) = (result IS NOT NULL)))
);
CREATE INDEX IF NOT EXISTS developer_jobs_waiting_idx ON public.developer_jobs USING btree (created_at, id) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

-- A review belongs to a build of the same shop.
CREATE UNIQUE INDEX IF NOT EXISTS developer_builds_tenant_id_key ON public.developer_builds USING btree (tenant, id);
-- * `developer_reviews`: the separate reviews of one build. Every run adds a row; the latest of a role for exactly
--   this digest counts. The reviewer is never the author of the build.
CREATE TABLE IF NOT EXISTS public.developer_reviews (
    tenant text NOT NULL,
    id text NOT NULL,
    build_id text NOT NULL,
    build_digest text NOT NULL,
    app text NOT NULL,
    role text NOT NULL,
    outcome text NOT NULL,
    judged_by text NOT NULL,
    reviewer text NOT NULL,
    author text NOT NULL,
    instruction text NOT NULL,
    instruction_sha256 text NOT NULL,
    findings jsonb NOT NULL,
    evidence jsonb NOT NULL,
    requested_by text NOT NULL,
    created_at timestamp with time zone DEFAULT clock_timestamp() NOT NULL,
    CONSTRAINT developer_reviews_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT developer_reviews_build_fkey FOREIGN KEY (tenant, build_id) REFERENCES public.developer_builds(tenant, id) ON DELETE CASCADE,
    CONSTRAINT developer_reviews_role_check CHECK ((role = ANY (ARRAY['architecture'::text, 'security'::text, 'behaviour'::text, 'interface'::text, 'economics'::text]))),
    CONSTRAINT developer_reviews_outcome_check CHECK ((outcome = ANY (ARRAY['passed'::text, 'failed'::text, 'not_applicable'::text]))),
    CONSTRAINT developer_reviews_judge_check CHECK ((judged_by = ANY (ARRAY['rules'::text, 'browser'::text, 'model'::text]))),
    CONSTRAINT developer_reviews_reviewer_check CHECK ((reviewer <> author))
);
CREATE INDEX IF NOT EXISTS developer_reviews_latest_idx ON public.developer_reviews USING btree (tenant, build_digest, role, created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS developer_reviews_build_idx ON public.developer_reviews USING btree (tenant, build_id);

-- * `developer_modules`: descriptors of native Rust modules handed in by a developer or coding agent. A descriptor
--   installs nothing: it counts as installed only while its source hash equals the module of the running server.
CREATE TABLE IF NOT EXISTS public.developer_modules (
    tenant text NOT NULL,
    module text NOT NULL,
    source_sha256 text NOT NULL,
    contract_digest text NOT NULL,
    descriptor jsonb NOT NULL,
    created_by text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT developer_modules_pkey PRIMARY KEY (tenant, module, source_sha256),
    CONSTRAINT developer_modules_source_check CHECK ((source_sha256 ~ '^[0-9a-f]{64}$'::text))
);

ALTER TABLE ONLY public.developer_jobs FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.developer_jobs ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.developer_jobs AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.developer_jobs USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.developer_reviews FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.developer_reviews ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.developer_reviews AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.developer_reviews USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.developer_modules FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.developer_modules ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.developer_modules AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.developer_modules USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
