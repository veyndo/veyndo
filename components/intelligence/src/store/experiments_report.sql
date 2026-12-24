-- The net payment of every assigned cart after refunds, until the end of the settlement period; $4 reads a private sandbox.
-- An experiment runs in real time. The orders of a sandbox with its own clock have other dates, so they count by their cart alone.
SELECT x.arm,x.baseline,coalesce(p.net_minor,0)::bigint AS "net_minor!",coalesce(p.invalid_currency,false) AS "invalid_currency!"
FROM intelligence_assignments x
JOIN intelligence_experiments e ON e.tenant=x.tenant AND e.id=x.experiment_id
LEFT JOIN LATERAL (
 SELECT sum(greatest(paid.captured_minor-paid.refunded_minor,0)) FILTER(WHERE paid.currency=$3) AS net_minor,bool_or(paid.currency<>$3) AS invalid_currency
 FROM orders o CROSS JOIN LATERAL intelligence_order_payment(o.tenant,o.id,$4) paid
 WHERE o.tenant=x.tenant AND o.cart_id=x.cart_id AND paid.captured_minor IS NOT NULL
 AND (keeps_own_time(o.tenant) OR o.created_at>=x.created_at AND paid.confirmed_at>=x.created_at
  AND greatest(o.created_at,paid.confirmed_at)<=e.ends_at+((e.data->>'settlementDays')::integer*interval '1 day'))
) p ON true
WHERE x.tenant=$1 AND x.experiment_id=$2 ORDER BY x.cart_id LIMIT 10000
