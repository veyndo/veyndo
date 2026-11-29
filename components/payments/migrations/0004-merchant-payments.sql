-- Merchant payment operations (expand): disputes with their evidence, customer payment consents,
-- core-driven subscriptions with their billing cycles, and POS card readers. New tables only; the
-- previous release never reads them, so it keeps serving while this release migrates. Every table
-- has forced row security with the tenant column and the two scope policies, so the runtime login
-- is granted after migration like every scoped table. Money columns are exact minor units with the
-- currency scale stored beside them.

-- One provider dispute (chargeback, inquiry or early fraud warning) against a payment attempt.
-- `withdrawn_minor` and `reinstated_minor` are the cumulative amounts the provider debited and
-- credited back; the refund admission subtracts the difference from the refundable balance.
CREATE TABLE public.payment_disputes (
    tenant text NOT NULL,
    id text NOT NULL,
    attempt_id text NOT NULL,
    provider text NOT NULL,
    environment text NOT NULL,
    account_ref text NOT NULL,
    provider_dispute_id text NOT NULL,
    status text NOT NULL,
    reason text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    capture_id text,
    withdrawn_minor bigint DEFAULT 0 NOT NULL,
    reinstated_minor bigint DEFAULT 0 NOT NULL,
    fees jsonb DEFAULT '[]'::jsonb NOT NULL,
    evidence_due_by timestamp with time zone,
    network_reason_code text,
    evidence jsonb DEFAULT '{}'::jsonb NOT NULL,
    evidence_revision bigint DEFAULT 0 NOT NULL,
    evidence_submitted_at timestamp with time zone,
    opened_at timestamp with time zone NOT NULL,
    closed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_disputes_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT payment_disputes_provider_key UNIQUE (provider, environment, account_ref, provider_dispute_id),
    CONSTRAINT payment_disputes_attempt_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id),
    CONSTRAINT payment_disputes_status_check CHECK ((status = ANY (ARRAY['warning_needs_response'::text, 'warning_under_review'::text, 'warning_closed'::text, 'needs_response'::text, 'under_review'::text, 'won'::text, 'lost'::text]))),
    CONSTRAINT payment_disputes_reason_check CHECK ((reason = ANY (ARRAY['fraudulent'::text, 'duplicate'::text, 'product_not_received'::text, 'product_unacceptable'::text, 'subscription_canceled'::text, 'credit_not_processed'::text, 'unrecognized'::text, 'general'::text]))),
    CONSTRAINT payment_disputes_money_check CHECK (((amount_minor > 0) AND (withdrawn_minor >= 0) AND (reinstated_minor >= 0) AND (reinstated_minor <= withdrawn_minor) AND (withdrawn_minor <= amount_minor))),
    CONSTRAINT payment_disputes_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text))
);

ALTER TABLE ONLY public.payment_disputes FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_disputes_attempt ON public.payment_disputes USING btree (tenant, attempt_id);

CREATE INDEX payment_disputes_open ON public.payment_disputes USING btree (tenant, evidence_due_by) WHERE (closed_at IS NULL);

-- A customer's recorded consent to store a payment method, for customer-present reuse or for
-- merchant-initiated (off-session) charges. Revocation is a timestamp; the row is never deleted.
CREATE TABLE public.payment_consents (
    tenant text NOT NULL,
    id text NOT NULL,
    customer_id text NOT NULL,
    instrument_id text,
    scope text NOT NULL,
    text_version text NOT NULL,
    channel text NOT NULL,
    subscription_id text,
    granted_at timestamp with time zone DEFAULT now() NOT NULL,
    revoked_at timestamp with time zone,
    CONSTRAINT payment_consents_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT payment_consents_customer_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id),
    CONSTRAINT payment_consents_scope_check CHECK ((scope = ANY (ARRAY['on_session'::text, 'off_session'::text]))),
    CONSTRAINT payment_consents_version_check CHECK (((char_length(text_version) >= 1) AND (char_length(text_version) <= 50)))
);

