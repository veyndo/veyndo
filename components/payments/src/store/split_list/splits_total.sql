-- How many splits the filter of splits.sql matches on all pages.
SELECT count(*) AS "total!"
FROM order_settlement_splits s
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=split_part(s.order_id,':usage:',1) AND m.rank<=1
WHERE s.tenant=$1
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
  AND ($3::text[] IS NULL OR settlement_split_state(s.gross_minor,s.refunded_minor,s.shares,s.released_parties,s.owed_back)=ANY($3)
    OR ('to_recover'=ANY($3) AND jsonb_path_exists(s.owed_back, '$.* ? (@ > 0)')))
  AND ($4::text[] IS NULL OR s.order_id=ANY($4))
  AND ($5::text IS NULL OR split_part(s.order_id,':usage:',1)=ANY($7::text[]) OR strpos(lower(s.order_id||' '||coalesce(
    (SELECT string_agg(h->>'partyId',' ') FROM jsonb_array_elements(s.shares) h),'')),lower($5))>0)
  AND ($6::text IS NULL OR s.shares @> jsonb_build_array(jsonb_build_object('partyId',$6::text)))
