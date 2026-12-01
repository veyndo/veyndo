-- Fraud and risk (expand): the shop's risk policy (enabled, risk provider apps, score thresholds,
-- the safe default when a provider fails, and Rule Builder rules), and one risk assessment per
-- payment attempt: the signals snapshot taken at checkout, every source's verdict, the combined
-- score and decision, the merchant review, the guarantee a provider gave, and what the dispute
-- outcome taught. Velocity keys are digests or verified identifiers, never raw contact data.
-- New tables only; the previous release never reads them. Forced row security with the tenant column.
CREATE TABLE public.payment_risk_policies (
    tenant text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_by text,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_risk_policies_pkey PRIMARY KEY (tenant),
    CONSTRAINT payment_risk_policies_data_check CHECK (jsonb_typeof(data) = 'object' AND octet_length(data::text) <= 65536)
);

ALTER TABLE ONLY public.payment_risk_policies FORCE ROW LEVEL SECURITY;

CREATE TABLE public.payment_risk_assessments (
    tenant text NOT NULL,
    id text NOT NULL,
    attempt_id text NOT NULL,
    order_id text NOT NULL,
    status text DEFAULT 'pending'::text NOT NULL,
    decision text,
    review text,
    action text,
    score smallint,
    reasons jsonb DEFAULT '[]'::jsonb NOT NULL,
    signals jsonb DEFAULT '{}'::jsonb NOT NULL,
    sources jsonb DEFAULT '[]'::jsonb NOT NULL,
    guarantee jsonb,
    outcome text,
    claim jsonb,
    amount_minor bigint NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    agent_key text,
    instrument_key text,
    customer_key text,
    held_operation text,
    revision bigint DEFAULT 1 NOT NULL,
    decided_by text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    decided_at timestamp with time zone,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT payment_risk_assessments_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT payment_risk_assessments_attempt_key UNIQUE (tenant, attempt_id),
    CONSTRAINT payment_risk_assessments_attempt_fkey FOREIGN KEY (tenant, attempt_id) REFERENCES public.payment_attempts(tenant, id),
    CONSTRAINT payment_risk_assessments_status_check CHECK ((status = ANY (ARRAY['pending'::text, 'decided'::text]))),
    CONSTRAINT payment_risk_assessments_decision_check CHECK ((decision IS NULL OR decision = ANY (ARRAY['approve'::text, 'review'::text, 'decline'::text]))),
    CONSTRAINT payment_risk_assessments_review_check CHECK ((review IS NULL OR review = ANY (ARRAY['open'::text, 'approved'::text, 'declined'::text]))),
    CONSTRAINT payment_risk_assessments_action_check CHECK ((action IS NULL OR action = ANY (ARRAY['proceed'::text, 'hold'::text, 'cancel'::text, 'void'::text, 'refund'::text, 'none'::text]))),
    CONSTRAINT payment_risk_assessments_outcome_check CHECK ((outcome IS NULL OR outcome = ANY (ARRAY['fraud_warning'::text, 'chargeback'::text, 'chargeback_won'::text, 'chargeback_lost'::text]))),
    CONSTRAINT payment_risk_assessments_held_check CHECK ((held_operation IS NULL OR held_operation = ANY (ARRAY['capture'::text, 'authorize'::text]))),
    CONSTRAINT payment_risk_assessments_score_check CHECK ((score IS NULL OR (score >= 0 AND score <= 100))),
    CONSTRAINT payment_risk_assessments_amount_check CHECK ((amount_minor > 0)),
    CONSTRAINT payment_risk_assessments_currency_check CHECK ((currency ~ '^[A-Z]{3}$'::text)),
    CONSTRAINT payment_risk_assessments_bounded_check CHECK (COALESCE(char_length(agent_key), 0) <= 220 AND COALESCE(char_length(instrument_key), 0) <= 220 AND COALESCE(char_length(customer_key), 0) <= 220 AND jsonb_typeof(reasons) = 'array' AND jsonb_array_length(reasons) <= 64 AND jsonb_typeof(sources) = 'array' AND jsonb_array_length(sources) <= 16 AND octet_length(signals::text) <= 16384)
);

ALTER TABLE ONLY public.payment_risk_assessments FORCE ROW LEVEL SECURITY;

CREATE INDEX payment_risk_assessments_recent ON public.payment_risk_assessments USING btree (tenant, created_at DESC);

CREATE INDEX payment_risk_assessments_open ON public.payment_risk_assessments USING btree (tenant, created_at) WHERE (review = 'open'::text);

CREATE INDEX payment_risk_assessments_agent ON public.payment_risk_assessments USING btree (tenant, agent_key, created_at) WHERE (agent_key IS NOT NULL);

CREATE INDEX payment_risk_assessments_instrument ON public.payment_risk_assessments USING btree (tenant, instrument_key, created_at) WHERE (instrument_key IS NOT NULL);

CREATE INDEX payment_risk_assessments_customer ON public.payment_risk_assessments USING btree (tenant, customer_key, created_at) WHERE (customer_key IS NOT NULL);

CREATE POLICY authenticated_scope ON public.payment_risk_policies AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.payment_risk_policies USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.payment_risk_policies ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.payment_risk_assessments AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.payment_risk_assessments USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.payment_risk_assessments ENABLE ROW LEVEL SECURITY;
