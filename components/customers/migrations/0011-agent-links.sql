-- Personal-agent links (expand): the shop's switch for account linking (off until the merchant
-- turns it on), the personal agents a shop registers (OAuth clients such as a shopping assistant), the shopper's link of one of them to their account with its explicitly
-- granted scopes, spending limits and approval mode, and the purchases made under a link with the
-- approvals they wait for. Only digests of codes and tokens are stored; the link's customer session
-- is keyed by the digest of a discarded random value, so no client can present it as a customer
-- token. New tables only; the previous release never reads them. Forced row security with the tenant column.
CREATE TABLE public.agent_gateway_settings (
    tenant text NOT NULL,
    linking boolean DEFAULT false NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_gateway_settings_pkey PRIMARY KEY (tenant)
);

ALTER TABLE ONLY public.agent_gateway_settings FORCE ROW LEVEL SECURITY;

CREATE TABLE public.personal_agents (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    client_id text NOT NULL,
    redirect_uris jsonb DEFAULT '[]'::jsonb NOT NULL,
    identity text,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT personal_agents_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT personal_agents_client_key UNIQUE (tenant, client_id),
    CONSTRAINT personal_agents_check CHECK (char_length(id) BETWEEN 1 AND 64 AND char_length(name) BETWEEN 1 AND 120 AND char_length(client_id) BETWEEN 1 AND 512 AND COALESCE(char_length(identity), 1) BETWEEN 1 AND 220 AND jsonb_typeof(redirect_uris) = 'array' AND jsonb_array_length(redirect_uris) BETWEEN 1 AND 10)
);

ALTER TABLE ONLY public.personal_agents FORCE ROW LEVEL SECURITY;

CREATE TABLE public.agent_links (
    tenant text NOT NULL,
    id text NOT NULL,
    agent_id text NOT NULL,
    customer_id text,
    status text DEFAULT 'requested'::text NOT NULL,
    requested_scopes text[] NOT NULL,
    scopes text[] DEFAULT '{}'::text[] NOT NULL,
    redirect_uri text NOT NULL,
    client_state text,
    code_challenge text NOT NULL,
    code_digest text,
    code_expires_at timestamp with time zone,
    access_digest text,
    access_expires_at timestamp with time zone,
    refresh_digest text,
    session_digest text,
    order_limit_minor bigint,
    period text DEFAULT 'month'::text NOT NULL,
    period_limit_minor bigint,
    currency text,
    approval_mode text DEFAULT 'always'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    request_expires_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    linked_at timestamp with time zone,
    last_used_at timestamp with time zone,
    revoked_at timestamp with time zone,
    CONSTRAINT agent_links_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT agent_links_agent_fkey FOREIGN KEY (tenant, agent_id) REFERENCES public.personal_agents(tenant, id) ON DELETE CASCADE,
    CONSTRAINT agent_links_status_check CHECK ((status = ANY (ARRAY['requested'::text, 'active'::text, 'revoked'::text]))),
    CONSTRAINT agent_links_period_check CHECK ((period = ANY (ARRAY['day'::text, 'week'::text, 'month'::text]))),
    CONSTRAINT agent_links_mode_check CHECK ((approval_mode = ANY (ARRAY['always'::text, 'over_limit'::text, 'never'::text]))),
    CONSTRAINT agent_links_amount_check CHECK (COALESCE(order_limit_minor, 0) >= 0 AND COALESCE(period_limit_minor, 0) >= 0),
    CONSTRAINT agent_links_currency_check CHECK (currency IS NULL OR currency ~ '^[A-Z]{3}$'::text),
    CONSTRAINT agent_links_bounded_check CHECK (char_length(redirect_uri) <= 512 AND COALESCE(char_length(client_state), 0) <= 512 AND char_length(code_challenge) BETWEEN 43 AND 128 AND cardinality(requested_scopes) <= 8 AND cardinality(scopes) <= 8),
    CONSTRAINT agent_links_customer_check CHECK (status = 'requested' OR customer_id IS NOT NULL)
);

ALTER TABLE ONLY public.agent_links FORCE ROW LEVEL SECURITY;

CREATE UNIQUE INDEX agent_links_code ON public.agent_links USING btree (tenant, code_digest) WHERE (code_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_links_access ON public.agent_links USING btree (tenant, access_digest) WHERE (access_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_links_refresh ON public.agent_links USING btree (tenant, refresh_digest) WHERE (refresh_digest IS NOT NULL);

CREATE INDEX agent_links_customer ON public.agent_links USING btree (tenant, customer_id, created_at DESC);

CREATE TABLE public.agent_link_purchases (
    tenant text NOT NULL,
    id text NOT NULL,
    link_id text NOT NULL,
    cart_id text NOT NULL,
    cart_revision bigint NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    status text NOT NULL,
    reason text,
    summary jsonb DEFAULT '[]'::jsonb NOT NULL,
    order_id text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_at timestamp with time zone,
    CONSTRAINT agent_link_purchases_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT agent_link_purchases_link_fkey FOREIGN KEY (tenant, link_id) REFERENCES public.agent_links(tenant, id) ON DELETE CASCADE,
    CONSTRAINT agent_link_purchases_status_check CHECK ((status = ANY (ARRAY['awaiting_approval'::text, 'approved'::text, 'declined'::text, 'reserved'::text, 'placed'::text, 'released'::text]))),
    CONSTRAINT agent_link_purchases_amount_check CHECK ((amount_minor >= 0)),
    CONSTRAINT agent_link_purchases_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT agent_link_purchases_bounded_check CHECK (COALESCE(char_length(reason), 0) <= 80 AND jsonb_typeof(summary) = 'array' AND jsonb_array_length(summary) <= 50)
);

ALTER TABLE ONLY public.agent_link_purchases FORCE ROW LEVEL SECURITY;

CREATE UNIQUE INDEX agent_link_purchases_cart ON public.agent_link_purchases USING btree (tenant, link_id, cart_id, cart_revision);

CREATE INDEX agent_link_purchases_spend ON public.agent_link_purchases USING btree (tenant, link_id, created_at);

CREATE POLICY authenticated_scope ON public.personal_agents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.personal_agents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.personal_agents ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_links AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_links USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_links ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_link_purchases AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_link_purchases USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_link_purchases ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_gateway_settings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_gateway_settings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_gateway_settings ENABLE ROW LEVEL SECURITY;
