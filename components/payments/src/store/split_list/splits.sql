-- One page of splits with the model of the order each belongs to. A split is open while the share of somebody else waits
-- to be paid out (the marketplace's share is the shop's own money); refunded when refunds took back all that waited.
-- `$8` reads the newest ones in their order; any other list finds its matches first and orders them. The money of a
-- billed period has a split of its own, `{order}:usage:{period}`.
WITH matching AS MATERIALIZED (
  (SELECT s.order_id, (-1000000*extract(epoch FROM s.created_at))::bigint AS place
   FROM order_settlement_splits s
   WHERE $8::boolean AND s.tenant=$1
     AND ($3::text[] IS NULL OR (CASE WHEN NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
       WHERE (h->>'shareMinor')::bigint>0 AND h->>'role' IS DISTINCT FROM 'platform' AND NOT s.released_parties ? (h->>'partyId')) THEN 'released'
       WHEN s.refunded_minor>=s.gross_minor THEN 'refunded' ELSE 'open' END)=ANY($3))
     AND ($9::bigint IS NULL OR (s.created_at,s.order_id)<(to_timestamp(-$9::bigint/1000000.0),$10::text))
   ORDER BY s.created_at DESC, s.order_id DESC LIMIT $11)
  UNION ALL
  (SELECT s.order_id, ($7::bigint*1000000*extract(epoch FROM s.created_at))::bigint
   FROM order_settlement_splits s
   LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
   WHERE NOT $8::boolean AND s.tenant=$1
     AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
     AND ($3::text[] IS NULL OR (CASE WHEN NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
       WHERE (h->>'shareMinor')::bigint>0 AND h->>'role' IS DISTINCT FROM 'platform' AND NOT s.released_parties ? (h->>'partyId')) THEN 'released'
       WHEN s.refunded_minor>=s.gross_minor THEN 'refunded' ELSE 'open' END)=ANY($3))
     AND ($4::text[] IS NULL OR s.order_id=ANY($4))
     AND ($5::text IS NULL OR strpos(lower(s.order_id||' '||coalesce(
       (SELECT string_agg(h->>'partyId',' ') FROM jsonb_array_elements(s.shares) h),'')),lower($5))>0)
     AND ($6::text IS NULL OR s.shares @> jsonb_build_array(jsonb_build_object('partyId',$6::text))))
), listed AS (
  SELECT order_id, place FROM matching
  WHERE $9::bigint IS NULL OR place>$9 OR (place=$9 AND order_id<$10::text)
  ORDER BY place, order_id DESC LIMIT $11
)
SELECT s.order_id, s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor, s.revision,
       CASE WHEN NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
         WHERE (h->>'shareMinor')::bigint>0 AND h->>'role' IS DISTINCT FROM 'platform' AND NOT s.released_parties ? (h->>'partyId')) THEN 'released'
         WHEN s.refunded_minor>=s.gross_minor THEN 'refunded' ELSE 'open' END AS "state!",
       extract(epoch FROM s.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?", l.place AS "place!"
FROM listed l
JOIN order_settlement_splits s ON s.tenant=$1 AND s.order_id=l.order_id
LEFT JOIN LATERAL (
  SELECT a.model_lock_id FROM kernel_agreement_names m JOIN kernel_agreements a ON a.tenant=$1 AND a.id=m.agreement_id
  WHERE m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1) o ON true
ORDER BY l.place, l.order_id DESC
