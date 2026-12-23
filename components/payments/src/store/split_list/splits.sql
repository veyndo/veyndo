-- One page of splits, newest first, with the model of the order each belongs to. A split is open while a share waits to be paid out;
-- refunded when refunds took back all that waited.
SELECT s.order_id, s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor, s.revision,
       w.state AS "state!",
       extract(epoch FROM s.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?"
FROM order_settlement_splits s
CROSS JOIN LATERAL (SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND NOT s.released_parties ? (h->>'partyId')) THEN 'released'
  WHEN s.refunded_minor>=s.gross_minor THEN 'refunded' ELSE 'open' END AS state) w
LEFT JOIN LATERAL (
  SELECT k.model_lock_id FROM kernel_agreements k
  WHERE k.tenant=s.tenant AND k.idempotency_key IN ('checkout:order:'||s.order_id, s.order_id)
  ORDER BY k.idempotency_key=s.order_id LIMIT 1) o ON true
WHERE s.tenant=$1
  AND ($2::text[] IS NULL OR coalesce(split_part(o.model_lock_id,'@',1),'')=ANY($2))
  AND ($3::text[] IS NULL OR w.state=ANY($3))
  AND ($4::text[] IS NULL OR s.order_id=ANY($4))
  AND ($5::text IS NULL OR strpos(lower(s.order_id||' '||coalesce(
    (SELECT string_agg(h->>'partyId',' ') FROM jsonb_array_elements(s.shares) h),'')),lower($5))>0)
  AND ($6::text IS NULL OR s.shares @> jsonb_build_array(jsonb_build_object('partyId',$6::text)))
  AND ($7::text IS NULL OR (s.created_at,s.order_id)<(
    SELECT c.created_at,c.order_id FROM order_settlement_splits c WHERE c.tenant=$1 AND c.order_id=$7))
ORDER BY s.created_at DESC, s.order_id DESC LIMIT $8
