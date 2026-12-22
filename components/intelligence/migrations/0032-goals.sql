-- Goals with limits, a budget in the kernel and a deadline (expand, V5 AUT3).
--
-- * `intelligence_goals` keeps the structured goal of a merchant. Its budget is a mandate of the
--   kernel; the row holds only the id of that mandate, so there is one sum and one place that
--   refuses. A goal does not change after it was stated: it is closed and replaced.
-- * An experiment may belong to a goal. `course` records what happened to it beside the
--   preregistered design and the readout: a broken limit, a publication with the state before it,
--   a restored or kept layout and a refused publication.
-- * `intelligence_order_payment` is the one definition of "this order was paid" for limits, readouts and
--   signals: a live payment of a provider, or in a private sandbox, where no provider is called, the
--   simulated payment of the order itself.
-- * `watch_until` is set while a published layout is watched and cleared when the watch ends.
-- Compatibility: the previous release never reads the new columns and keeps running experiments
-- without a goal. It does not check limits, so it neither stops an experiment nor ends a watch;
-- the next worker of this release does both. Contract: none.
CREATE TABLE IF NOT EXISTS public.intelligence_goals (
    tenant text NOT NULL,
    id text NOT NULL,
    channel text NOT NULL,
    data jsonb NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    state text NOT NULL,
    mandate_id text NOT NULL,
    actor text NOT NULL,
    ends_at timestamp with time zone NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    closed_at timestamp with time zone,
    CONSTRAINT intelligence_goals_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT intelligence_goals_state_check CHECK ((state = ANY (ARRAY['open'::text, 'closed'::text]))),
    CONSTRAINT intelligence_goals_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id),
    CONSTRAINT intelligence_goals_tenant_channel_fkey FOREIGN KEY (tenant, channel) REFERENCES public.sales_channels(tenant, id)
);

ALTER TABLE public.intelligence_goals ENABLE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.intelligence_goals FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.intelligence_goals;
CREATE POLICY authenticated_scope ON public.intelligence_goals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.intelligence_goals;
CREATE POLICY core_tenant_scope ON public.intelligence_goals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE public.intelligence_experiments ADD COLUMN IF NOT EXISTS goal_id text;
ALTER TABLE public.intelligence_experiments ADD COLUMN IF NOT EXISTS course jsonb DEFAULT '{}'::jsonb NOT NULL;
ALTER TABLE public.intelligence_experiments ADD COLUMN IF NOT EXISTS watch_until timestamp with time zone;

ALTER TABLE public.intelligence_experiments DROP CONSTRAINT IF EXISTS intelligence_experiments_goal_fkey;
ALTER TABLE public.intelligence_experiments
    ADD CONSTRAINT intelligence_experiments_goal_fkey FOREIGN KEY (tenant, goal_id) REFERENCES public.intelligence_goals(tenant, id);

CREATE INDEX IF NOT EXISTS intelligence_experiment_watch ON public.intelligence_experiments USING btree (watch_until) WHERE (watch_until IS NOT NULL);
CREATE INDEX IF NOT EXISTS intelligence_experiment_goal ON public.intelligence_experiments USING btree (tenant, goal_id) WHERE (goal_id IS NOT NULL);

CREATE OR REPLACE FUNCTION public.intelligence_order_payment(shop text, placed text, simulated boolean)
RETURNS TABLE(currency text, captured_minor bigint, refunded_minor bigint, closed boolean, confirmed_at timestamp with time zone)
LANGUAGE sql STABLE AS $$
 SELECT p.currency,
  CASE WHEN p.capture_id IS NOT NULL AND p.state IN ('captured','captured_late','partially_captured','partially_refunded','refunded')
   THEN coalesce((p.provider_context->>'capturedAmountMinor')::bigint,p.amount_minor) END,
  p.refunded_minor, p.capture_id IS NULL AND p.state IN ('cancelled','expired'), p.capture_confirmed_at
 FROM public.payment_attempts p WHERE NOT simulated AND p.tenant=shop AND p.order_id=placed AND p.environment='live'
 UNION ALL
 SELECT o.data->'money'->'currency'->>'code',
  CASE WHEN o.data->'payment'->>'state' IN ('authorized','paid') THEN (o.data->'money'->>'minor')::bigint END,
  0, o.data->'payment'->>'state'='cancelled', o.created_at
 FROM public.orders o WHERE simulated AND o.tenant=shop AND o.id=placed
$$;
