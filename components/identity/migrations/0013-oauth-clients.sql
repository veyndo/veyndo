-- OAuth 2.0 client credentials (expand, R5 extensibility). A machine client belongs to one shop
-- and to the member who created it; its scopes are a subset of that member's rights when it is
-- created, and every token request and API call intersects them again with the member's current
-- grants (the same rule as integration keys), so a revoked right or a removed member stops the
-- client at once.
-- * `oauth_clients`: the client id is public; only the SHA-256 digest of the secret is stored. A
--   rotation keeps the previous digest until `previous_expires_at` (bounded overlap).
--   `expires_at` bounds the client; `revoked_at` ends it and its tokens.
-- * `oauth_tokens`: issued bearer access tokens by digest, with the granted scopes and a short
--   lifetime. The credential snapshot (identity.sql) resolves them like integration keys.
-- * Token issuance, creation, rotation and revocation are audited as outbox events.
-- * New tables only; the previous release never reads them. Contract: none.
CREATE TABLE IF NOT EXISTS public.oauth_clients (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    user_id text NOT NULL,
    scopes jsonb NOT NULL,
    secret_digest text NOT NULL,
    previous_secret_digest text,
    previous_expires_at timestamp with time zone,
    token_lifetime_seconds integer DEFAULT 3600 NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    revoked_at timestamp with time zone,
    revision bigint DEFAULT 1 NOT NULL,
    last_used_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT oauth_clients_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT oauth_clients_id_key UNIQUE (id),
    CONSTRAINT oauth_clients_secret_key UNIQUE (secret_digest),
    CONSTRAINT oauth_clients_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT oauth_clients_user_fkey FOREIGN KEY (user_id) REFERENCES public.merchant_users(id),
    CONSTRAINT oauth_clients_name_check CHECK ((char_length(name) >= 1 AND char_length(name) <= 100)),
    CONSTRAINT oauth_clients_scopes_check CHECK ((jsonb_typeof(scopes) = 'array'::text)),
    CONSTRAINT oauth_clients_lifetime_check CHECK ((token_lifetime_seconds >= 60 AND token_lifetime_seconds <= 86400)),
    CONSTRAINT oauth_clients_revision_check CHECK ((revision >= 1))
);

CREATE TABLE IF NOT EXISTS public.oauth_tokens (
    digest text NOT NULL,
    tenant text NOT NULL,
    client_id text NOT NULL,
    user_id text NOT NULL,
    scopes jsonb NOT NULL,
    expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT oauth_tokens_pkey PRIMARY KEY (digest),
    CONSTRAINT oauth_tokens_client_fkey FOREIGN KEY (tenant, client_id) REFERENCES public.oauth_clients(tenant, id) ON DELETE CASCADE,
    CONSTRAINT oauth_tokens_scopes_check CHECK ((jsonb_typeof(scopes) = 'array'::text))
);

-- Expired tokens are removed by the issuing path in bounded batches.
CREATE INDEX IF NOT EXISTS oauth_tokens_expiry ON public.oauth_tokens USING btree (expires_at);

CREATE INDEX IF NOT EXISTS oauth_tokens_client ON public.oauth_tokens USING btree (tenant, client_id);

ALTER TABLE ONLY public.oauth_clients FORCE ROW LEVEL SECURITY;

ALTER TABLE public.oauth_clients ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.oauth_clients AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.oauth_clients USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.oauth_tokens FORCE ROW LEVEL SECURITY;

ALTER TABLE public.oauth_tokens ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.oauth_tokens AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.oauth_tokens USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
