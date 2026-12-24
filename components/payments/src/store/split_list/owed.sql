-- What partners owe back per currency because a refund came after their payout, less what they paid back.
SELECT s.currency, max(s.currency_scale) AS "currency_scale!", count(*) AS "shares!", sum(d.value::bigint)::bigint AS "amount_minor!"
FROM order_settlement_splits s
CROSS JOIN LATERAL jsonb_each_text(s.owed_back) d
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1 AND jsonb_path_exists(s.owed_back, '$.* ? (@ > 0)') AND d.value::bigint>0
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
GROUP BY s.currency ORDER BY s.currency
