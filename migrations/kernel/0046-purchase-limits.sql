-- Standalone kernel migration 0046: limits per action and period, and amounts that are given back.
-- Same objects as components/core/migrations/0046-purchase-limits.sql. The functions there that keep the limits of agents
-- and companies, and take over what an earlier release counted, belong to a shop and are left out.
ALTER TABLE public.kernel_mandates
    ADD COLUMN IF NOT EXISTS action_ceiling_minor bigint,
    ADD COLUMN IF NOT EXISTS budget_period text;
ALTER TABLE public.kernel_mandates DROP CONSTRAINT IF EXISTS kernel_mandates_period_chk;
ALTER TABLE public.kernel_mandates ADD CONSTRAINT kernel_mandates_period_chk
    CHECK (budget_period IN ('day', 'week', 'month', 'quarter', 'year')) NOT VALID;
ALTER TABLE public.kernel_mandates VALIDATE CONSTRAINT kernel_mandates_period_chk;

ALTER TABLE public.kernel_mandate_spend ADD COLUMN IF NOT EXISTS returns_id text;
ALTER TABLE public.kernel_mandate_spend ALTER COLUMN recorded_at SET DEFAULT public.economic_now();
ALTER TABLE public.kernel_mandate_spend DROP CONSTRAINT IF EXISTS kernel_mandate_spend_amount_chk;
ALTER TABLE public.kernel_mandate_spend ADD CONSTRAINT kernel_mandate_spend_amount_chk
    CHECK (CASE WHEN returns_id IS NULL THEN amount_minor > 0 ELSE amount_minor < 0 END) NOT VALID;
ALTER TABLE public.kernel_mandate_spend VALIDATE CONSTRAINT kernel_mandate_spend_amount_chk;
ALTER TABLE public.kernel_mandate_spend DROP CONSTRAINT IF EXISTS kernel_mandate_spend_returns_fk;
ALTER TABLE public.kernel_mandate_spend ADD CONSTRAINT kernel_mandate_spend_returns_fk FOREIGN KEY (tenant, returns_id)
    REFERENCES public.kernel_mandate_spend(tenant, id);
CREATE UNIQUE INDEX IF NOT EXISTS kernel_mandate_spend_returned
    ON public.kernel_mandate_spend (tenant, returns_id) WHERE returns_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS kernel_mandate_spend_period
    ON public.kernel_mandate_spend (tenant, mandate_id, recorded_at);
CREATE INDEX IF NOT EXISTS kernel_mandate_spend_subject
    ON public.kernel_mandate_spend (tenant, subject);

-- What a mandate has bound now: its stored sum or, with a period, what it counted since the start of the current one
-- and nobody gave back. Every check and every screen reads this one function.
CREATE OR REPLACE FUNCTION public.kernel_mandate_bound(p_tenant text, p_mandate text) RETURNS bigint
    LANGUAGE sql STABLE
    AS $$
 SELECT CASE WHEN m.budget_period IS NULL THEN m.spent_minor ELSE (
  SELECT COALESCE(SUM(s.amount_minor), 0)::bigint FROM public.kernel_mandate_spend s
  WHERE s.tenant = m.tenant AND s.mandate_id = m.id AND s.unit = m.budget_unit AND s.returns_id IS NULL
    AND s.recorded_at >= date_trunc(m.budget_period, public.economic_now() AT TIME ZONE 'UTC') AT TIME ZONE 'UTC'
    AND NOT EXISTS (SELECT 1 FROM public.kernel_mandate_spend r WHERE r.tenant = s.tenant AND r.returns_id = s.id)
 ) END
 FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_mandate
$$;
