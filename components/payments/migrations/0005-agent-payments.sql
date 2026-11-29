-- Agent payments (expand): the shop's policy for purchases agents pay for themselves, the evidence
-- of every agent purchase (who, which delegated credential by digest, which mandates) and the
-- merchant approvals a purchase above the threshold waits for. A delegated credential digest can
-- be used once across all shops; a checkout mandate once per shop. New tables only; the previous
-- release never reads them. Forced row security with the tenant column.
CREATE TABLE public.agent_payment_policies (
    tenant text NOT NULL,
    agent text NOT NULL,
    allowed boolean DEFAULT true NOT NULL,
    max_order_minor bigint,
    max_day_minor bigint,
    mandate_required boolean DEFAULT false NOT NULL,
    approval_threshold_minor bigint,
    blocked_categories jsonb DEFAULT '[]'::jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_payment_policies_pkey PRIMARY KEY (tenant, agent),
    CONSTRAINT agent_payment_policies_agent_check CHECK (char_length(agent) BETWEEN 1 AND 220),
    CONSTRAINT agent_payment_policies_amount_check CHECK (COALESCE(max_order_minor, 0) >= 0 AND COALESCE(max_day_minor, 0) >= 0 AND COALESCE(approval_threshold_minor, 0) >= 0),
    CONSTRAINT agent_payment_policies_categories_check CHECK (jsonb_typeof(blocked_categories) = 'array' AND jsonb_array_length(blocked_categories) <= 200)
);

ALTER TABLE ONLY public.agent_payment_policies FORCE ROW LEVEL SECURITY;

CREATE TABLE public.agent_payments (
    tenant text NOT NULL,
    id text NOT NULL,
    cart_id text NOT NULL,
    order_id text NOT NULL,
    attempt_id text,
    agent text NOT NULL,
    identity jsonb,
    protocol text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    credential_kind text,
    credential_scheme text,
    token_digest text,
    constraints jsonb,
    mandate_id text,
    mandates jsonb,
    approval_id text,
    state text DEFAULT 'bound'::text NOT NULL,
    refusal text,
    provider_ref text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT agent_payments_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT agent_payments_state_check CHECK ((state = ANY (ARRAY['placed'::text, 'bound'::text, 'consumed'::text, 'refused'::text]))),
    CONSTRAINT agent_payments_protocol_check CHECK ((protocol = ANY (ARRAY['acp'::text, 'ucp'::text, 'mcp'::text]))),
    CONSTRAINT agent_payments_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT agent_payments_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT agent_payments_bounded_check CHECK (char_length(agent) <= 220 AND COALESCE(char_length(refusal), 0) <= 80 AND COALESCE(char_length(provider_ref), 0) <= 200)
);

ALTER TABLE ONLY public.agent_payments FORCE ROW LEVEL SECURITY;

CREATE UNIQUE INDEX agent_payments_single_use ON public.agent_payments USING btree (credential_scheme, token_digest) WHERE (token_digest IS NOT NULL);

CREATE UNIQUE INDEX agent_payments_mandate_once ON public.agent_payments USING btree (tenant, mandate_id) WHERE (mandate_id IS NOT NULL);

CREATE INDEX agent_payments_recent ON public.agent_payments USING btree (tenant, created_at DESC);

CREATE INDEX agent_payments_daily ON public.agent_payments USING btree (tenant, agent, created_at);

CREATE UNIQUE INDEX agent_payments_attempt ON public.agent_payments USING btree (tenant, attempt_id) WHERE (attempt_id IS NOT NULL);

ALTER TABLE ONLY public.agent_payments
    ADD CONSTRAINT agent_payments_tenant_attempt_id_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id);

CREATE TABLE public.agent_payment_approvals (
    tenant text NOT NULL,
    id text NOT NULL,
    cart_id text NOT NULL,
    cart_revision bigint NOT NULL,
    agent text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    reason text NOT NULL,
    state text DEFAULT 'pending'::text NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_by text,
    decided_at timestamp with time zone,
    CONSTRAINT agent_payment_approvals_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT agent_payment_approvals_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'approved'::text, 'denied'::text, 'used'::text]))),
    CONSTRAINT agent_payment_approvals_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT agent_payment_approvals_bounded_check CHECK (char_length(agent) <= 220 AND char_length(reason) <= 80)
);

ALTER TABLE ONLY public.agent_payment_approvals FORCE ROW LEVEL SECURITY;

CREATE UNIQUE INDEX agent_payment_approvals_open ON public.agent_payment_approvals USING btree (tenant, cart_id, cart_revision, agent, amount_minor) WHERE (state = ANY (ARRAY['pending'::text, 'approved'::text]));

CREATE INDEX agent_payment_approvals_recent ON public.agent_payment_approvals USING btree (tenant, state, requested_at DESC);

CREATE POLICY authenticated_scope ON public.agent_payment_policies AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_payment_policies USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_payment_policies ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_payments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_payments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_payments ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.agent_payment_approvals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.agent_payment_approvals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.agent_payment_approvals ENABLE ROW LEVEL SECURITY;