ALTER TABLE ONLY public.payment_consents FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_consents_instrument ON public.payment_consents USING btree (tenant, instrument_id);

-- The subscription terms of a product (the product is the plan; price and tax stay with the catalog):
-- interval, trial days, the dunning retry schedule in days and what happens after the last retry.
CREATE TABLE public.payment_subscription_plans (
    tenant text NOT NULL,
    product_id text NOT NULL,
    interval_unit text NOT NULL,
    interval_count integer DEFAULT 1 NOT NULL,
    trial_days integer DEFAULT 0 NOT NULL,
    retry_days integer[] DEFAULT ARRAY[1, 3, 5, 7] NOT NULL,
    final_status text DEFAULT 'cancelled'::text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscription_plans_pkey PRIMARY KEY (tenant, product_id),
    CONSTRAINT payment_subscription_plans_interval_check CHECK (((interval_unit = ANY (ARRAY['day'::text, 'week'::text, 'month'::text, 'year'::text])) AND (interval_count >= 1) AND (interval_count <= 36))),
    CONSTRAINT payment_subscription_plans_trial_check CHECK (((trial_days >= 0) AND (trial_days <= 365))),
    CONSTRAINT payment_subscription_plans_retry_check CHECK (((cardinality(retry_days) <= 8) AND (0 < ALL (retry_days)) AND (31 >= ALL (retry_days)))),
    CONSTRAINT payment_subscription_plans_final_check CHECK ((final_status = ANY (ARRAY['cancelled'::text, 'unpaid'::text])))
);

ALTER TABLE ONLY public.payment_subscription_plans FORCE ROW LEVEL SECURITY;

-- A customer's subscription. The core owns the schedule: the plan (interval, trial, price and the
-- renewal line snapshot) is frozen at signup; each cycle is charged off-session through the
-- provider of the saved instrument.
CREATE TABLE public.payment_subscriptions (
    tenant text NOT NULL,
    id text NOT NULL,
    customer_id text NOT NULL,
    instrument_id text NOT NULL,
    consent_id text NOT NULL,
    initial_order_id text NOT NULL,
    initial_attempt_id text NOT NULL,
    product_id text NOT NULL,
    plan jsonb NOT NULL,
    status text DEFAULT 'active'::text NOT NULL,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    interval_unit text NOT NULL,
    interval_count integer NOT NULL,
    current_period_start timestamp with time zone NOT NULL,
    current_period_end timestamp with time zone NOT NULL,
    trial_end timestamp with time zone,
    cancel_at_period_end boolean DEFAULT false NOT NULL,
    paused_at timestamp with time zone,
    resume_at timestamp with time zone,
    cancelled_at timestamp with time zone,
    sequence integer DEFAULT 1 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscriptions_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT payment_subscriptions_customer_fkey FOREIGN KEY (tenant, customer_id) REFERENCES public.customers(tenant, id),
    CONSTRAINT payment_subscriptions_instrument_fkey FOREIGN KEY (tenant, instrument_id) REFERENCES public.payment_instruments(tenant, id),
    CONSTRAINT payment_subscriptions_consent_fkey FOREIGN KEY (tenant, consent_id) REFERENCES public.payment_consents(tenant, id),
    CONSTRAINT payment_subscriptions_initial_key UNIQUE (tenant, initial_attempt_id),
    CONSTRAINT payment_subscriptions_status_check CHECK ((status = ANY (ARRAY['trialing'::text, 'active'::text, 'past_due'::text, 'action_required'::text, 'paused'::text, 'cancelled'::text, 'unpaid'::text]))),
    CONSTRAINT payment_subscriptions_interval_check CHECK (((interval_unit = ANY (ARRAY['day'::text, 'week'::text, 'month'::text, 'year'::text])) AND (interval_count >= 1) AND (interval_count <= 36))),
    CONSTRAINT payment_subscriptions_money_check CHECK (((amount_minor > 0) AND (currency ~ '^[A-Z]{3}$'::text))),
    CONSTRAINT payment_subscriptions_period_check CHECK ((current_period_end > current_period_start))
);

