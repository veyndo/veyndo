-- The next booked times of the orders a partner takes part in. The offer an agreement was made on names the partners who get
-- a share, also those of a composition inside it; `$3` are the orders somebody gave the partner a share of by hand.
WITH theirs AS MATERIALIZED (
  SELECT o.id, o.offer_version FROM kernel_offers o
  WHERE o.tenant=$1 AND jsonb_path_exists(o.parameters, '$.**.shares[*].partyId ? (@ == $party)', jsonb_build_object('party',$2::text))
)
SELECT w.id, w.order_id AS "order_id!", w.resource_key, w.starts_at, w.ends_at, w.quantity
FROM capacity_allocations w
JOIN kernel_agreement_names m ON m.tenant=$1 AND m.name=w.order_id AND m.rank<=1
JOIN kernel_agreements a ON a.tenant=$1 AND a.id=m.agreement_id
WHERE w.tenant=$1 AND w.order_id IS NOT NULL AND w.state='committed' AND w.ends_at>$4
  AND (w.order_id=ANY($3) OR EXISTS (SELECT 1 FROM theirs t WHERE t.id=a.offer_id AND t.offer_version=a.offer_version))
ORDER BY w.starts_at, w.id LIMIT $5
