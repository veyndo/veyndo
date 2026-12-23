-- One page of metered periods, newest first: open ones with their readings so far, closed ones with their charge.
-- `measured` walks the index from one period and subscription to the next, so many readings of a period cost one probe.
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
)
SELECT p.period_key AS "period_key!", p.subscription_id AS "subscription_id!",
       CASE WHEN r.period_key IS NULL THEN 'open' ELSE 'rated' END AS "state!",
       coalesce(t.units,r.total_units,0) AS "total_units!", coalesce(t.meter_unit,r.pricing_terms->>'unit') AS "meter_unit?",
       t.source AS "source?", r.included_units AS "included_units?", r.overage_units AS "overage_units?",
       r.total_minor AS "total_minor?", r.currency AS "currency?", r.tariff_version AS "tariff_version?",
       EXISTS (SELECT 1 FROM jsonb_array_elements(coalesce(
         (SELECT a.terms FROM kernel_agreement_terms a WHERE a.tenant=$1 AND a.agreement_id=o.id ORDER BY a.terms_seq DESC LIMIT 1),
         o.terms)->'positions') agreed WHERE agreed ? 'tariff') AS "priced!",
       c.closed_by AS "closed_by?", o.model_lock_id AS "model_lock?"
FROM periods p
LEFT JOIN usage_period_ratings r ON r.tenant=$1 AND r.subscription_id=p.subscription_id AND r.period_key=p.period_key
LEFT JOIN LATERAL (
  SELECT k.id, k.model_lock_id, k.terms FROM kernel_agreements k WHERE k.tenant=$1 AND (k.id=p.subscription_id OR k.idempotency_key IN (
    p.subscription_id, 'subscription:'||p.subscription_id, 'checkout:order:'||p.subscription_id,
    'checkout:order:'||regexp_replace(p.subscription_id,'^agr_',''),
    'checkout:order:'||(SELECT s.initial_order_id FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=p.subscription_id)))
  ORDER BY k.idempotency_key<>'checkout:order:'||p.subscription_id, k.idempotency_key<>p.subscription_id, k.id LIMIT 1) o ON true
LEFT JOIN LATERAL (
  SELECT sum(u.quantity)::bigint AS units, max(u.meter_unit) AS meter_unit, max(u.source) AS source FROM usage_measurements u
  WHERE u.tenant=$1 AND u.subscription_id=p.subscription_id AND u.period_key=p.period_key) t ON true
LEFT JOIN LATERAL (
  SELECT CASE WHEN e.actor='shop:worker' THEN 'shop' ELSE 'member' END AS closed_by FROM kernel_state_events e
  WHERE e.tenant=$1 AND e.entity_kind='meter_period' AND e.event_type='meter.closed'
    AND e.entity_id IN (o.id||'|'||p.period_key, o.id||'|'||p.subscription_id||':'||p.period_key) LIMIT 1) c ON r.period_key IS NOT NULL
WHERE ($2::text[] IS NULL OR coalesce(split_part(o.model_lock_id,'@',1),'')=ANY($2))
  AND ($3::text[] IS NULL OR (CASE WHEN r.period_key IS NULL THEN 'open' ELSE 'rated' END)=ANY($3))
  AND ($4::text[] IS NULL OR p.subscription_id=ANY($4) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($4) OR EXISTS(
    SELECT 1 FROM payment_subscriptions s WHERE s.tenant=$1 AND s.id=p.subscription_id AND s.initial_order_id=ANY($4)))
  AND ($5::text IS NULL OR strpos(lower(p.subscription_id||' '||p.period_key),lower($5))>0)
  AND ($6::text IS NULL OR (p.period_key,p.subscription_id)<($6,$7))
ORDER BY p.period_key DESC, p.subscription_id DESC LIMIT $8
