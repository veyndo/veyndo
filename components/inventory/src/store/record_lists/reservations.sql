-- One page of booked windows with the model of the order each belongs to. `$10` reads the newest ones in their order; any
-- other list finds its matches first and orders them. A window a cart holds is held until it ends or an order takes it.
-- `$14` are the orders the text finds.
WITH matching AS MATERIALIZED (
  (SELECT a.id, (-1000000*extract(epoch FROM a.created_at))::bigint AS place
   FROM capacity_allocations a
   WHERE $10::boolean AND a.tenant=$1 AND ($3::text[] IS NULL OR (CASE WHEN a.state='committed' AND a.order_id IS NULL AND a.expires_at IS NOT NULL
       THEN CASE WHEN a.expires_at>(SELECT economic_now()) THEN 'tentative' ELSE 'released' END ELSE a.state END)=ANY($3))
     AND ($11::bigint IS NULL OR (a.created_at,a.id)<(to_timestamp(-$11::bigint/1000000.0),$12::text))
   ORDER BY a.created_at DESC, a.id DESC LIMIT $13)
  UNION ALL
  (SELECT a.id, CASE $8::text WHEN 'start' THEN $9::bigint*a.starts_at WHEN 'end' THEN $9::bigint*a.ends_at
      ELSE ($9::bigint*1000000*extract(epoch FROM a.created_at))::bigint END
   FROM capacity_allocations a
   LEFT JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=a.order_id AND m.rank<=1
   WHERE NOT $10::boolean AND a.tenant=$1
     AND ($2::text[] IS NULL OR m.model_id=ANY($2) OR (m.model_id IS NULL AND ''=ANY($2)))
     AND ($3::text[] IS NULL OR (CASE WHEN a.state='committed' AND a.order_id IS NULL AND a.expires_at IS NOT NULL
       THEN CASE WHEN a.expires_at>(SELECT economic_now()) THEN 'tentative' ELSE 'released' END ELSE a.state END)=ANY($3))
     AND ($4::text[] IS NULL OR a.order_id=ANY($4))
     AND ($5::text IS NULL OR a.order_id=ANY($14::text[]) OR strpos(lower(a.id||' '||coalesce(a.order_id,'')||' '||a.resource_key),lower($5))>0)
     AND ($6::bigint IS NULL OR a.ends_at>=$6)
     AND ($7::bigint IS NULL OR a.ends_at<$7))
), listed AS (
  SELECT id, place FROM matching
  WHERE $11::bigint IS NULL OR place>$11 OR (place=$11 AND id<$12::text)
  ORDER BY place, id DESC LIMIT $13
)
SELECT a.id, a.resource_key, a.order_id, a.starts_at, a.ends_at, a.quantity,
       (CASE WHEN a.state='committed' AND a.order_id IS NULL AND a.expires_at IS NOT NULL
         THEN CASE WHEN a.expires_at>(SELECT economic_now()) THEN 'tentative' ELSE 'released' END ELSE a.state END) AS "state!",
       CASE WHEN a.state='committed' AND a.order_id IS NULL AND a.expires_at>(SELECT economic_now()) THEN extract(epoch FROM a.expires_at)::bigint END AS held_until,
       extract(epoch FROM a.created_at)::bigint AS "created_at!", o.model_lock_id AS "model_lock?", l.place AS "place!"
FROM listed l
JOIN capacity_allocations a ON a.tenant=$1 AND a.id=l.id
LEFT JOIN LATERAL (
  SELECT g.model_lock_id FROM kernel_agreement_names m JOIN kernel_agreements g ON g.tenant=$1 AND g.id=m.agreement_id
  WHERE m.tenant=$1 AND m.name=a.order_id AND m.rank<=1) o ON true
ORDER BY l.place, l.id DESC
