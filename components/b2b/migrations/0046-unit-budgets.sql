-- veyndo:no-transaction
-- The budget of a purchasing unit is a mandate of the kernel (expand).
--
-- * `b2b_units` keeps the terms the shop entered. `b2b_keep_unit_limit` keeps the mandate `company-unit:<unit>` in step with
--   them, whoever writes them: Studio, a restored version, a sandbox that is copied or published. The history names the
--   member of staff when the transaction does.
-- * A mandate that is new takes over every allocation that was not released. It is dated when the order was placed or, when
--   that lies outside the period it was counted in, at the start of that period.
-- * `b2b_budget_allocations` stays for the previous release. What it allocates or releases there is counted by a trigger;
--   this release counts in the kernel first, and the trigger finds its row.
-- * The second step does this for every unit that stands. Running it again finds the mandates. A shop that is moving takes
--   no writes; its units are taken over by their first purchase after that.
-- * Contract, once no such release serves: drop `b2b_adopt_allocation` with its trigger and the table.
CREATE OR REPLACE FUNCTION public.b2b_keep_unit_limit(unit public.b2b_units) RETURNS void
    LANGUAGE plpgsql
    AS $$
DECLARE
    staff text := NULLIF(current_setting('veyndo.actor', true), '');
    period text := COALESCE(unit.data->>'budgetPeriod', 'month');
BEGIN
 IF public.kernel_keep_limit(unit.tenant, 'company-unit:' || unit.id, 'company_unit', ARRAY['place_order'],
  (unit.data->>'approvalAboveMinor')::bigint, NULL, (unit.data->>'budgetMinor')::bigint, unit.data->>'currency', period,
  COALESCE((unit.data->>'active')::boolean, false), CASE WHEN staff !~ '[:@]' THEN 'principal:' || staff END) THEN
  PERFORM public.kernel_adopt_purchase(b.tenant, 'company-unit:' || b.unit_id, b.order_id, 'order:' || b.order_id, b.currency, b.amount_minor,
   CASE WHEN date_trunc(period, o.created_at AT TIME ZONE 'UTC')::date = b.period_start THEN o.created_at ELSE b.period_start::timestamp AT TIME ZONE 'UTC' END)
  FROM public.b2b_budget_allocations b JOIN public.orders o ON o.tenant = b.tenant AND o.id = b.order_id
  WHERE b.tenant = unit.tenant AND b.unit_id = unit.id AND NOT b.released;
 END IF;
END $$;

CREATE OR REPLACE FUNCTION public.b2b_unit_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 PERFORM public.b2b_keep_unit_limit(NEW);
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS b2b_units_limit ON public.b2b_units;
CREATE TRIGGER b2b_units_limit AFTER INSERT OR UPDATE OF data ON public.b2b_units
    FOR EACH ROW EXECUTE FUNCTION public.b2b_unit_changed();

CREATE OR REPLACE FUNCTION public.b2b_adopt_allocation() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    name text := 'company-unit:' || NEW.unit_id;
BEGIN
 IF NEW.released THEN
  PERFORM public.kernel_adopt_return(NEW.tenant, name, NEW.order_id);
 ELSIF TG_OP = 'INSERT' THEN
  IF NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = NEW.tenant AND m.id = name) THEN
   PERFORM public.b2b_keep_unit_limit(u) FROM public.b2b_units u WHERE u.tenant = NEW.tenant AND u.id = NEW.unit_id;
  END IF;
  PERFORM public.kernel_adopt_purchase(NEW.tenant, name, NEW.order_id, 'order:' || NEW.order_id, NEW.currency, NEW.amount_minor, public.economic_now());
 END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS b2b_budget_allocations_limit ON public.b2b_budget_allocations;
CREATE TRIGGER b2b_budget_allocations_limit AFTER INSERT OR UPDATE OF released ON public.b2b_budget_allocations
    FOR EACH ROW EXECUTE FUNCTION public.b2b_adopt_allocation();
-- veyndo:step
DO $$
DECLARE taken integer;
BEGIN
 LOOP
  PERFORM public.b2b_keep_unit_limit(u.unit) FROM (
   SELECT k AS unit FROM public.b2b_units k JOIN public.tenants t ON t.id = k.tenant
   WHERE t.status NOT IN ('moving', 'moved', 'arriving')
    AND NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = k.tenant AND m.id = 'company-unit:' || k.id)
   ORDER BY k.tenant, k.id LIMIT 20 FOR NO KEY UPDATE OF k) u;
  GET DIAGNOSTICS taken = ROW_COUNT;
  COMMIT;
  EXIT WHEN taken = 0;
 END LOOP;
END $$;
