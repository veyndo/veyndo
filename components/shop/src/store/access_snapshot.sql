-- Per-request MVCC snapshot; never cached between requests. Hosted bindings cannot be replaced by headers.
WITH mount AS (
 SELECT tenant,channel,origin,experience_alias FROM hosted_frontends WHERE alias=$1
), selected AS (
 SELECT coalesce((SELECT tenant FROM mount),$2) AS tenant,
        coalesce((SELECT channel FROM mount),$3) AS channel
)
SELECT s.tenant AS "tenant!",s.channel AS "channel!",
 c.data AS "channel_data?",c.revision AS "channel_revision?",m.origin AS "origin?",m.experience_alias AS "experience_alias?"
FROM selected s
LEFT JOIN sales_channels c ON c.tenant=s.tenant AND c.id=s.channel
LEFT JOIN mount m ON true;
