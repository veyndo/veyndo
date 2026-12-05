-- Webhook subscriptions without an app (expand, R5 extensibility). A merchant subscribes an
-- HTTPS endpoint to outbox event kinds; delivery runs on the existing path:
-- outbox `apps` lane → `webhook_deliveries` (this file) → app worker hand-off through the
-- operator-configured connector service → connector delivery queue (`connector_jobs`) → signed
-- request through the connector's pinned public egress.
-- * `webhook_subscriptions`: endpoint, kinds (exact or `prefix.*`), creator (whose current rights
--   gate every dispatch), active flag and revision. The signing secret is generated once, shown
--   once and kept only encrypted by the connector service; this table holds its fingerprint.
-- * `webhook_deliveries`: one row per subscription and outbox event, inserted by the `apps` lane
--   in its own transaction (a replayed lane run cannot queue twice). A lease fences the hand-off;
--   `handed_off` means the connector accepted the job under its stable idempotency key, whose
--   attempts, backoff, dead letter and uncertainty the connector records.
-- * The `apps` lane runs in system scope, so both policies admit `rac.system`.
-- * New tables only; the previous release never reads them. Contract: none.
CREATE TABLE IF NOT EXISTS public.webhook_subscriptions (
    tenant text NOT NULL,
    id text NOT NULL,
    name text NOT NULL,
    url text NOT NULL,
    events jsonb NOT NULL,
    created_by text NOT NULL,
    secret_fingerprint text NOT NULL,
    active boolean DEFAULT true NOT NULL,
    revision bigint DEFAULT 1 NOT NULL,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT webhook_subscriptions_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT webhook_subscriptions_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    CONSTRAINT webhook_subscriptions_name_check CHECK ((char_length(name) >= 1 AND char_length(name) <= 100)),
    CONSTRAINT webhook_subscriptions_url_check CHECK ((char_length(url) >= 8 AND char_length(url) <= 2000)),
    CONSTRAINT webhook_subscriptions_events_check CHECK ((jsonb_typeof(events) = 'array'::text)),
    CONSTRAINT webhook_subscriptions_revision_check CHECK ((revision >= 1))
);

CREATE TABLE IF NOT EXISTS public.webhook_deliveries (
    tenant text NOT NULL,
    subscription_id text NOT NULL,
    event_id bigint NOT NULL,
    kind text NOT NULL,
    state text DEFAULT 'queued'::text NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    lease_token uuid,
    lease_until timestamp with time zone,
    available_at timestamp with time zone DEFAULT now() NOT NULL,
    error text,
    created_at timestamp with time zone DEFAULT now() NOT NULL,
    handed_off_at timestamp with time zone,
    CONSTRAINT webhook_deliveries_pkey PRIMARY KEY (tenant, subscription_id, event_id),
    CONSTRAINT webhook_deliveries_subscription_fkey FOREIGN KEY (tenant, subscription_id) REFERENCES public.webhook_subscriptions(tenant, id) ON DELETE CASCADE,
    CONSTRAINT webhook_deliveries_state_check CHECK ((state = ANY (ARRAY['queued'::text, 'running'::text, 'handed_off'::text, 'skipped'::text, 'failed'::text]))),
    CONSTRAINT webhook_deliveries_attempts_check CHECK ((attempts >= 0))
);

-- The hand-offs a worker may lease, oldest first.
CREATE INDEX IF NOT EXISTS webhook_deliveries_due ON public.webhook_deliveries USING btree (available_at) WHERE (state = ANY (ARRAY['queued'::text, 'running'::text]));

-- The delivery log of one subscription, newest first.
CREATE INDEX IF NOT EXISTS webhook_deliveries_log ON public.webhook_deliveries USING btree (tenant, subscription_id, event_id DESC);

ALTER TABLE ONLY public.webhook_subscriptions FORCE ROW LEVEL SECURITY;

ALTER TABLE public.webhook_subscriptions ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.webhook_subscriptions AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.webhook_subscriptions USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

ALTER TABLE ONLY public.webhook_deliveries FORCE ROW LEVEL SECURITY;

ALTER TABLE public.webhook_deliveries ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.webhook_deliveries AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

CREATE POLICY core_tenant_scope ON public.webhook_deliveries USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
