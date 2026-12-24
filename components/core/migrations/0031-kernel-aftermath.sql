-- veyndo:no-transaction
-- Expand migration 0031 (core): what the kernel needs after a purchase.
--
-- * The effects nobody knows the result of yet, for the worker that settles them with the payment records.
-- * The history stays append-only. The one change it admits puts a reference where an agreement of an earlier
--   release names its buyer in words, in the same transaction and exactly as in the rows themselves, so replay
--   still rebuilds them; and it drops the history of the principal nothing refers to any more after that.
-- * Who acted for a party that stands for several people.
-- * Compatibility: new objects and a guard with the message it had; the previous release notices none of them.
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_outbox_effects_open ON public.kernel_outbox_effects USING btree (updated_at) WHERE state IN ('dispatched', 'awaiting_reconciliation', 'unknown');
-- veyndo:step
-- The books of one agreement, read with every change of its money.
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_ledger_transactions_agreement_idx ON public.kernel_ledger_transactions USING btree (tenant, agreement_id);
-- veyndo:step
CREATE INDEX CONCURRENTLY IF NOT EXISTS kernel_ledger_entries_transaction_idx ON public.kernel_ledger_entries USING btree (tenant, transaction_id);
-- veyndo:step
-- A row or an event of a quote, an agreement or an account with the party `named` replaced by `reference`.
CREATE OR REPLACE FUNCTION public.kernel_referred(entry jsonb, party jsonb)
RETURNS jsonb
LANGUAGE sql
IMMUTABLE
AS $$
    SELECT entry
        || CASE WHEN entry->'principal_id' = party->'namedPrincipal'
            THEN jsonb_build_object('principal_id', party->'principal') ELSE '{}'::jsonb END
        || CASE WHEN entry->'holder_ref' = party->'named'
            THEN jsonb_build_object('holder_ref', party->'reference') ELSE '{}'::jsonb END
        || CASE WHEN jsonb_typeof(entry->'parties') = 'array'
            THEN jsonb_build_object('parties', (
                SELECT COALESCE(jsonb_agg(CASE WHEN one.value = party->'namedPrincipal' THEN party->'principal' ELSE one.value END ORDER BY one.position), '[]'::jsonb)
                FROM jsonb_array_elements(entry->'parties') WITH ORDINALITY AS one(value, position)))
            ELSE '{}'::jsonb END
$$;

CREATE OR REPLACE FUNCTION public.kernel_guard_state_event()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    party jsonb := NULLIF(current_setting('rac.kernel_party', true), '')::jsonb;
BEGIN
    IF party->>'named' !~ '^(company|cart|order):' THEN
        IF TG_OP = 'UPDATE' AND OLD.entity_kind IN ('quote', 'agreement', 'ledger_account')
           AND to_jsonb(NEW) - 'payload' = to_jsonb(OLD) - 'payload'
           AND NEW.payload = public.kernel_referred(OLD.payload, party) THEN
            RETURN NEW;
        END IF;
        IF TG_OP = 'DELETE' AND OLD.entity_kind = 'principal' AND OLD.entity_id = party->>'namedPrincipal'
           AND NOT EXISTS (SELECT 1 FROM public.kernel_principals p WHERE p.tenant = OLD.tenant AND p.id = OLD.entity_id) THEN
            RETURN OLD;
        END IF;
    END IF;
    RAISE EXCEPTION 'kernel table % is append-only; use reversing entries', TG_TABLE_NAME
        USING ERRCODE = 'check_violation';
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_state_events_immutable ON public.kernel_state_events;
CREATE TRIGGER trg_kernel_state_events_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_state_events
    FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_state_event();

-- Who acted for a party that stands for several people, such as an employee for their company: the person by reference,
-- once per action. It is evidence and not state, so replay does not compare it.
CREATE TABLE IF NOT EXISTS public.kernel_agreement_acts (
    tenant text NOT NULL,
    agreement_id text NOT NULL,
    verb text NOT NULL,
    reference text NOT NULL,
    principal_id text NOT NULL,
    person_ref text NOT NULL,
    acted_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_agreement_acts_pkey PRIMARY KEY (tenant, agreement_id, verb, reference),
    CONSTRAINT kernel_agreement_acts_agreement_fk FOREIGN KEY (tenant, agreement_id)
        REFERENCES public.kernel_agreements(tenant, id)
);

DROP TRIGGER IF EXISTS trg_kernel_agreement_acts_immutable ON public.kernel_agreement_acts;
CREATE TRIGGER trg_kernel_agreement_acts_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_agreement_acts
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

ALTER TABLE ONLY public.kernel_agreement_acts FORCE ROW LEVEL SECURITY;
ALTER TABLE public.kernel_agreement_acts ENABLE ROW LEVEL SECURITY;
DROP POLICY IF EXISTS authenticated_scope ON public.kernel_agreement_acts;
CREATE POLICY authenticated_scope ON public.kernel_agreement_acts AS RESTRICTIVE
    USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))))
    WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
DROP POLICY IF EXISTS core_tenant_scope ON public.kernel_agreement_acts;
CREATE POLICY core_tenant_scope ON public.kernel_agreement_acts
    USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))))
    WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
