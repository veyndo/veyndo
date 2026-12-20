-- Currency-scoped multi-provider settlement splits and payout release tracking (C08, C09).
-- Compatibility: new table only; the previous release neither reads nor writes it.
CREATE TABLE public.order_settlement_splits (
    tenant text NOT NULL,
    order_id text NOT NULL,
    currency text NOT NULL,
    currency_scale smallint NOT NULL,
    gross_minor bigint NOT NULL,
    shares jsonb NOT NULL,
    released_parties jsonb DEFAULT '[]'::jsonb NOT NULL,
    refunded_minor bigint DEFAULT 0 NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT order_settlement_splits_gross_check CHECK ((gross_minor >= 0))
);

ALTER TABLE ONLY public.order_settlement_splits ADD CONSTRAINT order_settlement_splits_pkey PRIMARY KEY (tenant, order_id);

ALTER TABLE ONLY public.order_settlement_splits FORCE ROW LEVEL SECURITY;

ALTER TABLE public.order_settlement_splits ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.order_settlement_splits AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.order_settlement_splits USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
