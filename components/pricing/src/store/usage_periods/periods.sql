-- One page of metered periods, newest first: open ones with their readings so far, closed ones with their charge. A period
-- belongs to the agreement its subscription names, else to the one of the order the subscription began with.
WITH listed AS MATERIALIZED (
SELECT p.period_key, p.subscription_id, p.rated, coalesce(m.agreement_id,i.agreement_id) AS agreement_id
FROM usage_periods p
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=p.subscription_id
LEFT JOIN payment_subscriptions s ON s.tenant=$1 AND s.id=p.subscription_id
LEFT JOIN kernel_agreement_names i ON i.tenant=$1 AND i.name=s.initial_order_id AND i.rank<=1
WHERE p.tenant=$1
  AND ($2::text[] IS NULL OR coalesce(m.model_id,i.model_id,'')=ANY($2))
  AND ($3::text[] IS NULL OR (CASE WHEN p.rated THEN 'rated' ELSE 'open' END)=ANY($3))
  AND ($4::text[] IS NULL OR p.subscription_id=ANY($4) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($4) OR s.initial_order_id=ANY($4))
  AND ($5::text IS NULL OR p.subscription_id=ANY($9::text[]) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($9) OR s.initial_order_id=ANY($9)
    OR strpos(lower(p.subscription_id||' '||p.period_key),lower($5))>0)
  AND ($6::text IS NULL OR (p.period_key,p.subscription_id)<($6,$7))
ORDER BY p.period_key DESC, p.subscription_id DESC LIMIT $8
)
SELECT p.period_key AS "period_key!", p.subscription_id AS "subscription_id!",
       CASE WHEN p.rated THEN 'rated' ELSE 'open' END AS "state!",
       coalesce(t.units,r.total_units,0)::bigint AS "total_units!", coalesce(t.meter_unit,r.pricing_terms->>'unit') AS "meter_unit?",
       t.source AS "source?", coalesce(t.meters,'[]') AS "meters!", r.included_units AS "included_units?",
       r.overage_units AS "overage_units?", r.total_minor AS "total_minor?", r.currency AS "currency?",
       CASE WHEN c.closed_by IS NOT NULL THEN coalesce((SELECT sum(l.balance_minor) FROM kernel_ledger_accounts l
         WHERE l.tenant=$1 AND l.id IN ('acct:usage_cash:'||o.id||':'||p.period_key||':'||r.currency,
           'acct:usage_cash:'||o.id||':'||p.subscription_id||':'||p.period_key||':'||r.currency)),0)::bigint END AS "paid_minor?",
       r.tariff_version AS "tariff_version?", r.pricing_terms->'bill'->'rated' AS "positions?",
       EXISTS (SELECT 1 FROM jsonb_array_elements(coalesce(
         (SELECT a.terms FROM kernel_agreement_terms a WHERE a.tenant=$1 AND a.agreement_id=o.id ORDER BY a.terms_seq DESC LIMIT 1),
         o.terms)->'positions') agreed WHERE agreed ? 'tariff') AS "priced!",
       c.closed_by AS "closed_by?", o.model_lock_id AS "model_lock?"
FROM listed p
LEFT JOIN usage_period_ratings r ON r.tenant=$1 AND r.subscription_id=p.subscription_id AND r.period_key=p.period_key
LEFT JOIN kernel_agreements o ON o.tenant=$1 AND o.id=p.agreement_id
LEFT JOIN LATERAL (
  SELECT sum(c.units) AS units, CASE WHEN count(DISTINCT c.meter_unit)=1 THEN max(c.meter_unit) END AS meter_unit,
         CASE WHEN count(DISTINCT c.source)=1 THEN max(c.source) END AS source,
         jsonb_agg(jsonb_build_object('source',c.source,'unit',c.meter_unit,'units',c.units) ORDER BY c.source,c.meter_unit) AS meters
  FROM (SELECT u.source, u.meter_unit, sum(u.quantity)::bigint AS units FROM usage_measurements u
    WHERE u.tenant=$1 AND u.subscription_id=p.subscription_id AND u.period_key=p.period_key GROUP BY u.source, u.meter_unit) c) t ON true
LEFT JOIN LATERAL (
  SELECT CASE WHEN e.actor='shop:worker' THEN 'shop' ELSE 'member' END AS closed_by FROM kernel_state_events e
  WHERE e.tenant=$1 AND e.entity_kind='meter_period' AND e.event_type='meter.closed'
    AND e.entity_id IN (o.id||'|'||p.period_key, o.id||'|'||p.subscription_id||':'||p.period_key) LIMIT 1) c ON r.period_key IS NOT NULL
ORDER BY p.period_key DESC, p.subscription_id DESC
