-- How many agreements the filter of agreements.sql matches on all pages.
SELECT count(*) AS "total!"
FROM business_model_agreements a
WHERE a.tenant=$1
  AND ($2::text[] IS NULL OR a.model_id=ANY($2))
  AND ($3::text[] IS NULL OR a.status=ANY($3))
  AND ($4::text[] IS NULL OR a.agreement_id=ANY($4) OR (starts_with(a.agreement_id,'agr_') AND substr(a.agreement_id,5)=ANY($4)))
  AND ($5::text IS NULL OR a.agreement_id=ANY($6::text[]) OR (starts_with(a.agreement_id,'agr_') AND substr(a.agreement_id,5)=ANY($6))
    OR strpos(lower(a.agreement_id||' '||a.model_id),lower($5))>0)
