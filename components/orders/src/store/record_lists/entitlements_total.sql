-- How many access rights the filter of entitlements.sql matches on all pages.
SELECT count(*) AS "total!"
FROM order_entitlements e
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=e.order_id AND m.rank<=1
WHERE e.tenant=$1
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
  AND ($3::text[] IS NULL OR (CASE WHEN e.state='active' AND e.valid_until<=extract(epoch FROM economic_now())::bigint
    THEN 'expired' ELSE e.state END)=ANY($3))
  AND ($4::text[] IS NULL OR e.order_id=ANY($4))
  AND ($5::text IS NULL OR e.order_id=ANY($6::text[]) OR strpos(lower(e.id||' '||e.order_id||' '||e.subject_id||' '||e.holder_id),lower($5))>0)
