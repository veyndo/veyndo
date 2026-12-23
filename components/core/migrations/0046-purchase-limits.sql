-- Limits per action and period, and amounts that are given back (expand).
--
-- * A mandate can limit a single action (`action_ceiling_minor`) and count its budget per period (`budget_period`, from
--   its UTC boundary on the clock of the shop). Without a period it counts as before, for its whole life.
-- * A mandate with a period keeps no sum: what it has bound depends on the time and follows from its rows.
-- * Giving back is a row of its own with the negative amount and the row it returns, at most one for each. The rows stay
--   append-only, and the amount is free again in the period it was counted in.
-- * `kernel_keep_limit` writes the terms of a limit whose owner keeps them in a table of its own: the link of a personal
--   agent and the purchasing unit of a company. `kernel_adopt_purchase` and `kernel_adopt_return` count what the previous
--   release writes into those tables, and take over what stands there.
-- * Compatibility: the previous release neither writes nor reads the new columns, and its rows are positive amounts.
--   Contract, once no such release serves: drop `kernel_adopt_purchase` and `kernel_adopt_return` with their triggers.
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

-- Keeps the mandate of a limit, and the principal that holds it, as the owner of its terms states them. It writes and
-- records only what differs, and answers whether the mandate is new. The kernel rows of a shop that arrives come with it.
CREATE OR REPLACE FUNCTION public.kernel_keep_limit(
    p_tenant text, p_id text, p_kind text, p_actions text[], p_threshold bigint, p_action_ceiling bigint, p_ceiling bigint,
    p_unit text, p_period text, p_active boolean, p_actor text) RETURNS boolean
    LANGUAGE plpgsql
    AS $$
DECLARE
    known public.kernel_mandates;
    terms jsonb := jsonb_build_object('allowedActions', to_jsonb(p_actions));
BEGIN
 IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN false;
 END IF;
 SELECT * INTO known FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id FOR NO KEY UPDATE;
 IF NOT FOUND THEN
  INSERT INTO public.kernel_principals(tenant, id, party_ref, display_kind) VALUES (p_tenant, p_id, p_id, p_kind) ON CONFLICT DO NOTHING;
  IF FOUND THEN
   INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
   SELECT p.tenant, 'principal', p.id, 'principal.saved', p_actor, to_jsonb(p) FROM public.kernel_principals p WHERE p.tenant = p_tenant AND p.id = p_id;
  END IF;
  INSERT INTO public.kernel_mandates(tenant, id, principal_id, role, scope, approval_threshold_minor, action_ceiling_minor, budget_ceiling_minor, budget_unit, budget_period, active)
  VALUES (p_tenant, p_id, p_id, p_kind, terms, p_threshold, p_action_ceiling, p_ceiling, p_unit, p_period, p_active);
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
  SELECT m.tenant, 'mandate', m.id, 'mandate.saved', p_actor, to_jsonb(m) FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id;
  RETURN true;
 END IF;
 IF (known.scope, known.approval_threshold_minor, known.action_ceiling_minor, known.budget_ceiling_minor, known.budget_unit, known.budget_period, known.active)
    IS DISTINCT FROM (terms, p_threshold, p_action_ceiling, p_ceiling, p_unit, p_period, p_active) THEN
  UPDATE public.kernel_mandates m SET scope = terms, approval_threshold_minor = p_threshold, action_ceiling_minor = p_action_ceiling,
   budget_ceiling_minor = p_ceiling, budget_unit = p_unit, budget_period = p_period, active = p_active, revision = m.revision + 1
  WHERE m.tenant = p_tenant AND m.id = p_id;
  INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, actor, payload)
  SELECT m.tenant, 'mandate', m.id, CASE WHEN known.active AND NOT m.active THEN 'mandate.revoked' ELSE 'mandate.saved' END, p_actor,
   jsonb_build_object('scope', m.scope, 'approval_threshold_minor', m.approval_threshold_minor, 'action_ceiling_minor', m.action_ceiling_minor,
    'budget_ceiling_minor', m.budget_ceiling_minor, 'budget_unit', m.budget_unit, 'budget_period', m.budget_period, 'active', m.active, 'revision', m.revision)
  FROM public.kernel_mandates m WHERE m.tenant = p_tenant AND m.id = p_id;
 END IF;
 RETURN false;
END $$;

-- Counts a purchase that already stands in the table of the limit's owner, once per reference and without judging it.
CREATE OR REPLACE FUNCTION public.kernel_adopt_purchase(
    p_tenant text, p_mandate text, p_reference text, p_subject text, p_unit text, p_amount bigint, p_at timestamp with time zone) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF p_amount <= 0 OR EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN;
 END IF;
 WITH counted AS (
  INSERT INTO public.kernel_mandate_spend(tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, recorded_at)
  SELECT p_tenant, gen_random_uuid()::text, p_mandate, p_mandate, 'place_order', p_reference, p_subject, p_unit, p_amount, p_at
  WHERE NOT EXISTS (SELECT 1 FROM public.kernel_mandate_spend s
                    WHERE s.tenant = p_tenant AND s.mandate_id = p_mandate AND s.reference = p_reference)
  ON CONFLICT DO NOTHING RETURNING *)
 INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, payload)
 SELECT c.tenant, 'mandate_spend', c.id, 'mandate.reserved', to_jsonb(c) FROM counted c;
END $$;

-- Gives back what a purchase counted, once.
CREATE OR REPLACE FUNCTION public.kernel_adopt_return(p_tenant text, p_mandate text, p_reference text) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = p_tenant AND t.status = 'arriving') THEN
  RETURN;
 END IF;
 WITH returned AS (
  INSERT INTO public.kernel_mandate_spend(tenant, id, mandate_id, acting_mandate_id, verb, reference, subject, unit, amount_minor, returns_id)
  SELECT s.tenant, gen_random_uuid()::text, s.mandate_id, s.acting_mandate_id, 'return_order', s.reference, s.subject, s.unit, -s.amount_minor, s.id
  FROM public.kernel_mandate_spend s
  WHERE s.tenant = p_tenant AND s.mandate_id = p_mandate AND s.reference = p_reference AND s.returns_id IS NULL
  ON CONFLICT DO NOTHING RETURNING *)
 INSERT INTO public.kernel_state_events(tenant, entity_kind, entity_id, event_type, payload)
 SELECT r.tenant, 'mandate_spend', r.id, 'mandate.returned', to_jsonb(r) FROM returned r;
END $$;
