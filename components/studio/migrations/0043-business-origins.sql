-- The businesses a shop took over from signed packages: publisher, name, version and the head that was signed. The values
-- of its units lie in release_unit_values under the digests the head names, so the next package has the state it left from.
CREATE TABLE public.business_origins (
    tenant text NOT NULL,
    publisher text NOT NULL,
    name text NOT NULL,
    version text NOT NULL,
    digest text NOT NULL,
    head text NOT NULL,
    signature jsonb NOT NULL,
    actor text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT business_origins_digest_check CHECK ((digest = encode(sha256(convert_to(head, 'UTF8'::name)), 'hex'::text)))
);

ALTER TABLE ONLY public.business_origins ADD CONSTRAINT business_origins_pkey PRIMARY KEY (tenant, publisher, name);

ALTER TABLE ONLY public.business_origins FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_origins ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_origins AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_origins USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
