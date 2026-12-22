-- The shares that wait to be paid out and what they still get, per currency. A split of which some partners were paid
-- before a refund is left to due_partly.sql.
SELECT s.currency, max(s.currency_scale) AS "currency_scale!", sum(w.shares)::bigint AS "shares!",
       sum(w.amount-s.refunded_minor)::bigint AS "amount_minor!"
FROM order_settlement_splits s
CROSS JOIN LATERAL (SELECT count(*) AS shares, sum((h->>'shareMinor')::bigint) AS amount FROM jsonb_array_elements(s.shares) h
  WHERE (h->>'shareMinor')::bigint>0 AND NOT s.released_parties ? (h->>'partyId')) w
WHERE s.tenant=$1 AND w.shares>0 AND s.refunded_minor<s.gross_minor AND (s.refunded_minor=0 OR s.released_parties='[]'::jsonb)
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=s.tenant AND k.idempotency_key IN ('checkout:order:'||s.order_id, s.order_id)
    ORDER BY k.idempotency_key=s.order_id LIMIT 1),'')=ANY($2))
GROUP BY s.currency ORDER BY s.currency
