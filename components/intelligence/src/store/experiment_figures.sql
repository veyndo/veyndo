-- What the orders of an experiment's groups show, or of every order of a channel since a publication ($3 with $4).
-- One order per cart and one payment per order; amounts are minor units of the goal's currency ($5). $6 reads a private sandbox.
WITH placed AS (
 SELECT x.arm,o.id,o.data FROM intelligence_assignments x JOIN orders o ON o.tenant=x.tenant AND o.cart_id=x.cart_id AND (keeps_own_time(o.tenant) OR o.created_at>=x.created_at)
 WHERE x.tenant=$1 AND x.experiment_id=$2
 UNION ALL
 SELECT 1,o.id,o.data FROM orders o
 WHERE $2::text IS NULL AND o.tenant=$1 AND o.created_at>=$4::text::timestamptz AND o.data->>'salesChannelId'=$3
), decided AS (
 SELECT o.arm,o.id,o.data,p.captured_minor,p.refunded_minor,p.closed
 FROM placed o CROSS JOIN LATERAL intelligence_order_payment($1,o.id,$6) p WHERE p.currency=$5
), sold AS (
 -- A refund takes its share of the net sales; the unit costs stay, because it does not say whether goods came back.
 SELECT d.arm,d.id,line->>'referencedId' AS product,(line->>'quantity')::numeric AS quantity,
 ((line->'price'->>'totalPrice')::numeric
  -CASE WHEN d.data->'cart'->'price'->>'taxStatus'='net' THEN 0
   ELSE (SELECT coalesce(sum((tax->>'tax')::numeric),0) FROM jsonb_array_elements(line->'price'->'calculatedTaxes') tax) END)
  *power(10::numeric,(d.data->'cart'->'price'->>'currencyScale')::integer)
  *(d.captured_minor-d.refunded_minor)/d.captured_minor AS net
 FROM decided d CROSS JOIN LATERAL jsonb_array_elements(d.data->'cart'->'lineItems') line
 WHERE d.captured_minor>d.refunded_minor
), costed AS (
 SELECT s.arm,sum(s.net) AS net,sum(s.quantity*c.cost) AS cost
 FROM sold s JOIN unnest($7::text[],$8::bigint[]) c(product,cost) ON c.product=s.product GROUP BY s.arm
)
SELECT arm.id AS "arm!",
 (SELECT count(*) FROM intelligence_assignments x WHERE x.tenant=$1 AND x.experiment_id=$2 AND x.arm=arm.id) AS "units!",
 (SELECT count(*) FROM decided d WHERE d.arm=arm.id AND d.captured_minor IS NOT NULL) AS "paid_orders!",
 (SELECT count(*) FROM decided d WHERE d.arm=arm.id AND d.closed) AS "failed_checkouts!",
 (SELECT coalesce(sum(d.captured_minor),0)::bigint FROM decided d WHERE d.arm=arm.id) AS "captured_minor!",
 (SELECT coalesce(sum(d.refunded_minor),0)::bigint FROM decided d WHERE d.arm=arm.id AND d.captured_minor IS NOT NULL) AS "refunded_minor!",
 coalesce((SELECT round(c.net)::bigint FROM costed c WHERE c.arm=arm.id),0) AS "costed_net_minor!",
 coalesce((SELECT c.cost::bigint FROM costed c WHERE c.arm=arm.id),0) AS "cost_minor!"
FROM (VALUES (0),(1)) arm(id) ORDER BY arm.id
