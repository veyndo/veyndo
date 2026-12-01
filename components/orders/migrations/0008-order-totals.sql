-- Incremental order totals for the merchant overview (expand, R2 read-side scaling).
--
-- * `order_total_deltas` is append-only: a row trigger on `orders` writes one signed delta per
--   inserted, deleted or re-priced order (count, revenue, invoice currency, UTC day). Concurrent
--   checkouts of one shop therefore never wait on a shared counter row.
-- * The memory worker folds deltas into `order_totals` (per currency) and `order_daily_totals`
--   (per UTC day and currency) in bounded batches. Readers add the not yet folded deltas, so the
--   figures are exact at every moment; the folding only keeps that remainder small.
-- * `order_projection_state` drives a per-shop rebuild in bounded keyset batches over
--   (created_at, id) (`order_totals_rebuild_batch`). While a shop rebuilds, the fold applies only
--   deltas of orders the scan has already passed, and each batch drops the deltas its own
--   snapshot already covers; a shop without a state row is ready.
-- * The backfill runs in this migration's transaction: CREATE TRIGGER locks `orders` against
--   writes until commit, so no order can be counted twice or missed between backfill and trigger.
--   The previous release keeps writing orders; the trigger covers its writes too.
-- * Contract: none needed; the projection stays.
CREATE TABLE public.order_total_deltas (
    id bigserial NOT NULL,
    tenant text NOT NULL,
    order_id text NOT NULL,
    order_created_at timestamp with time zone NOT NULL,
    day date NOT NULL,
    currency text NOT NULL,
    orders integer NOT NULL,
    revenue numeric NOT NULL,
    CONSTRAINT order_total_deltas_pkey PRIMARY KEY (id)
);

CREATE INDEX order_total_deltas_pending ON public.order_total_deltas USING btree (tenant, id);

CREATE TABLE public.order_totals (
    tenant text NOT NULL,
    currency text NOT NULL,
    orders bigint DEFAULT 0 NOT NULL,
    revenue numeric DEFAULT 0 NOT NULL,
    CONSTRAINT order_totals_pkey PRIMARY KEY (tenant, currency)
);

CREATE TABLE public.order_daily_totals (
    tenant text NOT NULL,
    day date NOT NULL,
    currency text NOT NULL,
    orders bigint DEFAULT 0 NOT NULL,
    revenue numeric DEFAULT 0 NOT NULL,
    CONSTRAINT order_daily_totals_pkey PRIMARY KEY (tenant, day, currency)
);

CREATE TABLE public.order_projection_state (
    tenant text NOT NULL,
    status text NOT NULL,
    cursor_created_at timestamp with time zone,
    cursor_id text,
    started_at timestamp with time zone DEFAULT now() NOT NULL,
    updated_at timestamp with time zone DEFAULT now() NOT NULL,
    CONSTRAINT order_projection_state_pkey PRIMARY KEY (tenant),
    CONSTRAINT order_projection_state_status_check CHECK ((status = ANY (ARRAY['ready'::text, 'rebuilding'::text])))
);

ALTER TABLE ONLY public.order_total_deltas FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.order_totals FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.order_daily_totals FORCE ROW LEVEL SECURITY;
ALTER TABLE ONLY public.order_projection_state FORCE ROW LEVEL SECURITY;
ALTER TABLE public.order_total_deltas ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.order_totals ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.order_daily_totals ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.order_projection_state ENABLE ROW LEVEL SECURITY;

CREATE POLICY authenticated_scope ON public.order_total_deltas AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.order_total_deltas USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
CREATE POLICY authenticated_scope ON public.order_totals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.order_totals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
CREATE POLICY authenticated_scope ON public.order_daily_totals AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.order_daily_totals USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));
CREATE POLICY authenticated_scope ON public.order_projection_state AS RESTRICTIVE USING ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text))))) WITH CHECK ((COALESCE(( SELECT ((public.veyndo_scope_guard() ->> 'system'::text))::boolean AS bool), false) OR (tenant = ( SELECT (public.veyndo_scope_guard() ->> 'tenant'::text)))));
CREATE POLICY core_tenant_scope ON public.order_projection_state USING (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text)))) WITH CHECK (((current_setting('rac.system'::text, true) = 'on'::text) OR (tenant = NULLIF(current_setting('rac.tenant'::text, true), ''::text))));

