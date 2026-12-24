# src/categories

Category administration and public category navigation. The catalog component owns the rules and the storage:

- [`categories.rs`](../../components/catalog/src/service/categories.rs) (service): revisions, bounded translations, parent checks and moves without cycles.
- [`categories.rs`](../../components/catalog/src/store/categories.rs) (store): rows, product assignments and bounded tree reads.
- [`graph_query.rs`](../../components/catalog/src/domain/graph_query.rs): saved fact predicates in the enabled languages.
- [`category_listing.sql`](../../components/catalog/src/store/category_listing.sql): joins manual assignments with the products that confirmed public claims match, before channel and product pagination.

This folder keeps the routes: [`mod.rs`](mod.rs), [`admin.rs`](admin.rs) for capabilities, imports and history, and [`navigation.rs`](navigation.rs), which admits a category for the visitor's sales channel.

Query definitions remain category data and use the same history and staging owner. Source withdrawal is checked during each listing, not delayed behind a second projection. The predicate is one hop, not an arbitrary graph program or model call. Native regression includes `scripts/testing/intent_navigation.py` through `catalog_management`.

The baseline of the catalog component defines composite tenant foreign keys; [`staging_categories.rs`](../../components/studio/src/store/staging_categories.rs) of the studio component publishes category units. [Behavior/source map and exact limits](../../docs/product-management.md). Actual regression: `python3 scripts/catalog_management.py`; Rust validation tests: `cargo test`. These adapters are explicitly unproved in the formal manifest.
