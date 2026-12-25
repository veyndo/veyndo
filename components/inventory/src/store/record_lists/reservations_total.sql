-- How many booked windows the filter of reservations.sql matches on all pages.
SELECT count(*) AS "total!"
FROM capacity_allocations a
LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=a.order_id AND m.rank<=1
WHERE a.tenant=$1
  AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
  AND ($3::text[] IS NULL OR (CASE WHEN a.state='committed' AND a.order_id IS NULL AND a.expires_at IS NOT NULL
    THEN CASE WHEN a.expires_at>(SELECT economic_now()) THEN 'tentative' ELSE 'released' END ELSE a.state END)=ANY($3))
  AND ($4::text[] IS NULL OR a.order_id=ANY($4))
  AND ($5::text IS NULL OR a.order_id=ANY($8::text[]) OR strpos(lower(a.id||' '||coalesce(a.order_id,'')||' '||a.resource_key),lower($5))>0)
  AND ($6::bigint IS NULL OR a.ends_at>=$6)
  AND ($7::bigint IS NULL OR a.ends_at<$7)
