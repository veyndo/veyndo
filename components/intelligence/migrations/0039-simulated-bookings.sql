-- The customers of a simulated year (expand). A year run of a private sandbox writes one row for every
-- fictional customer who came: what the customer wanted, what the shop answered and which records it made.
-- The figures of the run are counted from these rows and open them again.
-- * `record` is the evidence. `work` holds what the run needs to go on after a break, such as the fictional
--   customer's session and the cart under way; no answer shows it, and a finished run leaves none behind.
-- * The rows belong to their run and to the sandbox. Real customers never appear here: a run exists only in a
--   private sandbox, and its customers are numbers.
-- * New table only; the previous release never reads it. Contract: none.
CREATE TABLE IF NOT EXISTS public.simulated_bookings (
    tenant text NOT NULL,
    run_id text NOT NULL,
    number integer NOT NULL,
    record jsonb NOT NULL,
    work jsonb,
    CONSTRAINT simulated_bookings_pkey PRIMARY KEY (tenant, run_id, number),
    CONSTRAINT simulated_bookings_run_fkey FOREIGN KEY (tenant, run_id) REFERENCES public.tasks(tenant, id) ON DELETE CASCADE,
    CONSTRAINT simulated_bookings_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT simulated_bookings_number_check CHECK ((number > 0)),
    CONSTRAINT simulated_bookings_record_check CHECK ((jsonb_typeof(record) = 'object'::text))
);

ALTER TABLE ONLY public.simulated_bookings FORCE ROW LEVEL SECURITY;

ALTER TABLE public.simulated_bookings ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.simulated_bookings AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.simulated_bookings USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
