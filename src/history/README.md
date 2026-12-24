# Transactional entity history

Database triggers record one before/after snapshot per transaction and entity. The trigger function is part of the
foundation (`components/core/migrations/0000-foundation.sql`); each component sets the triggers on its own tables.
The studio component reads versions ([`history.rs`](../../components/studio/src/http/history.rs)) and states the rights
of each entity ([`history_access.rs`](../../components/studio/src/domain/history_access.rs)).

In this folder, `routes.rs` checks the rights, the approval and the recorded state of a restoration, `capability.rs`
offers the same operations over MCP, `restore.rs` replays the version through the normal validated writes, and
`product.rs` keeps the current stock while it restores the content.
Credentials and cart access tokens are excluded. Orders have inspection only;
financial and delivery corrections must use normal workflow actions.

Authors and versions from before the recording are not inferred. Coverage and limits are in
[entity history](../../docs/entity-history.md); HTTP regressions are in `scripts/crm_history.py`.

B2B company/unit history restores configuration through its native validated writer; current employees/catalog and financial state are preserved. Quotes/lists/approvals remain inspection-only; shared MCP schemas expose the same entities and rights.
