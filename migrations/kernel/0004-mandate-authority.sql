-- Standalone kernel migration 0004: what a mandate has spent, approvals bound to one action, and the proposing side.
-- Same objects as components/core/migrations/0027-mandate-authority.sql, with the standalone tenant policy.

-- An approval belongs to one action of one mandate: the kernel computes the digest from tenant, mandate, verb,
-- subject, amount and unit. The row starts as the request of a refused action, is granted by another principal
-- and is consumed once in the transaction of that action.
CREATE TABLE IF NOT EXISTS public.kernel_mandate_approvals (
    tenant text NOT NULL,
    id text NOT NULL,
    mandate_id text NOT NULL,
    holder_principal_id text NOT NULL,
    verb text NOT NULL,
    subject text NOT NULL,
    unit text NOT NULL,
    amount_minor bigint NOT NULL,
    action_digest text NOT NULL,
    requested_at timestamp with time zone DEFAULT now() NOT NULL,
    approver_principal_id text,
    approver_mandate_id text,
    approved_at timestamp with time zone,
    approved_reference text,
    expires_at timestamp with time zone NOT NULL,
    consumed_at timestamp with time zone,
    consumed_reference text,
    CONSTRAINT kernel_mandate_approvals_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_mandate_approvals_mandate_fk FOREIGN KEY (tenant, mandate_id)
        REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_mandate_approvals_approver_fk FOREIGN KEY (tenant, approver_mandate_id)
        REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_mandate_approvals_amount_chk CHECK (amount_minor > 0),
    CONSTRAINT kernel_mandate_approvals_other_person_chk CHECK (approver_principal_id <> holder_principal_id),
    CONSTRAINT kernel_mandate_approvals_granted_chk CHECK (
        (approved_at IS NULL) = (approver_principal_id IS NULL) AND (approved_at IS NULL) = (approver_mandate_id IS NULL)
        AND (approved_at IS NULL) = (approved_reference IS NULL)
    ),
    CONSTRAINT kernel_mandate_approvals_consumed_chk CHECK (
        (consumed_at IS NULL) = (consumed_reference IS NULL) AND (consumed_at IS NULL OR approved_at IS NOT NULL)
    )
);
CREATE INDEX IF NOT EXISTS kernel_mandate_approvals_action_idx
    ON public.kernel_mandate_approvals (tenant, mandate_id, action_digest);
CREATE INDEX IF NOT EXISTS kernel_mandate_approvals_open_idx
    ON public.kernel_mandate_approvals (tenant, expires_at) WHERE consumed_at IS NULL;
-- `approved_reference` is the idempotency key of the approving command, so a repeated command finds its approval.
CREATE UNIQUE INDEX IF NOT EXISTS kernel_mandate_approvals_command_idx
    ON public.kernel_mandate_approvals (tenant, approver_principal_id, approved_reference) WHERE approved_reference IS NOT NULL;

