-- How many consenting visitors looked, asked, filled a cart and went on; $4 names the carts whose consent covers analytics now.
WITH visitors AS (
 SELECT e.session,bool_or(e.kind='product_view') AS viewed,bool_or(e.kind='product_question') AS asked,
 bool_or(e.kind='cart_add') AS added,bool_or(e.kind='checkout_start') AS started,
 EXISTS(SELECT 1 FROM orders o WHERE o.tenant=$1 AND o.cart_id=min(e.cart_id)) AS ordered
 FROM session_signal_events e
 WHERE e.tenant=$1 AND e.channel_id=$2 AND e.purpose='analytics' AND e.created_at>=now()-make_interval(days=>$3) AND e.expires_at>now() AND e.cart_id=ANY($4)
 GROUP BY e.session
)
SELECT count(*) FILTER(WHERE viewed) AS "viewed!",
 count(*) FILTER(WHERE viewed AND NOT added AND NOT ordered) AS "viewed_only!",
 count(*) FILTER(WHERE viewed AND asked) AS "asked!",
 count(*) FILTER(WHERE added) AS "added!",
 count(*) FILTER(WHERE added AND NOT started AND NOT ordered) AS "added_only!"
FROM visitors
