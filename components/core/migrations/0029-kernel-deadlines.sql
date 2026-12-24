-- veyndo:no-transaction
-- Expand migration 0029 (core): what time makes due, and committed changes of agreements as shop events.
--
-- * `kernel_obligations.overdue_at` is the moment the shop noticed that a due obligation was not fulfilled.
-- * `kernel_state_events.actor` names who made a change: a principal, or `shop:worker` for what the shop does by itself
--   because its time had come. Empty for a change whose actor was not recorded.
-- * `kernel_billing_schedule` holds, per agreement whose terms state a billing interval, the next period to close. It is
--   a plan and no fact: terms and closed periods stay the source, so it has no history of its own.
-- * Committed changes of agreements, obligations and metered periods reach the outbox in the transaction that makes them,
--   whoever makes them: checkout, Studio, an agent or the worker. The history row is the one place all of them pass.
--   `veyndo.kernel_events = off` keeps a transaction from announcing what an order had already done before its
--   agreement was opened.
-- * Compatibility: the previous release neither reads nor writes the new columns and the table. Changes it makes while
--   both serve reach the outbox too, because the trigger belongs to the table.
ALTER TABLE public.kernel_obligations ADD COLUMN IF NOT EXISTS overdue_at timestamp with time zone;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_obligations_deadline_idx ON public.kernel_obligations USING btree (tenant, due_at) WHERE state = 'ready' AND due_at IS NOT NULL AND overdue_at IS NULL;
-- veyndo:step
ALTER TABLE public.kernel_state_events ADD COLUMN IF NOT EXISTS actor text;

CREATE TABLE IF NOT EXISTS public.kernel_billing_schedule (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    period_key text NOT NULL,
    close_at timestamp with time zone NOT NULL,
    available_at timestamp with time zone NOT NULL,
    attempts integer DEFAULT 0 NOT NULL,
    last_error text,
    CONSTRAINT kernel_billing_schedule_pkey PRIMARY KEY (tenant, agreement_id),
    CONSTRAINT kernel_billing_schedule_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id),
    CONSTRAINT kernel_billing_schedule_attempts_chk CHECK (attempts >= 0)
);
CREATE INDEX IF NOT EXISTS kernel_billing_schedule_turn_idx
    ON public.kernel_billing_schedule (tenant, available_at);

ALTER TABLE ONLY public.kernel_billing_schedule FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_billing_schedule ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS authenticated_scope ON public.kernel_billing_schedule;
CREATE POLICY authenticated_scope ON public.kernel_billing_schedule AS RESTRICTIVE
    USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))
    WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.kernel_billing_schedule;
CREATE POLICY core_tenant_scope ON public.kernel_billing_schedule
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE OR REPLACE FUNCTION public.publish_kernel_event()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    agreed record;
    about jsonb;
BEGIN
    IF current_setting('veyndo.kernel_events', true) = 'off' THEN
        RETURN NULL;
    END IF;
    SELECT a.idempotency_key, a.model_lock_id INTO agreed
    FROM public.kernel_agreements a WHERE a.tenant = NEW.tenant AND a.id = NEW.agreement_id;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    -- An agreement the merchant bound directly belongs to no order.
    about := jsonb_build_object('agreementId', NEW.agreement_id,
        'orderId', substring(agreed.idempotency_key FROM '^checkout:order:(.+)$'));
    IF NEW.event_type = 'agreement.committed' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'agreement.committed', about || jsonb_build_object(
            'modelId', split_part(agreed.model_lock_id, '@', 1),
            'modelVersion', split_part(split_part(agreed.model_lock_id, '@', 2), '+', 1)));
        RETURN NULL;
    END IF;
    IF NEW.event_type = 'meter.closed' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'usage.period_closed', about || jsonb_build_object(
            'periodKey', NEW.payload->'period_key', 'units', NEW.payload->'quantity',
            'totalMinor', NEW.payload->'total_minor', 'currency', NEW.payload->'bill'->'currency',
            'closedBy', CASE WHEN NEW.actor = 'shop:worker' THEN 'shop' ELSE 'member' END));
        RETURN NULL;
    END IF;
    SELECT about || jsonb_build_object('obligationId', o.id, 'nodeKey', o.node_key, 'step', o.type_uri,
               'debtor', o.debtor_party, 'creditor', o.creditor_party,
               'dueAt', EXTRACT(EPOCH FROM o.due_at)::bigint) INTO about
    FROM public.kernel_obligations o WHERE o.tenant = NEW.tenant AND o.id = NEW.entity_id;
    IF NEW.event_type = 'obligation.satisfied' THEN
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'obligation.satisfied', about);
    ELSE
        INSERT INTO outbox(tenant,kind,data) VALUES (NEW.tenant,'obligation.overdue', about);
    END IF;
    RETURN NULL;
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_state_events_publish ON public.kernel_state_events;
CREATE TRIGGER trg_kernel_state_events_publish
    AFTER INSERT ON public.kernel_state_events
    FOR EACH ROW WHEN (NEW.event_type IN
        ('agreement.committed', 'obligation.satisfied', 'obligation.overdue', 'meter.closed'))
    EXECUTE FUNCTION public.publish_kernel_event();
