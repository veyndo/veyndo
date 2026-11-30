-- Read-only slow-query report for the commerce database (psql). Prints the monitoring settings and the
-- top 20 normalized statements of THIS database by total and by mean execution time. It never resets
-- statistics, creates objects or prints parameter values: pg_stat_statements stores normalized text
-- ($1, $2 ...); transaction-control and SET statements (which carry the scoped tenant literal) are excluded.
-- Run: scripts/slow_queries.py --northflank-cmd (job postgres-check) or --container <docker name>.
\set ON_ERROR_STOP 1
\pset pager off
BEGIN READ ONLY;
SELECT current_database() AS database, version() AS server;
SELECT name, setting, unit, context
  FROM pg_settings
 WHERE name IN ('shared_preload_libraries', 'log_min_duration_statement', 'pg_stat_statements.max',
                'pg_stat_statements.track', 'pg_stat_statements.track_utility', 'track_io_timing')
 ORDER BY name;
SELECT EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'pg_stat_statements') AS installed,
       EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'pg_stat_statements') AS available,
       current_setting('shared_preload_libraries') LIKE '%pg_stat_statements%' AS preloaded
\gset pss_
\if :pss_installed
\if :pss_preloaded
SELECT s.stats_reset AS statistics_since FROM pg_stat_statements_info s;
\echo 'Top 20 by total execution time'
SELECT round(total_exec_time::numeric, 1) AS total_ms,
       calls,
       round(mean_exec_time::numeric, 2) AS mean_ms,
       round(max_exec_time::numeric, 1) AS max_ms,
       rows,
       shared_blks_read AS blocks_read,
       left(regexp_replace(query, '\s+', ' ', 'g'), 160) AS statement
  FROM pg_stat_statements
 WHERE dbid = (SELECT oid FROM pg_database WHERE datname = current_database())
   AND query !~* '^\s*(begin|commit|rollback|set|reset|savepoint|release)\M'
 ORDER BY total_exec_time DESC
 LIMIT 20;
\echo 'Top 20 by mean execution time (at least 5 calls)'
SELECT round(mean_exec_time::numeric, 2) AS mean_ms,
       calls,
       round(total_exec_time::numeric, 1) AS total_ms,
       round(stddev_exec_time::numeric, 2) AS stddev_ms,
       rows,
       left(regexp_replace(query, '\s+', ' ', 'g'), 160) AS statement
  FROM pg_stat_statements
 WHERE dbid = (SELECT oid FROM pg_database WHERE datname = current_database())
   AND calls >= 5
   AND query !~* '^\s*(begin|commit|rollback|set|reset|savepoint|release)\M'
 ORDER BY mean_exec_time DESC
 LIMIT 20;
\else
\echo 'pg_stat_statements is installed but not in shared_preload_libraries: no statistics are collected (docs/observability.md).'
\endif
\else
\echo 'pg_stat_statements is not installed in this database (see available/preloaded above and docs/observability.md).'
\endif
ROLLBACK;
