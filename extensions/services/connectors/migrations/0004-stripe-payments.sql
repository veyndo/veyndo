-- Stripe payment provider state (expand). The Stripe provider crate (extensions/apps/stripe) hosted by
-- the connector binary keeps its Connect account bindings, the PaymentIntent of each core attempt, the
-- captures/refunds it performed under core request keys, saved-method handles and received webhook
-- events. These are provider evidence and recovery records, never a second commerce ledger: the core's
-- payment tables stay authoritative. The previous release never reads these tables; nothing is backfilled.
CREATE TABLE public.connector_stripe_accounts (
    tenant text NOT NULL,
    environment text NOT NULL,
    ref text NOT NULL,
    channel text NOT NULL,
    account_id text,
    onboarding text NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_accounts_pkey PRIMARY KEY (tenant, environment, ref),
    CONSTRAINT connector_stripe_accounts_onboarding_check CHECK (onboarding = ANY (ARRAY['express'::text, 'standard'::text, 'oauth'::text])),
    CONSTRAINT connector_stripe_accounts_state_check CHECK (state = ANY (ARRAY['pending'::text, 'connected'::text, 'disconnected'::text])),
    CONSTRAINT connector_stripe_accounts_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.connector_stripe_accounts FORCE ROW LEVEL SECURITY;
ALTER TABLE public.connector_stripe_accounts ENABLE ROW LEVEL SECURITY;
-- One live binding per Stripe account: a connected account can never collect for two shops.
CREATE UNIQUE INDEX connector_stripe_accounts_exclusive ON public.connector_stripe_accounts USING btree (environment, account_id) WHERE ((account_id IS NOT NULL) AND (state <> 'disconnected'::text));
CREATE INDEX connector_stripe_accounts_channel ON public.connector_stripe_accounts USING btree (tenant, environment, channel, updated_at);
CREATE POLICY connector_scope ON public.connector_stripe_accounts USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.connector_stripe_intents (
    tenant text NOT NULL,
    environment text NOT NULL,
    attempt_id text NOT NULL,
    intent_id text NOT NULL,
    account_ref text NOT NULL,
    account_id text NOT NULL,
    adapter_version text NOT NULL,
    data jsonb DEFAULT '{}'::jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_intents_pkey PRIMARY KEY (tenant, environment, attempt_id),
    CONSTRAINT connector_stripe_intents_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.connector_stripe_intents FORCE ROW LEVEL SECURITY;
ALTER TABLE public.connector_stripe_intents ENABLE ROW LEVEL SECURITY;
CREATE UNIQUE INDEX connector_stripe_intents_remote ON public.connector_stripe_intents USING btree (environment, intent_id);
CREATE POLICY connector_scope ON public.connector_stripe_intents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.connector_stripe_operations (
    tenant text NOT NULL,
    environment text NOT NULL,
    attempt_id text NOT NULL,
    kind text NOT NULL,
    request_key text NOT NULL,
    object_id text NOT NULL,
    amount_minor bigint NOT NULL,
    seq integer NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_operations_pkey PRIMARY KEY (tenant, environment, attempt_id, kind, request_key),
    CONSTRAINT connector_stripe_operations_kind_check CHECK (kind = ANY (ARRAY['capture'::text, 'refund'::text])),
    CONSTRAINT connector_stripe_operations_amount_check CHECK (amount_minor > 0),
    CONSTRAINT connector_stripe_operations_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.connector_stripe_operations FORCE ROW LEVEL SECURITY;
ALTER TABLE public.connector_stripe_operations ENABLE ROW LEVEL SECURITY;
CREATE UNIQUE INDEX connector_stripe_operations_sequence ON public.connector_stripe_operations USING btree (tenant, environment, attempt_id, kind, seq);
CREATE POLICY connector_scope ON public.connector_stripe_operations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.connector_stripe_instruments (
    tenant text NOT NULL,
    environment text NOT NULL,
    reference text NOT NULL,
    account_id text NOT NULL,
    customer_id text NOT NULL,
    payment_method_id text NOT NULL,
    consent_id text NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT connector_stripe_instruments_pkey PRIMARY KEY (tenant, environment, reference),
    CONSTRAINT connector_stripe_instruments_state_check CHECK (state = ANY (ARRAY['active'::text, 'revoked'::text])),
    CONSTRAINT connector_stripe_instruments_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.connector_stripe_instruments FORCE ROW LEVEL SECURITY;
ALTER TABLE public.connector_stripe_instruments ENABLE ROW LEVEL SECURITY;
CREATE INDEX connector_stripe_instruments_method ON public.connector_stripe_instruments USING btree (environment, account_id, payment_method_id);
CREATE POLICY connector_scope ON public.connector_stripe_instruments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.connector_stripe_events (
    tenant text NOT NULL,
    environment text NOT NULL,
    event_id text NOT NULL,
    type text NOT NULL,
    account_id text NOT NULL,
    outcome text,
    received_at timestamp with time zone DEFAULT now() NOT NULL,
    forwarded_at timestamp with time zone,
    CONSTRAINT connector_stripe_events_pkey PRIMARY KEY (tenant, environment, event_id),
    CONSTRAINT connector_stripe_events_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.connector_stripe_events FORCE ROW LEVEL SECURITY;
ALTER TABLE public.connector_stripe_events ENABLE ROW LEVEL SECURITY;
CREATE INDEX connector_stripe_events_received ON public.connector_stripe_events USING btree (received_at);
CREATE POLICY connector_scope ON public.connector_stripe_events USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
