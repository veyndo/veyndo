-- What the open periods of periods.sql counted so far, per unit of the meters, in the order of the units.
SELECT u.meter_unit, sum(u.quantity)::bigint AS "units!"
FROM usage_periods p
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=p.subscription_id
LEFT JOIN payment_subscriptions s ON s.tenant=$1 AND s.id=p.subscription_id
LEFT JOIN kernel_agreement_names i ON i.tenant=$1 AND i.name=s.initial_order_id AND i.rank<=1
JOIN usage_measurements u ON u.tenant=$1 AND u.subscription_id=p.subscription_id AND u.period_key=p.period_key
WHERE p.tenant=$1 AND NOT p.rated
  AND ($2::text[] IS NULL OR coalesce(m.model_id,i.model_id,'')=ANY($2))
  AND ($3::text IS NULL OR u.meter_unit>$3)
GROUP BY u.meter_unit ORDER BY u.meter_unit LIMIT $4
