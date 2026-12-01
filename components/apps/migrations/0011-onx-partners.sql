-- onX partner connections (expand). An onX partner (an OMS, a fulfilment provider, a back office or
-- another selling channel) calls the shop's onX MCP server with its own scoped integration key. The
-- partner row binds that key (by its digest) to what the partner may do, the marketplace sales
-- channel its captured orders enter, and the order events it subscribed to.
-- onx_deliveries is the partner's durable event queue: the existing `apps` outbox lane inserts one
-- row per subscribed event in its own transaction, so a replayed lane run cannot queue twice.
-- onx_receipts holds the first response to each partner request key, so a retried write returns the
-- stored result instead of repeating it.
-- The previous release never reads these tables. Contract: none.
CREATE TABLE public.onx_partners (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    capabilities jsonb NOT NULL,
    events jsonb DEFAULT '[]'::jsonb NOT NULL,
    sales_channel_id text,
    locale text,
    key_id text NOT NULL,
    credential_digest text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT onx_partners_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT onx_partners_digest_key UNIQUE (credential_digest),
    CONSTRAINT onx_partners_name_check CHECK (char_length(name) BETWEEN 1 AND 100),
    CONSTRAINT onx_partners_capabilities_check CHECK (jsonb_typeof(capabilities) = 'array'),
    CONSTRAINT onx_partners_events_check CHECK (jsonb_typeof(events) = 'array'),
    CONSTRAINT onx_partners_revision_check CHECK (revision >= 1),
    CONSTRAINT onx_partners_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id),
    CONSTRAINT onx_partners_channel_fkey FOREIGN KEY (tenant, sales_channel_id) REFERENCES public.sales_channels(tenant, id)
);
ALTER TABLE ONLY public.onx_partners FORCE ROW LEVEL SECURITY;
ALTER TABLE public.onx_partners ENABLE ROW LEVEL SECURITY;
CREATE POLICY onx_partner_scope ON public.onx_partners USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));
CREATE POLICY authenticated_scope ON public.onx_partners AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE TABLE public.onx_deliveries (
    tenant text NOT NULL,
    partner_id text NOT NULL,
    event_id bigint NOT NULL,
    type text NOT NULL,
    order_id text,
    state text DEFAULT 'pending'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    delivered_at timestamp with time zone,
    acknowledged_at timestamp with time zone,
    CONSTRAINT onx_deliveries_pkey PRIMARY KEY (tenant, partner_id, event_id),
    CONSTRAINT onx_deliveries_state_check CHECK (state = ANY (ARRAY['pending'::text, 'delivered'::text, 'acknowledged'::text])),
    CONSTRAINT onx_deliveries_attempts_check CHECK (attempts >= 0),
    CONSTRAINT onx_deliveries_partner_fkey FOREIGN KEY (tenant, partner_id) REFERENCES public.onx_partners(tenant, id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.onx_deliveries FORCE ROW LEVEL SECURITY;
ALTER TABLE public.onx_deliveries ENABLE ROW LEVEL SECURITY;
CREATE POLICY onx_delivery_scope ON public.onx_deliveries USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));
CREATE POLICY authenticated_scope ON public.onx_deliveries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE INDEX onx_deliveries_open ON public.onx_deliveries USING btree (tenant, partner_id, event_id) WHERE (state <> 'acknowledged'::text);

CREATE TABLE public.onx_receipts (
    tenant text NOT NULL,
    partner_id text NOT NULL,
    tool text NOT NULL,
    request_key text NOT NULL,
    fingerprint text NOT NULL,
    response jsonb NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT onx_receipts_pkey PRIMARY KEY (tenant, partner_id, tool, request_key),
    CONSTRAINT onx_receipts_key_check CHECK (char_length(request_key) BETWEEN 1 AND 200),
    CONSTRAINT onx_receipts_partner_fkey FOREIGN KEY (tenant, partner_id) REFERENCES public.onx_partners(tenant, id) ON DELETE CASCADE
);
ALTER TABLE ONLY public.onx_receipts FORCE ROW LEVEL SECURITY;
ALTER TABLE public.onx_receipts ENABLE ROW LEVEL SECURITY;
CREATE POLICY onx_receipt_scope ON public.onx_receipts USING ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))) WITH CHECK ((tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)));
CREATE POLICY authenticated_scope ON public.onx_receipts AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
