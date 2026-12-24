# PayPal app and compatibility adapter

The package owns its Manifest and `src/` implementation: Orders v2 wire calls,
account/admission mapping, receipt interpretation and webhook signature verification. The payment core
owns the shared attempt ledger, reservations, jobs, receipt policies and the remote
provider contract. The package is the `veyndo-paypal` crate: the server calls
its adapter, receipt and webhook functions, and receipts reach the order ledger
only through the payments `Host` port.

**Execution boundary:** this adapter runs inside the commerce process, for the configured
PayPal attempts and their webhook route. Its folder is not a sandbox. Every other provider
uses the generic [remote payment contract](../../../docs/payment-provider-api.md) and a
separate approved service; the Shopware Payments connector is in its own private repository.

Refunds carry the core's request key as `custom_id`. The order PayPal returns lists every refund, so a reconcile
books refunds made at PayPal itself and answers the core's question about a refund whose result nobody heard.
A refund without a name and with the same amount leaves the question open.

Run the registered `payments` suite for local OAuth/order/capture/refund/webhook
fixtures, including restart/idempotency and exact amount binding. It does not
charge money or prove a configured live merchant account.
