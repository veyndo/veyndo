-- How many metered periods the filter of periods.sql matches on all pages.
SELECT count(*) AS "total!"
FROM usage_periods p
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=p.subscription_id
LEFT JOIN payment_subscriptions s ON s.tenant=$1 AND s.id=p.subscription_id
LEFT JOIN kernel_agreement_names i ON i.tenant=$1 AND i.name=s.initial_order_id AND i.rank<=1
WHERE p.tenant=$1
  AND ($2::text[] IS NULL OR coalesce(m.model_id,i.model_id,'')=ANY($2))
  AND ($3::text[] IS NULL OR (CASE WHEN p.rated THEN 'rated' ELSE 'open' END)=ANY($3))
  AND ($4::text[] IS NULL OR p.subscription_id=ANY($4) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($4) OR s.initial_order_id=ANY($4))
  AND ($5::text IS NULL OR p.subscription_id=ANY($6::text[]) OR regexp_replace(p.subscription_id,'^(agr_|subscription:|checkout:order:)','')=ANY($6) OR s.initial_order_id=ANY($6)
    OR strpos(lower(p.subscription_id||' '||p.period_key),lower($5))>0)
