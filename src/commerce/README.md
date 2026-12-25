# src/commerce

Catalogue, settings and delivery at the server. The components `catalog`, `shop`, `pricing`, `shipping` and `orders` own the rules; this folder joins them and holds the server side of their ports.

The list names the modules with work of their own; those that only register a route or keep a short path to a component are in the source inventory.

- [`catalog_ports.rs`](catalog_ports.rs): The server's implementation of what the catalog component reads from carts, orders, environments and the history.
- [`configuration.rs`](configuration.rs): Tenant checkout configuration loading.
- [`context_routes.rs`](context_routes.rs): Method discovery and checkout context changes are owned by the checkout component; the server supplies its ports.
- [`customer_groups.rs`](customer_groups.rs): Tenant-owned translated customer groups preserve exact rule IDs and select an explicit existing price/tax presentation basis.
- [`international_capabilities.rs`](international_capabilities.rs): International configuration and translation MCP tools call the exact same scoped native handlers as HTTP.
- [`inventory_ports.rs`](inventory_ports.rs): The server's implementation of what the inventory component reads from environments and the product index.
- [`mod.rs`](mod.rs): Native catalogue and checkout domains; pricing ports remain in the library.
- [`settings_guards.rs`](settings_guards.rs): The server side of the settings port: rule conditions, payment capture configuration, the marketing configuration lock, published business models and app lifecycle locales.
- [`settings_scope.rs`](settings_scope.rs): Scoped checkout configuration: basis row lock orders all override writes and authoritative checkout reads.
- [`supply_proposal.rs`](supply_proposal.rs): Reorder proposal routes; the intelligence component owns the supplier offers, the ceiling check and the checkout handover.

Owned by a component:

- [`checkout_selection.rs`](../../components/shop/src/domain/checkout_selection.rs): Recover a quote after configuration changes without losing items or silently committing new choices.
- [`delivery.rs`](../../components/checkout/src/service/delivery.rs): Shipping costs, proportional taxes and the days goods arrive: counted from today, or the start of the booked time they are needed for.
- [`group_usage.rs`](../../components/shop/src/store/group_usage.rs): Removing a customer group rejects live customer, price and native/source-rule dependencies under the settings lock; customers and rules are read through the dependants port.
- [`order_fields.rs`](../../components/orders/src/domain/order_fields.rs): Standard order read fields are projected from the authoritative quote/payment, never maintained twice.
- [`order_workflow.rs`](../../components/orders/src/domain/order_workflow.rs): One server-derived action catalogue drives UI, HTTP and MCP; built-in business guards cannot be bypassed.
- [`tax_conditions.rs`](../../components/checkout/src/store/tax_conditions.rs): Tax rules with conditions read private pre-tax cart facts; the quote they are measured on carries no taxes of its own conditions.
- [`tax_lines.rs`](../../components/checkout/src/domain/tax_lines.rs): Destination tax-class resolution and net-preserving price conversion.
- [`tax_rules.rs`](../../components/shop/src/domain/tax_rules.rs): Priority-based destination rules; current tax law is merchant configuration, not bundled tax advice.

The [source inventory](../../docs/module-inventory.md) is checked in CI. [The source map](../../docs/source-map.md) names the owners, and [testing](../../docs/testing.md) describes actual coverage and limits.

Countries, address rules and languages belong to the shop component;
[`geography.rs`](geography.rs) and [`content_text.rs`](content_text.rs) are the short paths to them.
[The international contract](../../docs/international-commerce.md) names limits
and the PostgreSQL suites. Translation jobs live in [`src/translations`](../translations/README.md).

[`customer_groups.rs`](customer_groups.rs) serves translated group definitions with a verified price basis; `group_usage.rs` rejects removing a group that is still referenced. See [entity history](../../docs/entity-history.md).
