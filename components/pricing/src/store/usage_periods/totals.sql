-- How many metered periods the filter of periods.sql matches on all pages.
WITH RECURSIVE measured AS (
  (SELECT u.period_key, u.subscription_id FROM usage_measurements u WHERE u.tenant=$1
   ORDER BY u.period_key DESC, u.subscription_id DESC LIMIT 1)
  UNION ALL
  SELECT n.period_key, n.subscription_id FROM measured m CROSS JOIN LATERAL (
    SELECT u.period_key, u.subscription_id FROM usage_measurements u
    WHERE u.tenant=$1 AND (u.period_key,u.subscription_id)<(m.period_key,m.subscription_id)
    ORDER BY u.period_key DESC, u.subscription_id DESC LIMIT 1) n
), periods AS (
  SELECT period_key, subscription_id FROM measured
  UNION SELECT r.period_key, r.subscription_id FROM usage_period_ratings r WHERE r.tenant=$1
), matching AS (
  SELECT p.period_key, p.subscription_id
  FROM periods p
  LEFT JOIN usage_period_ratings r ON r.tenant=$1 AND r.subscription_id=p.subscription_id AND r.period_key=p.period_key
  WHERE ($2::text[] IS NULL OR coalesce((
      SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
      WHERE k.tenant=$1 AND (k.id=p.subscription_id OR k.idempotency_key IN (
        p.subscription_id, 'subscription:'||p.subscription_id, 'checkout:order:'||p.subscription_id,
        'checkout:order:'||regexp_replace(p.subscription_id,'^agr_',''),
        'checkout:order:'||(SELECT s.initial_order_id FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=p.subscription_id)))
      ORDER BY k.idempotency_key<>'checkout:order:'||p.subscription_id, k.idempotency_key<>p.subscription_id, k.id LIMIT 1),'')=ANY($2))
    AND ($3::text[] IS NULL OR (CASE WHEN r.period_key IS NULL THEN 'open' ELSE 'rated' END)=ANY($3))
    AND ($4::text[] IS NULL OR p.subscription_id=ANY($4) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($4) OR EXISTS(
    SELECT 1 FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=p.subscription_id AND s.initial_order_id=ANY($4)))
    AND ($5::text IS NULL OR strpos(lower(p.subscription_id||' '||p.period_key),lower($5))>0)
)
SELECT count(*) AS "total!" FROM matching
