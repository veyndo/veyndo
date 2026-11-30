-- The configuration identity of a channel's public storefront reads in one statement: settings and
-- override UUIDs (stamped on every write, including direct SQL), the sales channel revision and the
-- global language registry version. A response cache keys on it, so configuration never goes stale.
SELECT s.cache_version::text || ':' || coalesce(o.cache_version::text, '-') || ':' ||
       coalesce(c.revision::text, '-') || ':' || coalesce(l.version::text, '-') AS "version!",
       ($2 = 'default' OR c.id IS NOT NULL) AS "channel_exists!"
FROM commerce_settings s
LEFT JOIN sales_channels c ON c.tenant=s.tenant AND c.id=$2
LEFT JOIN commerce_overrides o ON o.tenant=s.tenant AND o.channel_id=$2 AND $2 <> 'default'
LEFT JOIN read_context_versions l ON l.namespace='languages'
WHERE s.tenant=$1
