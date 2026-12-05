-- Bulk exports (expand, R5 extensibility). An export is a durable job on the R3 catalogue import
-- pipeline's worker lane: the worker advances one bounded batch per step, shops in turn (least
-- recently advanced first), and commits the batch's chunk together with the job's cursor and
-- counts, so a crash resumes after the last committed batch and never writes a row twice.
-- * `bulk_exports`: resource, format (NDJSON or CSV), keyset cursor, progress, the creator whose
--   current rights are rechecked before every batch and download, and the lease.
-- * `bulk_export_chunks`: the encoded rows of one batch in order; a download streams them.
--   Chunks of an export older than its retention are removed with the job.
-- * The worker runs in system scope, so both policies admit `rac.system`.
-- * New tables only; the previous release never reads them. Contract: none.
CREATE TABLE IF NOT EXISTS public.bulk_exports (
    tenant text NOT NULL,
    id text NOT NULL,
    resource text NOT NULL,
    format text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    actor text NOT NULL,
    filter jsonb DEFAULT '{}'::jsonb NOT NULL,
    cursor text,
    rows_written bigint DEFAULT 0 NOT NULL,
    chunks integer DEFAULT 0 NOT NULL,
    bytes bigint DEFAULT 0 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    finished_at timestamp with time zone,
    expires_at timestamp with time zone DEFAULT (now() + '7 days'::interval) NOT NULL,
    CONSTRAINT bulk_exports_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT bulk_exports_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT bulk_exports_resource_check CHECK ((resource = ANY (ARRAY['products'::text, 'variants'::text, 'categories'::text, 'customers'::text, 'orders'::text]))),
    CONSTRAINT bulk_exports_format_check CHECK ((format = ANY (ARRAY['ndjson'::text, 'csv'::text]))),
    CONSTRAINT bulk_exports_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'completed'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT bulk_exports_counts_check CHECK (((rows_written >= 0) AND (chunks >= 0) AND (bytes >= 0)))
);

-- The jobs a worker may advance, least recently advanced first.
CREATE INDEX IF NOT EXISTS bulk_exports_runnable ON public.bulk_exports USING btree (updated_at) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

CREATE TABLE IF NOT EXISTS public.bulk_export_chunks (
    tenant text NOT NULL,
    export_id text NOT NULL,
    seq integer NOT NULL,
    rows integer NOT NULL,
    body text NOT NULL,
    CONSTRAINT bulk_export_chunks_pkey PRIMARY KEY (tenant, export_id, seq),
    CONSTRAINT bulk_export_chunks_export_fkey FOREIGN KEY (tenant, export_id) REFERENCES public.bulk_exports(tenant, id) ON DELETE CASCADE,
    CONSTRAINT bulk_export_chunks_seq_check CHECK ((seq >= 0)),
    CONSTRAINT bulk_export_chunks_rows_check CHECK ((rows >= 0))
);

ALTER TABLE ONLY public.bulk_exports FORCE ROW LEVEL SECURITY;

ALTER TABLE public.bulk_exports ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.bulk_exports AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.bulk_exports USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.bulk_export_chunks FORCE ROW LEVEL SECURITY;

ALTER TABLE public.bulk_export_chunks ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.bulk_export_chunks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.bulk_export_chunks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
