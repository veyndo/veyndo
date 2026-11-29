-- Page media (expand): images merchants upload for shop pages in the designer. Owned by the
-- catalog like product files (same byte checks and delivery), but bound to the shop, not to a
-- product. New table only; the previous release never reads it. Forced row security with the
-- tenant column, so the runtime login is granted after migration like every scoped table.
CREATE TABLE public.page_media (
    tenant text NOT NULL,
    id text NOT NULL,
    filename text NOT NULL,
    mime text NOT NULL,
    content bytea NOT NULL,
    digest text NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT page_media_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT page_media_mime_check CHECK ((mime = ANY (ARRAY['image/png'::text, 'image/jpeg'::text, 'image/webp'::text]))),
    CONSTRAINT page_media_size_check CHECK (((octet_length(content) >= 1) AND (octet_length(content) <= 8388608)))
);

ALTER TABLE ONLY public.page_media FORCE ROW LEVEL SECURITY;

CREATE INDEX page_media_recent ON public.page_media USING btree (tenant, created_at DESC);

CREATE POLICY authenticated_scope ON public.page_media AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.page_media USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.page_media ENABLE ROW LEVEL SECURITY;
