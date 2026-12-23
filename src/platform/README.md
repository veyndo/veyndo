# src/platform

The console of the operator: shops, limits and health across all shops.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`auth.rs`](auth.rs): Independent platform authorization: live personal sessions, current grants, no integration/bootstrap escalation.
- [`bootstrap.rs`](bootstrap.rs): Offline first-operator setup: migration-only process, supplied strong credentials, password proof for existing accounts.
- [`cache.rs`](cache.rs): Operator purge of a shop's public response cache: the whole shop, one sales channel, a resource kind or one product, confirmed and recorded in the audit trail.
- [`capacity.rs`](capacity.rs): Operator capacity view: live processes and HTTP replicas, the connection budget, database size and its measured growth from hourly samples, largest tables, requests per day and, only when the deployment states its monthly cost, the cost per million requests.
- [`feeds.rs`](feeds.rs): Operator view of product feed syndication across all shops: feeds per shopping surface, failing and retrying feeds, failed runs and the age of the oldest pending publication, plus the queue of product changes not yet applied (JSON or Prometheus text).
- [`metrics.rs`](metrics.rs): Aggregate-only control-plane reads: real tenants, bounded pages, explicit currencies and simulated/confirmed amounts.
- [`mod.rs`](mod.rs): Global SaaS control plane: operator-only aggregate statistics and audited shop provisioning.
- [`outbox.rs`](outbox.rs): Operator view of the background event pipeline across all shops: the backlog and oldest age of every outbox subscriber lane (JSON or Prometheus text), the quarantined events, the worker backlogs of imports, flows, app deliveries, billing periods and overdue marks, and the audited replay of one quarantined event or of a shop's quarantine.
- [`provision.rs`](provision.rs): Operator shop creation commits ownership, settings and audit atomically; never issues another user's credentials.
- [`quality.rs`](quality.rs): Operator quality view: the deployed commit, the nightly verification, the production smoke runs and the latest releases with their smoke result, read from the repository's GitHub Actions runs (configured repository, five-minute process cache); without configuration the view says so.
- [`quotas.rs`](quotas.rs): Operator-only per-shop daily interactive AI limits and request rate plans, optimistic revisions and durable audit.
- [`risk.rs`](risk.rs): Operator view of the fraud and risk layer across all shops: decisions of the last 24 hours, the review backlog and its oldest age, payments the risk gate still holds, failed risk sources and risk jobs that need attention (JSON or Prometheus text).
- [`statements.rs`](statements.rs): Operator view of the slowest normalized SQL statements of the commerce database from `pg_stat_statements`, read-only, without parameter values; reports which part is missing when the extension does not collect.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

## Control plane

- `ai.rs`: routes of the revisioned global defaults and the encrypted, write-only provider keys; the intelligence component owns them. Operator access is independent of merchant membership.
- `lifecycle.rs`: reversible active, paused and archived state; the shop component decides which requests a paused shop still answers. Reconciliation stays available.
- `shop_detail.rs`: bounded business/team/channel dossier and diagnostic traffic.
- `infrastructure.rs`: database/Qdrant probes, pool/cache/queue and fleet HTTP diagnostics.
- `route_metrics.rs`: per-process route metrics (JSON or `?format=prometheus`); templates only, see [observability](../../docs/observability.md).
- `resources.rs`: Linux cgroup v2 CPU/memory; unavailable readings are null, never invented.

New background work is deferred while paused/archived. In-flight work can finish. Restore resumes queued jobs; trash does not physically delete commerce records.
