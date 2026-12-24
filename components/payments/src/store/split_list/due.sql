-- The shares that wait to be paid out to others and what they still get, per currency; the marketplace's share is the
-- shop's own money. A refunded split of which one party is paid already or keeps its share is left to due_partly.sql.
SELECT s.currency, max(s.currency_scale) AS "currency_scale!", sum(w.shares)::bigint AS "shares!",
       sum(w.amount-s.refunded_minor)::bigint AS "amount_minor!"
FROM order_settlement_splits s
CROSS JOIN LATERAL (SELECT count(*) FILTER(WHERE p.is_paid_out AND NOT s.released_parties ? (h->>'partyId')) AS shares,
    sum((h->>'shareMinor')::bigint) FILTER(WHERE p.is_paid_out AND NOT s.released_parties ? (h->>'partyId')) AS amount,
    coalesce(bool_or(NOT p.is_paid_out),false) AS own
  FROM jsonb_array_elements(s.shares) h CROSS JOIN LATERAL settlement_share_is_paid_out(h) AS p(is_paid_out)
  WHERE (h->>'shareMinor')::bigint>0) w
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1 AND w.shares>0 AND (s.refunded_minor=0 OR (s.refunded_minor<s.gross_minor AND s.released_parties='[]'::jsonb AND NOT w.own))
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
GROUP BY s.currency ORDER BY s.currency
