-- What the live shop consisted of at each release: one manifest per release or recorded state, and the content of its
-- units, stored once per digest. Both tables only grow; a manifest and a value never change.
CREATE TABLE public.release_unit_values (
    tenant text NOT NULL,
    digest text NOT NULL,
    value text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT release_unit_values_digest_check CHECK ((digest = encode(sha256(convert_to(value, 'UTF8'::name)), 'hex'::text)))
);

ALTER TABLE ONLY public.release_unit_values ADD CONSTRAINT release_unit_values_pkey PRIMARY KEY (tenant, digest);

ALTER TABLE ONLY public.release_unit_values FORCE ROW LEVEL SECURITY;

ALTER TABLE public.release_unit_values ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.release_unit_values AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.release_unit_values USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- `document` is the canonical text its digest is taken of. `position` orders the history of a shop without a gap or a fork.
CREATE TABLE public.release_manifests (
    tenant text NOT NULL,
    id text NOT NULL,
    "position" bigint NOT NULL,
    origin text NOT NULL,
    digest text NOT NULL,
    document text NOT NULL,
    actor text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT release_manifests_origin_check CHECK ((origin = ANY (ARRAY['live'::text, 'release'::text]))),
    CONSTRAINT release_manifests_position_check CHECK (("position" > 0)),
    CONSTRAINT release_manifests_digest_check CHECK ((digest = encode(sha256(convert_to(document, 'UTF8'::name)), 'hex'::text)))
);

ALTER TABLE ONLY public.release_manifests ADD CONSTRAINT release_manifests_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.release_manifests ADD CONSTRAINT release_manifests_history UNIQUE (tenant, "position");

ALTER TABLE ONLY public.release_manifests FORCE ROW LEVEL SECURITY;

ALTER TABLE public.release_manifests ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.release_manifests AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.release_manifests USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
