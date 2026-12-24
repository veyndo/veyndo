# Native POS adapters

- `mod.rs`: route/capability registry and private cashier/channel admission.
- `gateway.rs`: the HTTP and MCP routes of the register.
- `register_host.rs`: adds card readers, catalogue search and receipts to the shared assisted checkout.
- `absent.rs`: an installation without the register refuses cashier context, discounts and cash, also for stored carts.

The POS component owns the rules (`components/pos/src/`):

- `store/channel_setup.rs`: cash payment and collection as overrides of a new register channel, in the shop's settings.
- `service/register.rs`: the cashier gateway; it forwards catalogue, cart, currency, coupon, consent, payment and checkout work to their owners.
- `service/discount.rs`: cashier discounts in exact minor units, recorded with the sale.
- `service/terminal.rs`: card readers of the channel and the payment on a reader.
- `domain/schema.rs`: the MCP contract coding agents read.
- `service/settlement.rs`: checked cash in minor units, the receipt details, the configuration lock and durable events inside the order and payment transactions.

There is no POS order/payment/document table or independent worker. POS is a native
channel adapter, not an app. App-owned UI, data or business logic must remain in
`extensions/apps/<app>/`; the host offers three slots, each bound to a permission.
`pos.py` exercises real PostgreSQL/HTTP and `payment_providers.py` covers the same
provider ledger through an isolated service fixture. The cash predicate is extracted
to Lean; this does not prove SQL, providers or the entire register.
