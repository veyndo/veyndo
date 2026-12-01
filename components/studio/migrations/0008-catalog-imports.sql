-- Staged catalogue imports (expand, R3 bulk writes).
--
-- A catalogue import is a durable job: rows are uploaded in chunks (`uploading`), checked by the
-- worker in bounded batches against the shop's settings, categories and existing products
-- (`validating` → `prepared`), and, after the merchant approved it, written in bounded set-based
-- batches (`publishing` → `published`). Every batch commits with its rows' state, so a crash
-- resumes at the next unfinished batch; a published row is deleted in the transaction that wrote
-- its product, and invalid rows stay as the error report. The job row is the history batch entry
-- of the import: every product history row it writes carries `batch_id` = the job id.
-- Compatibility: new tables only. Contract: none.
CREATE TABLE IF NOT EXISTS public.catalog_imports (
    tenant text NOT NULL,
    id text NOT NULL,
    state text DEFAULT 'uploading'::text NOT NULL,
    source text,
    actor text,
    approved_by text,
    rows_total integer DEFAULT 0 NOT NULL,
    rows_valid integer DEFAULT 0 NOT NULL,
    rows_invalid integer DEFAULT 0 NOT NULL,
    rows_published integer DEFAULT 0 NOT NULL,
    reported_percent integer DEFAULT 0 NOT NULL,
    lease text,
    lease_until timestamp with time zone,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    finished_at timestamp with time zone,
    CONSTRAINT catalog_imports_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT catalog_imports_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT catalog_imports_state_check CHECK ((state = ANY (ARRAY['uploading'::text, 'validating'::text, 'prepared'::text, 'publishing'::text, 'published'::text, 'failed'::text, 'cancelled'::text]))),
    CONSTRAINT catalog_imports_counts_check CHECK (((rows_total >= 0) AND (rows_valid >= 0) AND (rows_invalid >= 0) AND (rows_published >= 0)))
);

-- The jobs a worker may advance, least recently advanced first.
CREATE INDEX IF NOT EXISTS catalog_imports_runnable ON public.catalog_imports USING btree (updated_at) WHERE (state = ANY (ARRAY['validating'::text, 'publishing'::text]));

ALTER TABLE ONLY public.catalog_imports FORCE ROW LEVEL SECURITY;

ALTER TABLE public.catalog_imports ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.catalog_imports;

CREATE POLICY authenticated_scope ON public.catalog_imports AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.catalog_imports;

CREATE POLICY core_tenant_scope ON public.catalog_imports USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE IF NOT EXISTS public.catalog_import_rows (
    tenant text NOT NULL,
    import_id text NOT NULL,
    row_no integer NOT NULL,
    product_id text,
    product_number text,
    parent_id text,
    payload jsonb NOT NULL,
    state text DEFAULT 'staged'::text NOT NULL,
    errors jsonb,
    CONSTRAINT catalog_import_rows_pkey PRIMARY KEY (tenant, import_id, row_no),
    CONSTRAINT catalog_import_rows_import_fkey FOREIGN KEY (tenant, import_id) REFERENCES public.catalog_imports(tenant, id) ON DELETE CASCADE,
    CONSTRAINT catalog_import_rows_state_check CHECK ((state = ANY (ARRAY['staged'::text, 'valid'::text, 'invalid'::text]))),
    CONSTRAINT catalog_import_rows_row_check CHECK ((row_no >= 0))
);

-- Unfinished rows in work order: main products before variants, then by row.
CREATE INDEX IF NOT EXISTS catalog_import_rows_work ON public.catalog_import_rows USING btree (tenant, import_id, state, (parent_id IS NOT NULL), row_no);

-- Duplicate checks within one import.
CREATE INDEX IF NOT EXISTS catalog_import_rows_product ON public.catalog_import_rows USING btree (tenant, import_id, product_id, row_no);

CREATE INDEX IF NOT EXISTS catalog_import_rows_number ON public.catalog_import_rows USING btree (tenant, import_id, product_number, row_no);

ALTER TABLE ONLY public.catalog_import_rows FORCE ROW LEVEL SECURITY;

ALTER TABLE public.catalog_import_rows ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.catalog_import_rows;

CREATE POLICY authenticated_scope ON public.catalog_import_rows AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.catalog_import_rows;

CREATE POLICY core_tenant_scope ON public.catalog_import_rows USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