-- What a mandate has bound: one row per action and mandate on the way to its origin. `reference` is the
-- idempotency key of the command, so a repeated command finds its row instead of adding one.
CREATE TABLE IF NOT EXISTS public.kernel_mandate_spend (
    tenant text NOT NULL,
    id text NOT NULL,
    mandate_id text NOT NULL,
    acting_mandate_id text NOT NULL,
    verb text NOT NULL,
    reference text NOT NULL,
    subject text NOT NULL,
    unit text NOT NULL,
    amount_minor bigint NOT NULL,
    approval_id text,
    recorded_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT kernel_mandate_spend_pkey PRIMARY KEY (tenant, id),
    CONSTRAINT kernel_mandate_spend_reference_uniq UNIQUE (tenant, mandate_id, verb, reference),
    CONSTRAINT kernel_mandate_spend_mandate_fk FOREIGN KEY (tenant, mandate_id)
        REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_mandate_spend_acting_fk FOREIGN KEY (tenant, acting_mandate_id)
        REFERENCES public.kernel_mandates(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_mandate_spend_approval_fk FOREIGN KEY (tenant, approval_id)
        REFERENCES public.kernel_mandate_approvals(tenant, id) ON DELETE RESTRICT,
    CONSTRAINT kernel_mandate_spend_amount_chk CHECK (amount_minor > 0)
);

-- The side of the agreement that proposed a change: a principal of the agreement, or `merchant` for the seller side.
-- A proposal of the previous release has none and has to be proposed again before anyone can accept it.
ALTER TABLE public.kernel_amendments ADD COLUMN IF NOT EXISTS proposer_party text;

DROP TRIGGER IF EXISTS trg_kernel_mandate_spend_immutable ON public.kernel_mandate_spend;
CREATE TRIGGER trg_kernel_mandate_spend_immutable
    BEFORE UPDATE OR DELETE ON public.kernel_mandate_spend
    FOR EACH ROW EXECUTE FUNCTION public.kernel_reject_mutation();

CREATE OR REPLACE FUNCTION public.kernel_guard_mandate_approval()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    granted text[] := ARRAY['approver_principal_id', 'approver_mandate_id', 'approved_at', 'approved_reference', 'expires_at'];
    consumed text[] := ARRAY['consumed_at', 'consumed_reference'];
BEGIN
    IF TG_OP = 'UPDATE' THEN
        IF to_jsonb(NEW) = to_jsonb(OLD) THEN
            RETURN NEW;
        END IF;
        -- Another person may take over an unused approval, which then rests on them alone.
        IF OLD.consumed_at IS NULL AND NEW.approved_at IS NOT NULL
           AND NEW.approver_principal_id IS DISTINCT FROM OLD.approver_principal_id
           AND to_jsonb(NEW) - granted = to_jsonb(OLD) - granted THEN
            RETURN NEW;
        END IF;
        IF OLD.approved_at IS NOT NULL AND OLD.consumed_at IS NULL AND NEW.consumed_at IS NOT NULL
           AND to_jsonb(NEW) - consumed = to_jsonb(OLD) - consumed THEN
            RETURN NEW;
        END IF;
    END IF;
    RAISE EXCEPTION 'a kernel approval is granted by one person at a time and consumed once; it never changes otherwise'
        USING ERRCODE = 'check_violation';
END;
$$;

DROP TRIGGER IF EXISTS trg_kernel_mandate_approvals_guard ON public.kernel_mandate_approvals;
CREATE TRIGGER trg_kernel_mandate_approvals_guard
    BEFORE UPDATE OR DELETE ON public.kernel_mandate_approvals
    FOR EACH ROW EXECUTE FUNCTION public.kernel_guard_mandate_approval();

-- The history learns the two new kinds; every kind another migration added stays.
DO $$
DECLARE
    kinds text;
BEGIN
    SELECT string_agg(quote_literal(k), ', ' ORDER BY k) INTO kinds
    FROM (
        SELECT found.kind[1]
        FROM pg_constraint c, LATERAL regexp_matches(pg_get_constraintdef(c.oid), '''([a-z_]+)''', 'g') AS found(kind)
        WHERE c.conrelid = 'public.kernel_state_events'::regclass AND c.conname = 'kernel_state_events_kind_chk'
        UNION SELECT 'mandate_spend' UNION SELECT 'mandate_approval'
    ) AS admitted(k);
    ALTER TABLE public.kernel_state_events DROP CONSTRAINT IF EXISTS kernel_state_events_kind_chk;
    EXECUTE format('ALTER TABLE public.kernel_state_events ADD CONSTRAINT kernel_state_events_kind_chk CHECK (entity_kind IN (%s)) NOT VALID', kinds);
    ALTER TABLE public.kernel_state_events VALIDATE CONSTRAINT kernel_state_events_kind_chk;
END
$$;

-- A spent amount from before the rows becomes one opening row, so the sum of the rows is the amount.
INSERT INTO public.kernel_mandate_spend (tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor)
SELECT m.tenant, 'opening:' || m.id, m.id, m.id, 'opening', 'opening', 'opening', m.budget_unit, m.spent_minor
FROM public.kernel_mandates m
WHERE m.spent_minor > 0 AND m.budget_unit IS NOT NULL
ON CONFLICT (tenant, mandate_id, verb, reference) DO NOTHING;
INSERT INTO public.kernel_state_events (tenant, entity_kind, entity_id, event_type, payload)
SELECT s.tenant, 'mandate_spend', s.id, 'baseline', to_jsonb(s)
FROM public.kernel_mandate_spend s
WHERE NOT EXISTS (
    SELECT 1 FROM public.kernel_state_events e
    WHERE e.tenant = s.tenant AND e.entity_kind = 'mandate_spend' AND e.entity_id = s.id
);

DO $$
DECLARE
    tbl text;
BEGIN
    FOREACH tbl IN ARRAY ARRAY['kernel_mandate_approvals', 'kernel_mandate_spend']
    LOOP
        EXECUTE format('ALTER TABLE public.%I FORCE ROW LEVEL SECURITY', tbl);
        EXECUTE format('ALTER TABLE public.%I ENABLE ROW LEVEL SECURITY', tbl);
        EXECUTE format('DROP POLICY IF EXISTS kernel_tenant_scope ON public.%I', tbl);
        EXECUTE format(
            'CREATE POLICY kernel_tenant_scope ON public.%I USING ((current_setting(''rac.system'', true) = ''on'') OR (tenant = NULLIF(current_setting(''rac.tenant'', true), ''''))) WITH CHECK ((current_setting(''rac.system'', true) = ''on'') OR (tenant = NULLIF(current_setting(''rac.tenant'', true), '''')))',
            tbl
        );
    END LOOP;
END
$$;
