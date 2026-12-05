-- API v1 idempotency keys (expand, R4). Every v1 POST carries an Idempotency-Key; for routes whose
-- owner has no request key of its own the v1 adapter keeps the first answer here and replays it to a
-- retry with the same key and the same request.
-- * One row per (shop, credential scope, key). `scope` is a digest of the caller's credentials
--   (authorization, customer session, cart context), so two callers never share a key.
-- * `fingerprint` is a digest of method, path, query and body: the same key with another request is
--   refused. `status` is NULL while the first request runs; a concurrent retry is answered 409.
-- * `response` is the answer sealed with the platform secret key (AES-GCM, bound to the row's
--   tenant, scope and key): it can contain a cart or customer token.
-- * Rows expire after 24 hours; the adapter removes a bounded number of expired rows per write.
-- * A new table only: the previous release never reads it, so both serve together. Contract: none.
CREATE TABLE IF NOT EXISTS public.api_idempotency_keys (
    tenant text NOT NULL,
    scope text NOT NULL,
    key text NOT NULL,
    route text NOT NULL,
    fingerprint text NOT NULL,
    status integer,
    content_type text,
    response text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    expires_at timestamp with time zone DEFAULT (now() + '24:00:00'::interval) NOT NULL,
    CONSTRAINT api_idempotency_keys_pkey PRIMARY KEY (tenant, scope, key),
    CONSTRAINT api_idempotency_keys_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT api_idempotency_keys_key_check CHECK ((char_length(key) >= 1) AND (char_length(key) <= 200)),
    CONSTRAINT api_idempotency_keys_status_check CHECK ((status IS NULL) OR ((status >= 200) AND (status <= 499))),
    CONSTRAINT api_idempotency_keys_response_check CHECK ((status IS NULL) = (response IS NULL))
);

CREATE INDEX IF NOT EXISTS api_idempotency_keys_expiry ON public.api_idempotency_keys USING btree (tenant, expires_at);

ALTER TABLE ONLY public.api_idempotency_keys FORCE ROW LEVEL SECURITY;

ALTER TABLE public.api_idempotency_keys ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.api_idempotency_keys;

CREATE POLICY authenticated_scope ON public.api_idempotency_keys AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.api_idempotency_keys;

CREATE POLICY core_tenant_scope ON public.api_idempotency_keys USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
