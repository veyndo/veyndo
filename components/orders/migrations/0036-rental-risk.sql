-- Why a rental needs attention now (expand): one rule for the list, its number of matches and a saved view.
--
-- * `overdue`: handed over and its agreed end is past. `needed`: handed over, and a booking of the same resource starts
--   within a day after the agreed end that the pool cannot serve while the rented thing is out. `not_collected`:
--   reserved and its agreed start is past. A window held for a cart counts until its hold is over.
-- * `needed_at` is the start of the first such booking. For an overdue rental it is the first one from yesterday on, so
--   a rental that is out for years reads as few bookings as one that is due today.
-- * A plain SQL function, so the planner reads it as part of the query. Callers write a fallback as CASE: under row
--   level security the planner does not search an index with COALESCE. The previous release does not call it.
CREATE OR REPLACE FUNCTION public.order_rental_risk(p_tenant text, p_state text, p_window text, p_resource text, p_quantity integer, p_start bigint, p_end bigint, p_now bigint)
    RETURNS TABLE(risk text, needed_at bigint)
    LANGUAGE sql STABLE ROWS 1
    AS $$
 SELECT CASE WHEN p_state = 'handed_over' AND p_end < p_now THEN 'overdue'
             WHEN p_state = 'handed_over' AND n.starts_at IS NOT NULL THEN 'needed'
             WHEN p_state = 'reserved' AND p_start < p_now THEN 'not_collected' END,
        n.starts_at
 FROM (SELECT (
  SELECT min(b.starts_at) FROM public.capacity_allocations b
  JOIN public.capacity_pools p ON p.tenant = b.tenant AND p.resource_key = b.resource_key
  WHERE p_state = 'handed_over' AND b.tenant = p_tenant AND b.resource_key = p_resource AND b.id IS DISTINCT FROM p_window
   AND b.state <> 'released' AND (b.order_id IS NOT NULL OR b.expires_at IS NULL OR b.expires_at > to_timestamp(p_now)) AND b.ends_at > greatest(p_end, p_now - 86400)
   AND b.starts_at >= greatest(p_end, p_now - 86400) AND b.starts_at < greatest(p_end, p_now) + 86400
   AND p_quantity + (SELECT coalesce(sum(t.quantity), 0) FROM public.capacity_allocations t
    WHERE t.tenant = p_tenant AND t.resource_key = p_resource AND t.id IS DISTINCT FROM p_window AND t.state <> 'released'
     AND (t.order_id IS NOT NULL OR t.expires_at IS NULL OR t.expires_at > to_timestamp(p_now)) AND t.starts_at <= b.starts_at AND t.ends_at > b.starts_at) > p.total_capacity
 ) AS starts_at) n
$$;
