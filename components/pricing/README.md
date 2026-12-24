# Veyndo Commerce contracts

This Rust library contains product snapshots, typed carts, contact and address
inputs, paid external order snapshots, money and calculation contracts used by the complete Veyndo shop.
Without the default feature `service` it depends on Serde and the kernel crate only and has no
database, HTTP server, model provider or dependency on the product shell.

With `service`, as the server uses it, the crate is the pricing component: it owns price jobs, customer groups
and the metered usage of a billing period, retrieves exchange rates and serves the currency routes. What usage
costs is decided by the terms of the agreement in the kernel ([`metering.rs`](src/domain/metering.rs)).

An external Rust adapter can parse and validate the same customer-editable input:

```rust
use veyndo_pricing::customer::Contact;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input: Contact = serde_json::from_str(r#"{"name":"Demo Buyer"}"#)?;
    input.validate()?;
    Ok(())
}
```

Run `cargo run -p veyndo-pricing --example customer_contract` for a complete
synthetic contact and address example. Run `cargo test -p veyndo-pricing` for
wire compatibility, rejected identity fields and calculation regressions.

Contact and address data can be personal. Parsing or validating them grants no
permission to read, store or publish them. The native host keeps authentication,
PII projection, account ownership, current payment/country eligibility and
transactions. Contacts cannot carry an account ID, credential, price group or
order-ownership claim. Existing native validators still check the selected
country, region and payment method against the current shop configuration.

Marketplace adapters can parse the host exchange snapshot as
`veyndo_pricing::external_order::PaidOrder` and run `validate()` before
handing it to Core. The contract checks amounts, explicit tax, line uniqueness
and that the total reconciles in minor units. It does not prove provider payment
or authorize writes. The host checks the current app and channel and handles
replay and the atomic order, stock and event write.

The package is a crate in the product workspace, not a separately hosted Commerce service. See
[components of the commerce core](../../docs/commerce-components.md#core-modular-transactional-commerce).
