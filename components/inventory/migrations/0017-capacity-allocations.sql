-- Divisible time-window capacity pools and allocations (B03).
-- Compatibility: new tables only; the previous release neither reads nor writes them.
CREATE TABLE public.capacity_pools (
    tenant text NOT NULL,
    resource_key text NOT NULL,
    total_capacity integer NOT NULL,
    unit text DEFAULT 'unit'::text NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT capacity_pools_capacity_check CHECK ((total_capacity > 0))
);

ALTER TABLE ONLY public.capacity_pools ADD CONSTRAINT capacity_pools_pkey PRIMARY KEY (tenant, resource_key);

ALTER TABLE ONLY public.capacity_pools FORCE ROW LEVEL SECURITY;

ALTER TABLE public.capacity_pools ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.capacity_pools AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.capacity_pools USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE TABLE public.capacity_allocations (
    tenant text NOT NULL,
    id text NOT NULL,
    resource_key text NOT NULL,
    order_id text,
    starts_at bigint NOT NULL,
    ends_at bigint NOT NULL,
    quantity integer NOT NULL,
    state text NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT capacity_allocations_quantity_check CHECK ((quantity > 0)),
    CONSTRAINT capacity_allocations_state_check CHECK ((state = ANY (ARRAY['tentative'::text, 'committed'::text, 'consumed'::text, 'released'::text]))),
    CONSTRAINT capacity_allocations_window_check CHECK ((ends_at > starts_at))
);

ALTER TABLE ONLY public.capacity_allocations ADD CONSTRAINT capacity_allocations_pkey PRIMARY KEY (tenant, id);

CREATE INDEX capacity_allocations_lookup ON public.capacity_allocations USING btree (tenant, resource_key, state, starts_at, ends_at);

ALTER TABLE ONLY public.capacity_allocations FORCE ROW LEVEL SECURITY;

ALTER TABLE public.capacity_allocations ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.capacity_allocations AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.capacity_allocations USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
