-- One bounded overview snapshot. Arrays retain the original limits and ordering; currencies remain separate.
-- Order counts and revenue come from the incremental totals (folded rows plus pending deltas); only a
-- shop whose totals are being rebuilt is aggregated live. Days are UTC days.
WITH proj AS (
 SELECT EXISTS(SELECT 1 FROM order_projection_state WHERE tenant=$1 AND status='rebuilding') AS rebuilding,
 (now() AT TIME ZONE 'UTC')::date AS today
), pending AS (
 SELECT day,currency,orders,revenue FROM order_total_deltas WHERE tenant=$1 AND NOT (SELECT rebuilding FROM proj)
), by_currency AS (
 SELECT currency,sum(orders) AS orders,sum(revenue) AS revenue FROM (
  SELECT currency,orders,revenue FROM order_totals WHERE tenant=$1 AND NOT (SELECT rebuilding FROM proj)
  UNION ALL SELECT currency,orders,revenue FROM pending
  UNION ALL SELECT coalesce(data->'cart'->'price'->>'currency','EUR'),1,(data->'cart'->'price'->>'totalPrice')::numeric
  FROM orders WHERE tenant=$1 AND (SELECT rebuilding FROM proj)
 ) x GROUP BY currency HAVING sum(orders)<>0
), by_day AS (
 SELECT day,currency,sum(orders) AS orders,sum(revenue) AS revenue FROM (
  SELECT day,currency,orders,revenue FROM order_daily_totals WHERE tenant=$1 AND day>(SELECT today FROM proj)-7 AND NOT (SELECT rebuilding FROM proj)
  UNION ALL SELECT day,currency,orders,revenue FROM pending WHERE day>(SELECT today FROM proj)-7
  UNION ALL SELECT (created_at AT TIME ZONE 'UTC')::date,coalesce(data->'cart'->'price'->>'currency','EUR'),1,(data->'cart'->'price'->>'totalPrice')::numeric
  FROM orders WHERE tenant=$1 AND (SELECT rebuilding FROM proj) AND created_at>=((SELECT today FROM proj)-6)::timestamp AT TIME ZONE 'UTC'
 ) x GROUP BY day,currency HAVING sum(orders)<>0
), stats AS (
 SELECT coalesce((SELECT sum(orders) FROM by_currency),0)::bigint AS orders,
 coalesce((SELECT sum(orders) FROM by_day WHERE day=(SELECT today FROM proj)),0)::bigint AS today,
 (SELECT CASE WHEN rebuilding THEN 'rebuilding' ELSE 'incremental' END FROM proj) AS source
), revenue AS (
 SELECT currency,revenue::text AS amount FROM by_currency ORDER BY 1
), recent AS (
 SELECT data,created_at::text AS time FROM orders WHERE tenant=$1 ORDER BY created_at DESC LIMIT 8
), timeline AS (
 SELECT d::date::text AS day,coalesce(sum(b.orders),0)::bigint AS orders,
 count(b.currency) AS currency_count,min(b.currency) AS currency,
 coalesce(sum(b.revenue),0)::text AS revenue
 FROM generate_series((SELECT today FROM proj)-6,(SELECT today FROM proj),interval '1 day') d
 LEFT JOIN by_day b ON b.day=d::date GROUP BY d ORDER BY d
), learning AS (
 SELECT d::date::text AS day,count(e.session) AS views,count(e.session) FILTER(WHERE e.rewarded) AS rewarded
 FROM generate_series(current_date-6,current_date,interval '1 day') d
 LEFT JOIN exposures e ON e.tenant=$1 AND e.created_at>=d AND e.created_at<d+interval '1 day' GROUP BY d ORDER BY d
), variants AS (
 SELECT variant,views,purchases FROM policy WHERE tenant=$1 ORDER BY variant
), indexed AS (
 SELECT count(*) AS count,max(updated_at)::text AS updated FROM semantic_products WHERE tenant=$1
), plans AS (
 SELECT count(*) FILTER(WHERE NOT applied AND (jsonb_array_length(proposal->'proposal'->'changes')>0
 OR proposal->'proposal'->'experience' IS NOT NULL AND proposal->'proposal'->'experience'<>'null'::jsonb)) AS pending,
 count(*) FILTER(WHERE applied) AS applied FROM tasks WHERE tenant=$1
), activity AS (
 SELECT kind,time::text AS time,id FROM (
 (SELECT 'order' AS kind,created_at AS time,id FROM orders WHERE tenant=$1 ORDER BY created_at DESC LIMIT 10) UNION ALL
 (SELECT CASE WHEN applied AND applied_at IS NOT NULL THEN 'approved' ELSE 'proposal' END AS kind,
 coalesce(applied_at,created_at) AS time,id FROM tasks WHERE tenant=$1 ORDER BY 2 DESC LIMIT 10)
 ) a ORDER BY time DESC LIMIT 10
), channels AS (
 SELECT channel,calls,failures,last_seen::text AS last_seen FROM channel_metrics WHERE tenant=$1 ORDER BY channel
)
SELECT jsonb_build_object(
 'summary',jsonb_build_object('orders',stats.orders,'ordersToday',stats.today,'pendingPlans',plans.pending,'appliedPlans',plans.applied,'totalsSource',stats.source),
 'revenue',coalesce((SELECT jsonb_agg(to_jsonb(r)) FROM revenue r),'[]'::jsonb),
 'orders',coalesce((SELECT jsonb_agg(jsonb_build_object('id',data->'id','number',data->'orderNumber',
 'total',data->'cart'->'price'->'totalPrice','currency',coalesce(data->'cart'->'price'->>'currency','EUR'),
 'channel',coalesce(data->'channel','"unknown"'::jsonb),'time',time,'payment','simulated')) FROM recent),'[]'::jsonb),
 'timeline',coalesce((SELECT jsonb_agg(to_jsonb(r)) FROM timeline r),'[]'::jsonb),
 'learningTimeline',coalesce((SELECT jsonb_agg(to_jsonb(r)) FROM learning r),'[]'::jsonb),
 'variants',coalesce((SELECT jsonb_agg(to_jsonb(r)) FROM variants r),'[]'::jsonb),
 'indexedProducts',indexed.count,'lastIndexed',indexed.updated,
 'activity',coalesce((SELECT jsonb_agg(to_jsonb(r)) FROM activity r),'[]'::jsonb),
 'channels',coalesce((SELECT jsonb_agg(jsonb_build_object('channel',channel,'calls',calls,'httpFailures',failures,'lastSeen',last_seen)) FROM channels),'[]'::jsonb)
) AS "facts!" FROM stats CROSS JOIN plans CROSS JOIN indexed;
