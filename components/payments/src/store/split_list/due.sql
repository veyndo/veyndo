-- The shares that wait to be paid out, per currency.
SELECT s.currency, max(s.currency_scale) AS "currency_scale!", count(*) AS "shares!",
       sum((h->>'shareMinor')::bigint)::bigint AS "amount_minor!"
FROM order_settlement_splits s CROSS JOIN LATERAL jsonb_array_elements(s.shares) h
WHERE s.tenant=$1 AND (h->>'shareMinor')::bigint>0 AND NOT s.released_parties ? (h->>'partyId')
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=s.tenant AND k.idempotency_key IN ('checkout:order:'||s.order_id, s.order_id)
    ORDER BY k.idempotency_key=s.order_id LIMIT 1),'')=ANY($2))
GROUP BY s.currency ORDER BY s.currency
