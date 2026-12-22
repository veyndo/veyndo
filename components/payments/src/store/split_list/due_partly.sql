-- Splits with a refund of which some partners were paid and others still wait.
SELECT s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor
FROM order_settlement_splits s
WHERE s.tenant=$1 AND s.refunded_minor>0 AND s.refunded_minor<s.gross_minor AND s.released_parties<>'[]'::jsonb
  AND EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND NOT s.released_parties ? (h->>'partyId'))
  AND ($2::text[] IS NULL OR coalesce((
    SELECT split_part(k.model_lock_id,'@',1) FROM kernel_agreements k
    WHERE k.tenant=s.tenant AND k.idempotency_key IN ('checkout:order:'||s.order_id, s.order_id)
    ORDER BY k.idempotency_key=s.order_id LIMIT 1),'')=ANY($2))
