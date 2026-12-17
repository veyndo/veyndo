-- Compiled business models, version-pinned agreements, entitlements and rental handovers (N05, N06, C01, C02).
-- Compatibility: new tables only; the previous release neither reads nor writes them.
CREATE TABLE public.business_model_definitions (
    tenant text NOT NULL,
    model_id text NOT NULL,
    version text NOT NULL,
    compiled_digest text NOT NULL,
    definition jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL
);

ALTER TABLE ONLY public.business_model_definitions ADD CONSTRAINT business_model_definitions_pkey PRIMARY KEY (tenant, model_id, version);

ALTER TABLE ONLY public.business_model_definitions FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_definitions ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_model_definitions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_model_definitions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.business_model_agreements (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    model_id text NOT NULL,
    model_version text NOT NULL,
    compiled_digest text NOT NULL,
    providers jsonb DEFAULT '{}'::jsonb NOT NULL,
    obligations jsonb DEFAULT '[]'::jsonb NOT NULL,
    open_obligations bigint DEFAULT 0 NOT NULL,
    status text DEFAULT 'open'::text NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT business_model_agreements_open_check CHECK ((open_obligations >= 0)),
    CONSTRAINT business_model_agreements_status_check CHECK ((status = ANY (ARRAY['open'::text, 'settled'::text, 'cancelled'::text])))
);

ALTER TABLE ONLY public.business_model_agreements ADD CONSTRAINT business_model_agreements_pkey PRIMARY KEY (tenant, agreement_id);

ALTER TABLE ONLY public.business_model_agreements FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_agreements ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_model_agreements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_model_agreements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.order_entitlements (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    subject_id text NOT NULL,
    holder_id text NOT NULL,
    state text NOT NULL,
    valid_from bigint,
    valid_until bigint,
    max_uses bigint,
    used_count bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT order_entitlements_state_check CHECK ((state = ANY (ARRAY['pending'::text, 'active'::text, 'suspended'::text, 'revoked'::text, 'expired'::text])))
);

ALTER TABLE ONLY public.order_entitlements ADD CONSTRAINT order_entitlements_pkey PRIMARY KEY (tenant, id);

CREATE INDEX order_entitlements_holder_idx ON public.order_entitlements USING btree (tenant, holder_id);

ALTER TABLE ONLY public.order_entitlements FORCE ROW LEVEL SECURITY;

ALTER TABLE public.order_entitlements ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.order_entitlements AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.order_entitlements USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.order_rentals (
    tenant text NOT NULL,
    id text NOT NULL,
    order_id text NOT NULL,
    resource_key text NOT NULL,
    allocation_id text,
    state text NOT NULL,
    deposit_minor bigint DEFAULT 0 NOT NULL,
    deposit_captured_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT order_rentals_deposit_check CHECK (((deposit_minor >= 0) AND (deposit_captured_minor >= 0))),
    CONSTRAINT order_rentals_state_check CHECK ((state = ANY (ARRAY['reserved'::text, 'handed_over'::text, 'returned'::text, 'closed'::text, 'damaged'::text])))
);

ALTER TABLE ONLY public.order_rentals ADD CONSTRAINT order_rentals_pkey PRIMARY KEY (tenant, id);

ALTER TABLE ONLY public.order_rentals FORCE ROW LEVEL SECURITY;

ALTER TABLE public.order_rentals ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.order_rentals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.order_rentals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
