-- Standalone kernel migration 0002: append-only history of every mutable microkernel row.
-- Same objects as components/core/migrations/0025-kernel-state-events.sql, with the standalone tenant policy.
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

-- Evidence that does not settle its obligation (a revocation, a damage report) is an attestation too.
ALTER TABLE public.kernel_attestations
    ADD COLUMN IF NOT EXISTS satisfies boolean DEFAULT true NOT NULL;
CREATE INDEX IF NOT EXISTS kernel_attestations_obligation_idx
    ON public.kernel_attestations (tenant, agreement_id, obligation_id);

-- Facts that replay reads back are immutable: events, graph edges, and readings except their one-way close.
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

DROP TRIGGER IF EXISTS trg_kernel_obligation_edges_immutable ON public.kernel_obligation_edges;
CREATE TRIGGER trg_kernel_obligation_edges_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_obligation_edges
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

DROP TRIGGER IF EXISTS trg_kernel_meter_readings_guard ON public.kernel_meter_readings;
CREATE TRIGGER trg_kernel_meter_readings_guard
    BEFORE UPDATE OR DELETE ON public.kernel_meter_readings
    FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_meter_reading();

-- State that existed before the history gets one opening event per row; a second run adds nothing.
INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, agreement_id, event_type, payload)
SELECT s.tenant, s.entity_kind, s.entity_id, s.agreement_id, 'baseline', s.payload
FROM (
SELECT t.tenant, 'principal', t.id, NULL::text, to_jsonb(t) FROM public.kernel_principals t UNION ALL
SELECT t.tenant, 'mandate', t.id, NULL::text, to_jsonb(t) FROM public.kernel_mandates t UNION ALL
SELECT t.tenant, 'resource_pool', t.id, NULL::text, to_jsonb(t) FROM public.kernel_resource_pools t UNION ALL
SELECT t.tenant, 'allocation', t.id, t.agreement_id, to_jsonb(t) FROM public.kernel_allocations t UNION ALL
SELECT t.tenant, 'evaluator', t.id, NULL::text, to_jsonb(t) FROM public.kernel_evaluator_registry t UNION ALL
SELECT t.tenant, 'model_lock', t.id, NULL::text, to_jsonb(t) FROM public.kernel_model_locks t UNION ALL
SELECT t.tenant, 'offer', t.id, NULL::text, to_jsonb(t) FROM public.kernel_offers t UNION ALL
SELECT t.tenant, 'quote', t.id, NULL::text, to_jsonb(t) FROM public.kernel_quotes t UNION ALL
SELECT t.tenant, 'agreement', t.id, t.id, to_jsonb(t) FROM public.kernel_agreements t UNION ALL
SELECT t.tenant, 'amendment', t.id, t.agreement_id, to_jsonb(t) FROM public.kernel_amendments t UNION ALL
SELECT t.tenant, 'obligation', t.id, t.agreement_id, to_jsonb(t) FROM public.kernel_obligations t UNION ALL
SELECT t.tenant, 'ledger_account', t.id, t.agreement_id, to_jsonb(t) FROM public.kernel_ledger_accounts t UNION ALL
SELECT t.tenant, 'effect', t.id, t.agreement_id, to_jsonb(t) FROM public.kernel_outbox_effects t UNION ALL
SELECT m.tenant, 'meter_period', m.agreement_id || '|' || m.period_key, m.agreement_id,
       jsonb_build_object('agreement_id', m.agreement_id, 'period_key', m.period_key,
                          'quantity', SUM(m.quantity)::bigint, 'readings', count(*)::bigint)
FROM public.kernel_meter_readings m GROUP BY m.tenant, m.agreement_id, m.period_key HAVING bool_or(m.period_closed)
) AS s(tenant, entity_kind, entity_id, agreement_id, payload)
WHERE NOT EXISTS (
    SELECT 1 FROM public.kernel_state_events e
    WHERE e.tenant = s.tenant AND e.entity_kind = s.entity_kind AND e.entity_id = s.entity_id
);

ALTER TABLE public.kernel_state_events FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_state_events ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS kernel_tenant_scope ON public.kernel_state_events;
CREATE POLICY kernel_tenant_scope ON public.kernel_state_events
    USING ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')))
    WITH CHECK ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')));