ALTER TABLE ONLY public.payment_subscriptions FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_subscriptions_customer ON public.payment_subscriptions USING btree (tenant, customer_id, created_at);

CREATE INDEX payment_subscriptions_due ON public.payment_subscriptions USING btree (current_period_end) WHERE (status = ANY (ARRAY['trialing'::text, 'active'::text, 'paused'::text]));

-- One billing cycle of a subscription: its renewal order, its payment attempts and the dunning
-- schedule. `sequence` is unique per subscription, so a cycle is charged at most once.
CREATE TABLE public.payment_subscription_cycles (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    sequence integer NOT NULL,
    period_start timestamp with time zone NOT NULL,
    period_end timestamp with time zone NOT NULL,
    amount_minor bigint NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    order_id text,
    attempt_id text,
    attempts integer DEFAULT 0 NOT NULL,
    next_retry_at timestamp with time zone,
    decline_code text,
    action_url text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_subscription_cycles_pkey PRIMARY KEY (tenant, subscription_id, sequence),
    CONSTRAINT payment_subscription_cycles_subscription_fkey FOREIGN KEY (tenant, subscription_id) REFERENCES public.payment_subscriptions(tenant, id),
    CONSTRAINT payment_subscription_cycles_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'charging'::text, 'paid'::text, 'retrying'::text, 'action_required'::text, 'failed'::text, 'void'::text]))),
    CONSTRAINT payment_subscription_cycles_money_check CHECK ((amount_minor >= 0))
);

ALTER TABLE ONLY public.payment_subscription_cycles FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_subscription_cycles_retry ON public.payment_subscription_cycles USING btree (next_retry_at) WHERE (status = 'retrying'::text);

CREATE INDEX payment_subscription_cycles_attempt ON public.payment_subscription_cycles USING btree (tenant, attempt_id);

-- A card reader registered at the provider account of a POS channel. The provider owns the device;
-- this row is the shop's view of it (label, last reported status).
CREATE TABLE public.payment_terminal_readers (
    tenant text NOT NULL,
    id text NOT NULL,
    provider text NOT NULL,
    adapter_version text NOT NULL,
    environment text NOT NULL,
    account_ref text NOT NULL,
    channel text NOT NULL,
    reader_ref text NOT NULL,
    label text NOT NULL,
    device_type text NOT NULL,
    status text DEFAULT 'offline'::text NOT NULL,
    serial_number text,
    removed_at timestamp with time zone,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_terminal_readers_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT payment_terminal_readers_reader_key UNIQUE (provider, environment, account_ref, reader_ref),
    CONSTRAINT payment_terminal_readers_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id),
    CONSTRAINT payment_terminal_readers_status_check CHECK ((status = ANY (ARRAY['online'::text, 'offline'::text]))),
    CONSTRAINT payment_terminal_readers_label_check CHECK (((char_length(label) >= 1) AND (char_length(label) <= 100)))
);

ALTER TABLE ONLY public.payment_terminal_readers FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_terminal_readers_channel ON public.payment_terminal_readers USING btree (tenant, channel) WHERE (removed_at IS NULL);

CREATE POLICY authenticated_scope ON public.payment_disputes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_consents AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscription_plans AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscriptions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_subscription_cycles AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY authenticated_scope ON public.payment_terminal_readers AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.payment_disputes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_consents USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscription_plans USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscriptions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_subscription_cycles USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE POLICY core_tenant_scope ON public.payment_terminal_readers USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.payment_disputes ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_consents ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscription_plans ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscriptions ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_subscription_cycles ENABLE ROW LEVEL SECURITY;

ALTER TABLE public.payment_terminal_readers ENABLE ROW LEVEL SECURITY;
