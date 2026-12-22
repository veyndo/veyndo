-- Standalone kernel migration 0005: what time makes due.
-- Same tables as components/core/migrations/0029-kernel-deadlines.sql, with the standalone tenant policy. Shop events
-- belong to the shop's outbox, which a kernel on its own does not have.
--
-- * `kernel_obligations.overdue_at` is the moment the shop noticed that a due obligation was not fulfilled.
-- * `kernel_state_events.actor` names who made a change: a principal, or `shop:worker` for what the shop does by itself
--   because its time had come. Empty for a change whose actor was not recorded.
-- * `kernel_billing_schedule` holds, per agreement whose terms state a billing interval, the next period to close. It is
--   a plan and no fact: terms and closed periods stay the source, so it has no history of its own.
ALTER TABLE public.kernel_obligations ADD COLUMN IF NOT EXISTS overdue_at timestamp with time zone;
CREATE INDEX IF NOT EXISTS kernel_obligations_deadline_idx
    ON public.kernel_obligations (tenant, due_at)
    WHERE state = 'ready' AND due_at IS NOT NULL AND overdue_at IS NULL;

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
DROP POLICY IF EXISTS kernel_tenant_scope ON public.kernel_billing_schedule;
CREATE POLICY kernel_tenant_scope ON public.kernel_billing_schedule
    USING ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')))
    WITH CHECK ((current_setting('rac.system', true) = 'on') OR (tenant = NULLIF(current_setting('rac.tenant', true), '')));
