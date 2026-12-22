-- Expand migration 0025 (studio): measured browser audits of Glass artifacts with their screenshots, and the
-- attempt counter of the quality runner. Additive only; releases before this one ignore the new column and tables.
CREATE TABLE IF NOT EXISTS public.glass_browser_audits (
    tenant text NOT NULL,
    id text NOT NULL,
    artifact_digest text NOT NULL,
    build_run_id text NOT NULL,
    passed boolean NOT NULL,
    report jsonb NOT NULL,
    payload_sha256 text NOT NULL,
    runner_signature text NOT NULL,
    runner_id text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT glass_browser_audits_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT glass_browser_audits_artifact_fkey FOREIGN KEY (tenant, artifact_digest) REFERENCES public.glass_experience_artifacts(tenant, digest) ON DELETE CASCADE,
    CONSTRAINT glass_browser_audits_run_fkey FOREIGN KEY (tenant, build_run_id) REFERENCES public.glass_build_runs(tenant, id) ON DELETE CASCADE,
    CONSTRAINT glass_browser_audits_payload_check CHECK ((payload_sha256 ~ '^[0-9a-f]{64}$'::text))
);
CREATE INDEX IF NOT EXISTS glass_browser_audits_latest_idx ON public.glass_browser_audits USING btree (tenant, artifact_digest, created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS glass_browser_audits_run_idx ON public.glass_browser_audits USING btree (tenant, build_run_id);

CREATE TABLE IF NOT EXISTS public.glass_audit_screenshots (
    tenant text NOT NULL,
    audit_id text NOT NULL,
    viewport text NOT NULL,
    sha256 text NOT NULL,
    width_px integer NOT NULL,
    height_px integer NOT NULL,
    image bytea NOT NULL,
    CONSTRAINT glass_audit_screenshots_pkey PRIMARY KEY (tenant, audit_id, viewport),
    CONSTRAINT glass_audit_screenshots_audit_fkey FOREIGN KEY (tenant, audit_id) REFERENCES public.glass_browser_audits(tenant, id) ON DELETE CASCADE,
    CONSTRAINT glass_audit_screenshots_viewport_check CHECK ((viewport = ANY (ARRAY['desktop'::text, 'tablet'::text, 'mobile'::text]))),
    CONSTRAINT glass_audit_screenshots_sha256_check CHECK ((sha256 ~ '^[0-9a-f]{64}$'::text)),
    CONSTRAINT glass_audit_screenshots_size_check CHECK (((octet_length(image) >= 1) AND (octet_length(image) <= 4194304)))
);

ALTER TABLE ONLY public.glass_build_runs ADD COLUMN IF NOT EXISTS attempts integer DEFAULT 0 NOT NULL;
-- A run has no driver until one actually ran.
ALTER TABLE ONLY public.glass_build_runs ALTER COLUMN sandbox_driver SET DEFAULT 'none'::text;
CREATE INDEX IF NOT EXISTS glass_build_runs_quality_idx ON public.glass_build_runs USING btree (created_at, id) WHERE (step_cursor = ANY (ARRAY['awaiting_build'::text, 'awaiting_browser_qa'::text]));

ALTER TABLE ONLY public.glass_browser_audits FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.glass_browser_audits ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.glass_browser_audits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.glass_browser_audits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.glass_audit_screenshots FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.glass_audit_screenshots ENABLE ROW LEVEL SECURITY;
CREATE POLICY authenticated_scope ON public.glass_audit_screenshots AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.glass_audit_screenshots USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
