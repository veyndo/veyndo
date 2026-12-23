-- One page of capacity pools by name, with what is taken at this moment and how many bookings are not over yet.
SELECT p.resource_key, p.total_capacity, p.unit,
       coalesce((SELECT sum(a.quantity) FROM capacity_allocations a WHERE a.tenant=p.tenant AND a.resource_key=p.resource_key
         AND a.state<>'released' AND a.starts_at<=n.at AND a.ends_at>n.at
         AND (a.order_id IS NOT NULL OR a.expires_at IS NULL OR a.expires_at>n.now)),0)::bigint AS "taken!",
       (SELECT count(*) FROM capacity_allocations a WHERE a.tenant=p.tenant AND a.resource_key=p.resource_key
         AND a.state<>'released' AND a.ends_at>n.at
         AND (a.order_id IS NOT NULL OR a.expires_at IS NULL OR a.expires_at>n.now)) AS "upcoming!"
FROM capacity_pools p, (SELECT economic_now() AS now, extract(epoch FROM economic_now())::bigint AS at) n
WHERE p.tenant=$1
  AND ($2::text IS NULL OR strpos(lower(p.resource_key),lower($2))>0)
  AND ($3::text IS NULL OR p.resource_key>$3)
ORDER BY p.resource_key LIMIT $4