-- The counted facts of one order version: its invoice currency and total, as the overview read them.
CREATE FUNCTION public.order_total_currency(data jsonb) RETURNS text
    LANGUAGE sql IMMUTABLE
    AS $$ SELECT coalesce(data->'cart'->'price'->>'currency','EUR') $$;

CREATE FUNCTION public.order_total_amount(data jsonb) RETURNS numeric
    LANGUAGE sql IMMUTABLE
    AS $$ SELECT coalesce((data->'cart'->'price'->>'totalPrice')::numeric,0) $$;

CREATE FUNCTION public.order_totals_capture() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP = 'UPDATE' AND NEW.tenant = OLD.tenant AND NEW.created_at = OLD.created_at
    AND public.order_total_currency(NEW.data) = public.order_total_currency(OLD.data)
    AND public.order_total_amount(NEW.data) = public.order_total_amount(OLD.data) THEN
  RETURN NEW;
 END IF;
 IF TG_OP IN ('UPDATE', 'DELETE') THEN
  INSERT INTO public.order_total_deltas(tenant, order_id, order_created_at, day, currency, orders, revenue)
  VALUES (OLD.tenant, OLD.id, OLD.created_at, (OLD.created_at AT TIME ZONE 'UTC')::date,
          public.order_total_currency(OLD.data), -1, -public.order_total_amount(OLD.data));
 END IF;
 IF TG_OP IN ('UPDATE', 'INSERT') THEN
  INSERT INTO public.order_total_deltas(tenant, order_id, order_created_at, day, currency, orders, revenue)
  VALUES (NEW.tenant, NEW.id, NEW.created_at, (NEW.created_at AT TIME ZONE 'UTC')::date,
          public.order_total_currency(NEW.data), 1, public.order_total_amount(NEW.data));
 END IF;
 RETURN NULL;
END $$;

CREATE TRIGGER order_totals_capture AFTER INSERT OR DELETE OR UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.order_totals_capture();

-- Folds at most `p_limit` deltas of one shop; while it rebuilds, only deltas of orders the scan
-- has passed. Returns the number of folded deltas. Callers serialize per shop on the state row.
CREATE FUNCTION public.order_totals_fold(p_tenant text, p_limit integer) RETURNS integer
    LANGUAGE plpgsql
    AS $$
