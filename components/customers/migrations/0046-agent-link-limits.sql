-- veyndo:no-transaction
-- The limit a customer gives a personal agent is a mandate of the kernel (expand).
--
-- * `agent_links` keeps the terms the customer consented to. `customers_keep_link_limit` keeps the mandate
--   `agent-link:<link>` in step with them, whoever writes them: a link gives it, a change of the controls changes it with its
--   history, and it ends with the link. The history names by reference who did it: the customer, the member of staff who
--   ended it, or the link itself when its agent gave the token back.
-- * A mandate that is new takes over the purchases that still count, dated when they were made.
-- * `agent_link_purchases` keeps the consent and approval of single purchases. What the previous release reserves, places or
--   releases there is counted by a trigger; this release counts in the kernel first, and the trigger finds its row.
-- * The last step does this for every link that stands. Running it again finds the mandates. A shop that is moving takes
--   no writes; its links are taken over by their first purchase after that.
-- * Compatibility: the previous release sees purchases of this one as `placed`, and `released` when given back. Contract:
--   drop `customers_adopt_link_purchase` with its trigger once no such release serves.
CREATE OR REPLACE FUNCTION public.customers_keep_link_limit(link public.agent_links, p_active boolean) RETURNS void
    LANGUAGE plpgsql
    AS $$
DECLARE
    staff text := NULLIF(current_setting('veyndo.actor', true), '');
BEGIN
 IF link.status = 'requested' THEN
  RETURN;
 END IF;
 IF public.kernel_keep_limit(link.tenant, 'agent-link:' || link.id, 'personal_agent',
  CASE WHEN link.approval_mode = 'never' THEN ARRAY['place_order'] ELSE ARRAY['exceed_limit', 'place_order'] END,
  CASE WHEN link.approval_mode = 'always' THEN 0 END, link.order_limit_minor, link.period_limit_minor, link.currency, link.period, p_active,
  CASE WHEN staff = 'agent-link:' || link.id THEN staff WHEN staff ~ '[:@]' THEN 'principal:' || link.customer_id
   ELSE 'principal:' || COALESCE(staff, link.customer_id) END) THEN
  PERFORM public.kernel_adopt_purchase(p.tenant, 'agent-link:' || p.link_id, p.id, COALESCE('order:' || p.order_id, 'purchase:' || p.id),
   p.currency, p.amount_minor, p.created_at)
  FROM public.agent_link_purchases p WHERE p.tenant = link.tenant AND p.link_id = link.id AND p.status IN ('reserved', 'placed');
 END IF;
END $$;

CREATE OR REPLACE FUNCTION public.customers_link_changed() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
 IF TG_OP <> 'DELETE' THEN
  PERFORM public.customers_keep_link_limit(NEW, NEW.status = 'active');
 ELSIF NOT public.veyndo_shop_leaving(OLD.tenant) THEN
  PERFORM public.customers_keep_link_limit(OLD, false);
 END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS agent_links_limit ON public.agent_links;
CREATE TRIGGER agent_links_limit
    AFTER INSERT OR DELETE OR UPDATE OF status, order_limit_minor, period, period_limit_minor, currency, approval_mode ON public.agent_links
    FOR EACH ROW EXECUTE FUNCTION public.customers_link_changed();
-- veyndo:step
-- A purchase counts from its reservation until it is released.
CREATE OR REPLACE FUNCTION public.customers_adopt_link_purchase() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
DECLARE
    name text := 'agent-link:' || NEW.link_id;
BEGIN
 IF NEW.status IN ('reserved', 'placed') THEN
  IF NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = NEW.tenant AND m.id = name) THEN
   PERFORM public.customers_keep_link_limit(l, l.status = 'active') FROM public.agent_links l WHERE l.tenant = NEW.tenant AND l.id = NEW.link_id;
  END IF;
  PERFORM public.kernel_adopt_purchase(NEW.tenant, name, NEW.id, COALESCE('order:' || NEW.order_id, 'purchase:' || NEW.id),
   NEW.currency, NEW.amount_minor, public.economic_now());
 ELSIF NEW.status = 'released' THEN
  PERFORM public.kernel_adopt_return(NEW.tenant, name, NEW.id);
 END IF;
 RETURN NULL;
END $$;

DROP TRIGGER IF EXISTS agent_link_purchases_limit ON public.agent_link_purchases;
CREATE TRIGGER agent_link_purchases_limit AFTER INSERT OR UPDATE OF status ON public.agent_link_purchases
    FOR EACH ROW EXECUTE FUNCTION public.customers_adopt_link_purchase();
-- veyndo:step
-- The end of an order gives back what its purchase counted.
CREATE INDEX CONCURRENTLY IF NOT EXISTS agent_link_purchases_order ON public.agent_link_purchases USING btree (tenant, order_id) WHERE (order_id IS NOT NULL);
-- veyndo:step
DO $$
DECLARE taken integer;
BEGIN
 LOOP
  PERFORM public.customers_keep_link_limit(l.link, (l.link).status = 'active') FROM (
   SELECT k AS link FROM public.agent_links k JOIN public.tenants t ON t.id = k.tenant
   WHERE k.status <> 'requested' AND t.status NOT IN ('moving', 'moved', 'arriving')
    AND NOT EXISTS (SELECT 1 FROM public.kernel_mandates m WHERE m.tenant = k.tenant AND m.id = 'agent-link:' || k.id)
   ORDER BY k.tenant, k.id LIMIT 200 FOR NO KEY UPDATE OF k) l;
  GET DIAGNOSTICS taken = ROW_COUNT;
  COMMIT;
  EXIT WHEN taken = 0;
 END LOOP;
END $$;
