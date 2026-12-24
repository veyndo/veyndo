-- The shares that wait to be paid out to others and what they still get, per currency; the marketplace's share is the
-- shop's own money. A refunded split of which one party is paid already or keeps its share is left to due_partly.sql, and so
-- is one that pays a partner again.
SELECT s.currency, max(s.currency_scale) AS "currency_scale!", sum(w.shares)::bigint AS "shares!",
       sum(w.amount-s.refunded_minor)::bigint AS "amount_minor!"
FROM order_settlement_splits s
CROSS JOIN LATERAL (SELECT count(*) FILTER(WHERE p.is_paid AND NOT s.released_parties ? (h->>'partyId')) AS shares,
    sum((h->>'shareMinor')::bigint) FILTER(WHERE p.is_paid AND NOT s.released_parties ? (h->>'partyId')) AS amount,
    coalesce(bool_or(NOT p.is_paid),false) AS own
  FROM jsonb_array_elements(s.shares) h CROSS JOIN LATERAL (SELECT settlement_paid_parties(h)<>'[]'::jsonb AS is_paid) p
  WHERE (h->>'shareMinor')::bigint>0) w
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1 AND w.shares>0 AND (s.refunded_minor=0 OR (s.refunded_minor<s.gross_minor AND s.released_parties='[]'::jsonb AND NOT w.own))
  AND NOT jsonb_path_exists(s.owed_back, '$.* ? (@ < 0)')
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
GROUP BY s.currency ORDER BY s.currency