DECLARE st public.order_projection_state; folded integer;
BEGIN
 SELECT * INTO st FROM public.order_projection_state WHERE tenant = p_tenant FOR UPDATE;
 WITH picked AS (
  DELETE FROM public.order_total_deltas d WHERE d.id IN (
   SELECT x.id FROM public.order_total_deltas x WHERE x.tenant = p_tenant
    AND (st.status IS DISTINCT FROM 'rebuilding'
         OR (st.cursor_created_at IS NOT NULL AND (x.order_created_at, x.order_id) <= (st.cursor_created_at, st.cursor_id)))
   ORDER BY x.id LIMIT p_limit)
  RETURNING d.day, d.currency, d.orders, d.revenue
 ), totals AS (
  INSERT INTO public.order_totals AS t(tenant, currency, orders, revenue)
  SELECT p_tenant, currency, sum(orders), sum(revenue) FROM picked GROUP BY currency
  ON CONFLICT (tenant, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 ), daily AS (
  INSERT INTO public.order_daily_totals AS t(tenant, day, currency, orders, revenue)
  SELECT p_tenant, day, currency, sum(orders), sum(revenue) FROM picked GROUP BY day, currency
  ON CONFLICT (tenant, day, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 )
 SELECT count(*) INTO folded FROM picked;
 RETURN folded;
END $$;

-- Starts a rebuild of one shop: clears its folded figures; pending deltas wait for the scan.
CREATE FUNCTION public.order_totals_rebuild_start(p_tenant text) RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
 INSERT INTO public.order_projection_state(tenant, status) VALUES (p_tenant, 'rebuilding')
 ON CONFLICT (tenant) DO UPDATE SET status = 'rebuilding', cursor_created_at = NULL, cursor_id = NULL,
  started_at = now(), updated_at = now();
 PERFORM 1 FROM public.order_projection_state WHERE tenant = p_tenant FOR UPDATE;
 DELETE FROM public.order_totals WHERE tenant = p_tenant;
 DELETE FROM public.order_daily_totals WHERE tenant = p_tenant;
END $$;

-- One bounded rebuild batch: counts the next `p_limit` orders after the cursor and drops the
-- deltas this statement's snapshot already reflects. Returns the status after the batch.
CREATE FUNCTION public.order_totals_rebuild_batch(p_tenant text, p_limit integer) RETURNS text
    LANGUAGE plpgsql
    AS $$
DECLARE st public.order_projection_state; result text;
BEGIN
 SELECT * INTO st FROM public.order_projection_state WHERE tenant = p_tenant AND status = 'rebuilding' FOR UPDATE;
 IF NOT FOUND THEN RETURN 'ready'; END IF;
 -- One statement, one snapshot: the scanned orders and the dropped deltas agree.
 WITH batch AS (
  SELECT o.id, o.created_at, public.order_total_currency(o.data) AS currency, public.order_total_amount(o.data) AS amount
  FROM public.orders o WHERE o.tenant = p_tenant
   AND (st.cursor_created_at IS NULL OR (o.created_at, o.id) > (st.cursor_created_at, st.cursor_id))
  ORDER BY o.created_at, o.id LIMIT p_limit
 ), last AS (
  SELECT created_at, id FROM batch ORDER BY created_at DESC, id DESC LIMIT 1
 ), complete AS (
  SELECT (SELECT count(*) FROM batch) < p_limit AS done
 ), dropped AS (
  DELETE FROM public.order_total_deltas d USING complete
  WHERE d.tenant = p_tenant
   AND (st.cursor_created_at IS NULL OR (d.order_created_at, d.order_id) > (st.cursor_created_at, st.cursor_id))
   AND (complete.done OR (d.order_created_at, d.order_id) <= (SELECT created_at, id FROM last))
 ), totals AS (
  INSERT INTO public.order_totals AS t(tenant, currency, orders, revenue)
  SELECT p_tenant, currency, count(*), sum(amount) FROM batch GROUP BY currency
  ON CONFLICT (tenant, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 ), daily AS (
  INSERT INTO public.order_daily_totals AS t(tenant, day, currency, orders, revenue)
  SELECT p_tenant, (created_at AT TIME ZONE 'UTC')::date, currency, count(*), sum(amount) FROM batch GROUP BY 2, 3
  ON CONFLICT (tenant, day, currency) DO UPDATE SET orders = t.orders + EXCLUDED.orders, revenue = t.revenue + EXCLUDED.revenue
 )
 UPDATE public.order_projection_state s SET
  status = CASE WHEN complete.done THEN 'ready' ELSE 'rebuilding' END,
  cursor_created_at = coalesce((SELECT created_at FROM last), s.cursor_created_at),
  cursor_id = coalesce((SELECT id FROM last), s.cursor_id),
  updated_at = now()
 FROM complete WHERE s.tenant = p_tenant
 RETURNING s.status INTO result;
 RETURN result;
END $$;

-- Backfill under the trigger's lock (see header).
INSERT INTO public.order_totals(tenant, currency, orders, revenue)
SELECT tenant, public.order_total_currency(data), count(*), sum(public.order_total_amount(data))
FROM public.orders GROUP BY 1, 2;

INSERT INTO public.order_daily_totals(tenant, day, currency, orders, revenue)
SELECT tenant, (created_at AT TIME ZONE 'UTC')::date, public.order_total_currency(data), count(*), sum(public.order_total_amount(data))
FROM public.orders GROUP BY 1, 2, 3;
