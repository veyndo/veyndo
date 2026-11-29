-- Agent identity (expand): public keys of shopping agents and AP2 mandate issuers a shop recognises, and the nonces of
-- signed agent requests already seen. Visa Trusted Agent Protocol and other RFC 9421 schemes
-- verify a request signature against a registered key; a nonce is accepted once per key within
-- its eight-minute window. New tables only; the previous release never reads them. Forced row
-- security with the tenant column, so the runtime login is granted after migration.
CREATE TABLE public.agent_identity_keys (
    tenant text NOT NULL,
    scheme text NOT NULL,
    key_id text NOT NULL,
    name text NOT NULL,
    jwk jsonb NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_identity_keys_pkey PRIMARY KEY (tenant, scheme, key_id),
    CONSTRAINT agent_identity_keys_scheme_check CHECK ((scheme = ANY (ARRAY['visa_tap'::text, 'web_bot_auth'::text, 'ap2_platform'::text]))),
    CONSTRAINT agent_identity_keys_check CHECK (char_length(key_id) BETWEEN 1 AND 200 AND char_length(name) BETWEEN 1 AND 120 AND jsonb_typeof(jwk) = 'object')
);

ALTER TABLE ONLY public.agent_identity_keys FORCE ROW LEVEL SECURITY;

CREATE TABLE public.agent_signature_nonces (
    tenant text NOT NULL,
    scheme text NOT NULL,
    key_id text NOT NULL,
    nonce text NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    CONSTRAINT agent_signature_nonces_pkey PRIMARY KEY (tenant, scheme, key_id, nonce),
    CONSTRAINT agent_signature_nonces_nonce_check CHECK (char_length(nonce) BETWEEN 1 AND 256)
);

ALTER TABLE ONLY public.agent_signature_nonces FORCE ROW LEVEL SECURITY;

CREATE INDEX agent_signature_nonces_expiry ON public.agent_signature_nonces USING btree (tenant, expires_at);

CREATE POLICY authenticated_scope ON public.agent_identity_keys AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_identity_keys USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_identity_keys ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_signature_nonces AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_signature_nonces USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_signature_nonces ENABLE ROW LEVEL SECURITY;
