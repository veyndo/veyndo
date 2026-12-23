-- How many splits the filter of splits.sql matches on all pages.
SELECT count(*) AS "total!"
FROM order_settlement_splits s
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
  AND ($3::text[] IS NULL OR (CASE WHEN NOT EXISTS(SELECT 1 FROM jsonb_array_elements(s.shares) h
    WHERE (h->>'shareMinor')::bigint>0 AND h->>'role' IS DISTINCT FROM 'platform' AND NOT s.released_parties ? (h->>'partyId')) THEN 'released'
    WHEN s.refunded_minor>=s.gross_minor THEN 'refunded' ELSE 'open' END)=ANY($3))
  AND ($4::text[] IS NULL OR s.order_id=ANY($4))
  AND ($5::text IS NULL OR strpos(lower(s.order_id||' '||coalesce(
    (SELECT string_agg(h->>'partyId',' ') FROM jsonb_array_elements(s.shares) h),'')),lower($5))>0)
  AND ($6::text IS NULL OR s.shares @> jsonb_build_array(jsonb_build_object('partyId',$6::text)))
