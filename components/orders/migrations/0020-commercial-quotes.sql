-- Immutable releases and actor-scoped acceptance receipts. Old rows keep NULL locks.
-- Compatibility: existing inserts omit the nullable lock and never access the new tables.
ALTER TABLE public.business_model_definitions ADD COLUMN model_lock jsonb;

CREATE TABLE public.business_model_offers (
    tenant text NOT NULL,
    offer_id text NOT NULL,
    version bigint NOT NULL CHECK (version > 0),
    model_id text NOT NULL,
    model_version text NOT NULL,
    digest text NOT NULL,
    terms jsonb NOT NULL,
    PRIMARY KEY (tenant, offer_id, version),
    FOREIGN KEY (tenant, model_id, model_version)
        REFERENCES public.business_model_definitions(tenant, model_id, version)
);

CREATE TABLE public.business_model_quotes (
    tenant text NOT NULL,
    quote_id text NOT NULL,
    offer_id text NOT NULL,
    offer_version bigint NOT NULL,
    actor text NOT NULL,
    expires_at bigint NOT NULL,
    digest text NOT NULL,
    terms jsonb NOT NULL,
    PRIMARY KEY (tenant, quote_id),
    FOREIGN KEY (tenant, offer_id, offer_version)
        REFERENCES public.business_model_offers(tenant, offer_id, version)
);

CREATE TABLE public.business_model_acceptances (
    tenant text NOT NULL,
    quote_id text NOT NULL,
    agreement_id text NOT NULL,
    actor text NOT NULL,
    replay_key text NOT NULL,
    receipt jsonb NOT NULL,
    accepted_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant, quote_id),
    UNIQUE (tenant, actor, replay_key),
    UNIQUE (tenant, agreement_id),
    FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.business_model_agreements(tenant, agreement_id),
    FOREIGN KEY (tenant, quote_id)
        REFERENCES public.business_model_quotes(tenant, quote_id)
);

ALTER TABLE ONLY public.business_model_offers FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_offers ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_model_offers AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_model_offers USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.business_model_quotes FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_quotes ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_model_quotes AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_model_quotes USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.business_model_acceptances FORCE ROW LEVEL SECURITY;

ALTER TABLE public.business_model_acceptances ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.business_model_acceptances AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.business_model_acceptances USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
