-- Whether a shop writes rights, reservations, readings and payouts only on a kernel agreement (expand).
-- A shop without a row does: that is every new one. Shops from before keep writing as they do until their merchant switches.
-- The previous release neither reads nor writes the table.
CREATE TABLE public.commerce_write_authority (
    tenant text NOT NULL,
    strict boolean NOT NULL,
    changed_at timestamp with time zone DEFAULT now() NOT NULL
);

ALTER TABLE ONLY public.commerce_write_authority ADD CONSTRAINT commerce_write_authority_pkey PRIMARY KEY (tenant);

INSERT INTO public.commerce_write_authority (tenant, strict) SELECT id, false FROM public.tenants;

ALTER TABLE ONLY public.commerce_write_authority FORCE ROW LEVEL SECURITY;

ALTER TABLE public.commerce_write_authority ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.commerce_write_authority AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.commerce_write_authority USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
