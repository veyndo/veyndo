# Native Checkout host

Native and separately hosted Checkout use the same transaction in Commerce.
Preparation, lock and replay admission, pricing, and commit have their own Rust
stages. Checkout sessions can ask for a current quote, confirm a reviewed
purchase or read the original receipt. The checkout component owns the transaction; this folder supplies what only the
server knows. See the [Checkout component guide](../../docs/checkout-component.md).

- `purchase.rs`: the server side of the purchase: app sandboxes and hooks, the cashier, the built-in payment provider and the fence of an agent run.
- `assisted.rs`: one adapter for merchant drafts and cashier sales; each caller keeps its own checks.
- `session_quote.rs`, `session_order.rs`: the quote and the reviewed purchase of an independent checkout session.
- `private_browser.rs`: passes only the two session commands of the browser to a private service.

`buyer_identity.rs` issues and introspects short-lived Checkout-only credentials
for admitted native buyer sessions. Only the native quote, order and receipt
ports can consume them. The original cart and order remain owned by Commerce.
