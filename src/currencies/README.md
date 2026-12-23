# Currencies

The pricing component owns the calculation: exact minor-unit conversion and fixed prices
([`conversion.rs`](../../components/pricing/src/service/conversion.rs)), the bounded retrieval of ECB rates
([`rates.rs`](../../components/pricing/src/service/rates.rs)), the check before a currency changes
([`currency_change.rs`](../../components/pricing/src/service/currency_change.rs)) and the durable generation of fixed
prices ([`price_job_worker.rs`](../../components/pricing/src/service/price_job_worker.rs)). Its
[tests](../../components/pricing/src/service/tests.rs) cover adversarial rates, precision and unchanged source prices.

This folder keeps the server side:

- `routes.rs` and `capabilities.rs`: the HTTP and MCP operations.
- `jobs.rs`: the background loop that runs queued price jobs and refreshes automatic rates.
- `ports.rs`: what the pricing component reads from the shop settings, the cart and the catalogue.
- `request.rs`: the currency a storefront request asks for, from the cart or the request header.

Commerce consumers use the shared resolver; providers persist the resolved currency and scale. No conversion calls the
network during a checkout. See [the end-to-end guide](../../docs/currencies.md).
