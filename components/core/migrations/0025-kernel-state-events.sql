-- veyndo:no-transaction
-- Expand migration 0025 (core): append-only history of every mutable microkernel row, so the state can be
-- rebuilt from events, attestations and ledger entries and compared with the stored rows (V5 A1).
--
-- * The kernel store writes the events itself, next to each state change. There is deliberately no trigger that
--   copies rows: a row changed past the kernel then differs from its history instead of rewriting it.
-- * The first event of an entity carries the complete row, later ones only the columns that may change.
-- * A migration that adds a column to one of these tables must append events with the new value, or replay
--   reports the column as a difference.
-- * The table and its rights are one step. Then every table the shop writes is touched in a step of its own, so a purchase
--   never waits for more than one of them, and the opening events are written in batches of 5000 rows without a lock.
-- * Compatibility: the previous release neither reads nor writes the new table. Rows it writes while both
--   releases serve lack an event until their next change; replay lists them as missing history.
CREATE TABLE IF NOT EXISTS public.kernel_state_events (
    tenant text NOT NULL,
    seq bigint GENERATED ALWAYS AS IDENTITY,
    entity_kind text NOT NULL,
    entity_id text NOT NULL,
    agreement_id text,
    event_type text NOT NULL,
    payload jsonb NOT NULL,
    recorded_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_state_events_pkey PRIMARY KEY (tenant, seq),
    CONSTRAINT kernel_state_events_kind_chk CHECK (entity_kind IN (
        'principal', 'mandate', 'resource_pool', 'allocation', 'evaluator', 'model_lock', 'offer',
        'quote', 'agreement', 'amendment', 'obligation', 'ledger_account', 'effect', 'meter_period'
    )),
    CONSTRAINT kernel_state_events_payload_chk CHECK (jsonb_typeof(payload) = 'object')
);

CREATE INDEX IF NOT EXISTS kernel_state_events_entity_idx
    ON public.kernel_state_events (tenant, entity_kind, entity_id, seq);
CREATE INDEX IF NOT EXISTS kernel_state_events_agreement_idx
    ON public.kernel_state_events (tenant, agreement_id, entity_kind, entity_id)
    WHERE agreement_id IS NOT NULL;

ALTER TABLE ONLY public.kernel_state_events FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_state_events ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS authenticated_scope ON public.kernel_state_events;
CREATE POLICY authenticated_scope ON public.kernel_state_events AS RESTRICTIVE
    USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))
    WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.kernel_state_events;
CREATE POLICY core_tenant_scope ON public.kernel_state_events
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

CREATE OR REPLACE FUNCTION public.kernel_guard_meter_reading()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND NEW.period_closed AND NOT OLD.period_closed
       AND to_jsonb(NEW) - 'period_closed' = to_jsonb(OLD) - 'period_closed' THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'UPDATE' AND to_jsonb(NEW) = to_jsonb(OLD) THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'kernel meter readings are immutable; only an open period may close'
        USING ERRCODE = 'check_violation';
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_state_events_immutable ON public.kernel_state_events;
CREATE TRIGGER trg_kernel_state_events_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_state_events
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();
-- veyndo:step
-- Evidence that does not settle its obligation (a revocation, a damage report) is an attestation too.
ALTER TABLE public.kernel_attestations
    ADD COLUMN IF NOT EXISTS satisfies boolean DEFAULT true NOT NULL;
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_attestations_obligation_idx ON public.kernel_attestations USING btree (tenant, agreement_id, obligation_id);
-- veyndo:step
-- Facts that replay reads back are immutable: events, graph edges, and readings except their one-way close.
DROP TRIGGER IF EXISTS trg_kernel_obligation_edges_immutable ON public.kernel_obligation_edges;
CREATE TRIGGER trg_kernel_obligation_edges_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_obligation_edges
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();
-- veyndo:step
DROP TRIGGER IF EXISTS trg_kernel_meter_readings_guard ON public.kernel_meter_readings;
CREATE TRIGGER trg_kernel_meter_readings_guard
    BEFORE UPDATE OR DELETE ON public.kernel_meter_readings
    FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_meter_reading();
-- veyndo:step
-- State that existed before the history gets one opening event per row; a second run adds nothing.
DO $$
DECLARE
    source text[];
    shop text;
    entity text;
BEGIN
    FOREACH source SLICE 1 IN ARRAY ARRAY[
        ['principal', 'kernel_principals', 'NULL::text'], ['mandate', 'kernel_mandates', 'NULL::text'],
        ['resource_pool', 'kernel_resource_pools', 'NULL::text'], ['allocation', 'kernel_allocations', 't.agreement_id'],
        ['evaluator', 'kernel_evaluator_registry', 'NULL::text'], ['model_lock', 'kernel_model_locks', 'NULL::text'],
        ['offer', 'kernel_offers', 'NULL::text'], ['quote', 'kernel_quotes', 'NULL::text'],
        ['agreement', 'kernel_agreements', 't.id'], ['amendment', 'kernel_amendments', 't.agreement_id'],
        ['obligation', 'kernel_obligations', 't.agreement_id'], ['ledger_account', 'kernel_ledger_accounts', 't.agreement_id'],
        ['effect', 'kernel_outbox_effects', 't.agreement_id']]
    LOOP
        shop := '';
        entity := '';
        LOOP
            EXECUTE format('WITH batch AS MATERIALIZED (
                    SELECT t.tenant, t.id, %s AS agreement_id, to_jsonb(t) AS payload FROM public.%I t
                    WHERE (t.tenant, t.id) > ($1, $2) ORDER BY t.tenant, t.id LIMIT 5000),
                opened AS (
                    INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, payload)
                    SELECT b.tenant, $3, b.id, b.agreement_id, ''baseline'', b.payload FROM batch b
                    WHERE NOT EXISTS (SELECT 1 FROM public.kernel_state_events e
                        WHERE e.tenant = b.tenant AND e.entity_kind = $3 AND e.entity_id = b.id))
                SELECT b.tenant, b.id FROM batch b ORDER BY b.tenant DESC, b.id DESC LIMIT 1', source[3], source[2])
            INTO shop, entity USING shop, entity, source[1];
            COMMIT;
            EXIT WHEN shop IS NULL;
        END LOOP;
    END LOOP;
END
$$;
-- veyndo:step
INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, payload)
SELECT s.tenant, 'meter_period', s.agreement_id || '|' || s.period_key, s.agreement_id, 'baseline', s.payload
FROM (
    SELECT m.tenant, m.agreement_id, m.period_key,
           jsonb_build_object('agreement_id', m.agreement_id, 'period_key', m.period_key,
                              'quantity', SUM(m.quantity)::bigint, 'readings', count(*)::bigint) AS payload
    FROM public.kernel_meter_readings m GROUP BY m.tenant, m.agreement_id, m.period_key HAVING bool_or(m.period_closed)
) AS s
WHERE NOT EXISTS (
    SELECT 1 FROM public.kernel_state_events e
    WHERE e.tenant = s.tenant AND e.entity_kind = 'meter_period' AND e.entity_id = s.agreement_id || '|' || s.period_key
);
