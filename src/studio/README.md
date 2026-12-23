# Studio facts

The studio component owns them; this folder keeps the server side.

- `facts.rs`: the dashboard facts of [`overview.rs`](../../components/studio/src/store/overview.rs). Turnover is grouped by invoice currency, so a shop with several currencies has no single amount. The currency suite checks two orders in different currencies.
- [`personal.rs`](personal/README.md): the personal workspace and the saved views.
- [`reports.rs`](reports/README.md): the merchant reports.

The parent `studio.rs` hands the facts to the merchant chat and the dashboard.
