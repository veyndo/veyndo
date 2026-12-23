-- Splits with a refund that not everyone bears who still waits: some partners were paid, or the marketplace has a share.
SELECT s.currency, s.currency_scale, s.gross_minor, s.shares, s.released_parties, s.refunded_minor
FROM order_settlement_splits s
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1 AND s.refunded_minor>0 AND s.refunded_minor<s.gross_minor
  AND (s.released_parties<>'[]'::jsonb OR EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND h->>'role'='platform'))
  AND EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND h->>'role' IS DISTINCT FROM 'platform' AND NOT s.released_parties ? (h->>'partyId'))
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
