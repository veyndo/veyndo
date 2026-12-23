-- Splits with a refund of which some partners were paid and others still wait.
SELECT s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor
FROM order_settlement_splits s
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=s.order_id AND m.rank<=1
WHERE s.tenant=$1 AND s.refunded_minor>0 AND s.refunded_minor<s.gross_minor AND s.released_parties<>'[]'::jsonb
  AND EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND NOT s.released_parties ? (h->>'partyId'))
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
