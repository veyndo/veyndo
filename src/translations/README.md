# Durable catalogue translation jobs

This folder registers the routes and lends the worker a model. The owners are:

- [`translation_jobs.rs`](../../components/catalog/src/http/translation_jobs.rs) (catalog): creation, paginated reads, resume and cancel.
- [`translation_apply.rs`](../../components/catalog/src/service/translation_apply.rs) (catalog): checks product revisions and commits at most 50 drafts per request.
- [`translation_fields.rs`](../../components/catalog/src/domain/translation_fields.rs) (catalog): takes only human text and leaves links and structure unchanged.
- [`translation_worker.rs`](../../components/studio/src/service/translation_worker.rs) (studio): leases and translates one product per step.

All state is tenant-scoped PostgreSQL data. HTTP and MCP use the same handlers.

See [international commerce](../../docs/international-commerce.md) for provider
setup, language inheritance, endpoints, tested failure cases and precise limits.
`translations.py` tests all three provider wire adapters using a loopback fixture,
restart, conflict, idempotency and cross-tenant/permission rejection; no paid calls.
