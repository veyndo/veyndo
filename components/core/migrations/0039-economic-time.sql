-- veyndo:no-transaction
-- Economic time (expand). What a business owes, holds and bills follows the calendar of the shop. A live shop
-- lives on the system clock. A private sandbox can have a clock of its own, so that a year of its business
-- runs in minutes. See docs/adr/0004-economic-time.md.
-- * `economic_now()` is the one source of economic time, for SQL and for Rust. Without a clock it is `now()`.
--   Leases, sessions, signed tickets, approvals and the outbox keep `now()`.
-- * `sandbox_clocks` holds the time of a sandbox. The clock stands still until it is set, so every statement of
--   one step sees the same moment, whichever connection it runs on.
-- * The trigger is what refuses the clock of a live shop, whoever writes the row. A clock never goes back and is
--   never taken away: records of a later time would otherwise lie in the future of the shop.
-- * `keeps_own_time()` tells the shared workers which shops they leave alone; a run does the work of those itself.
-- * New table, functions and defaults only. The previous release keeps `now()` and sets no clock. The new defaults ask
--   for a clock when it writes in a sandbox, so `sandbox_time()` reads with the rights of its owner: that release has
--   none on the table until the migrations are through.
CREATE TABLE IF NOT EXISTS public.sandbox_clocks (
    tenant text NOT NULL,
    stands_at timestamp with time zone NOT NULL,
    set_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT sandbox_clocks_pkey PRIMARY KEY (tenant),
    CONSTRAINT sandbox_clocks_tenant_fkey FOREIGN KEY (tenant) REFERENCES public.tenants(id) ON DELETE CASCADE,
    -- `economic_now()` asks for a clock only behind this name, so a live shop pays for one comparison.
    CONSTRAINT sandbox_clocks_name_check CHECK ((tenant ~~ 'stage-%'::text)),
    CONSTRAINT sandbox_clocks_range_check CHECK (((stands_at >= '2020-01-01 00:00:00+00'::timestamp with time zone) AND (stands_at < '2100-01-01 00:00:00+00'::timestamp with time zone)))
);

ALTER TABLE ONLY public.sandbox_clocks FORCE ROW LEVEL SECURITY;

ALTER TABLE public.sandbox_clocks ENABLE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS authenticated_scope ON public.sandbox_clocks;

CREATE POLICY authenticated_scope ON public.sandbox_clocks AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));

DROP POLICY IF EXISTS core_tenant_scope ON public.sandbox_clocks;

CREATE POLICY core_tenant_scope ON public.sandbox_clocks USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- What the clock of a sandbox shows; the system time while it has none.
CREATE OR REPLACE FUNCTION public.sandbox_time(shop text) RETURNS timestamp with time zone
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path TO 'pg_catalog', 'pg_temp'
    AS $$
BEGIN
 RETURN COALESCE((SELECT c.stands_at FROM public.sandbox_clocks c WHERE c.tenant = shop), now());
END;
$$;

-- The economic time of the shop the connection works for. Written so that PostgreSQL inlines it: a live shop
-- costs one comparison and no call.
CREATE OR REPLACE FUNCTION public.economic_now() RETURNS timestamp with time zone
    LANGUAGE sql STABLE
    AS $$ SELECT CASE WHEN current_setting('rac.tenant', true) LIKE 'stage-%' THEN public.sandbox_time(current_setting('rac.tenant', true)) ELSE now() END $$;

-- Whether a shop lives on a clock of its own, for work that looks across shops.
CREATE OR REPLACE FUNCTION public.keeps_own_time(shop text) RETURNS boolean
    LANGUAGE plpgsql STABLE
    AS $$
BEGIN
 RETURN shop LIKE 'stage-%' AND EXISTS (SELECT 1 FROM public.sandbox_clocks c WHERE c.tenant = shop);
END;
$$;

CREATE OR REPLACE FUNCTION public.guard_sandbox_clock() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'DELETE' THEN
  -- A clock goes with its shop and never alone; the last copy of a shop that moved away goes table by table.
  IF EXISTS (SELECT 1 FROM public.tenants t WHERE t.id = OLD.tenant) AND NOT public.veyndo_shop_leaving(OLD.tenant) THEN
   RAISE EXCEPTION 'The clock of a sandbox cannot be taken away' USING ERRCODE = 'check_violation';
  END IF;
  RETURN OLD;
 END IF;
 IF NOT EXISTS (SELECT 1 FROM public.shop_environments e WHERE e.tenant = NEW.tenant AND e.preview_owner IS NULL) THEN
  RAISE EXCEPTION 'Only a private sandbox has a clock that can be set' USING ERRCODE = 'check_violation';
 END IF;
 IF TG_OP = 'UPDATE' AND (NEW.tenant <> OLD.tenant OR NEW.stands_at < OLD.stands_at) THEN
  RAISE EXCEPTION 'The clock of a sandbox only goes forward' USING ERRCODE = 'check_violation';
 END IF;
 RETURN NEW;
END;
$$;

CREATE OR REPLACE TRIGGER guard_sandbox_clock BEFORE INSERT OR DELETE OR UPDATE ON public.sandbox_clocks FOR EACH ROW EXECUTE FUNCTION public.guard_sandbox_clock();
-- veyndo:step
-- When something happened to an agreement decides what it owes, so these records carry the economic time.
-- One table per step, because a purchase writes several of them in one transaction.
ALTER TABLE public.kernel_agreements ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_agreement_acts ALTER COLUMN acted_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_agreement_terms ALTER COLUMN created_at SET DEFAULT public.economic_now(), ALTER COLUMN effective_from SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_allocations ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_amendments ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_attestations ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_ledger_accounts ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_ledger_entries ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_ledger_transactions ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_meter_readings ALTER COLUMN recorded_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_obligations ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_quotes ALTER COLUMN created_at SET DEFAULT public.economic_now();
-- veyndo:step
ALTER TABLE public.kernel_state_events ALTER COLUMN recorded_at SET DEFAULT public.economic_now();
