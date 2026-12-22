-- What the open periods of periods.sql counted so far, per unit of the meters.
WITH RECURSIVE measured AS (
  (SELECT u.period_key, u.subscription_id FROM usage_measurements u WHERE u.tenant=$1
   ORDER BY u.period_key DESC, u.subscription_id DESC LIMIT 1)
  UNION ALL
  SELECT n.period_key, n.subscription_id FROM measured m CROSS JOIN LATERAL (
    SELECT u.period_key, u.subscription_id FROM usage_measurements u
    WHERE u.tenant=$1 AND (u.period_key,u.subscription_id)<(m.period_key,m.subscription_id)
    ORDER BY u.period_key DESC, u.subscription_id DESC LIMIT 1) n
), open AS (
  SELECT p.period_key, p.subscription_id
  FROM measured p
  WHERE NOT EXISTS(SELECT 1 FROM usage_period_ratings r
      WHERE r.tenant=$1 AND r.subscription_id=p.subscription_id AND r.period_key=p.period_key)
    AND ($2::text[] IS NULL OR coalesce((
      SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
      WHERE k.tenant=$1 AND (k.id=p.subscription_id OR k.idempotency_key IN (
        p.subscription_id, 'subscription:'||p.subscription_id, 'checkout:order:'||p.subscription_id,
        'checkout:order:'||regexp_replace(p.subscription_id,'^agr_',''),
        'checkout:order:'||(SELECT s.initial_order_id FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=p.subscription_id)))
      ORDER BY k.idempotency_key<>'checkout:order:'||p.subscription_id, k.idempotency_key<>p.subscription_id, k.id LIMIT 1),'')=ANY($2))
)
SELECT u.meter_unit, sum(u.quantity)::bigint AS "units!"
FROM open o JOIN usage_measurements u ON u.tenant=$1 AND u.subscription_id=o.subscription_id AND u.period_key=o.period_key
GROUP BY u.meter_unit ORDER BY u.meter_unit LIMIT 20
