# Checkout component

Cart, quote, checkout transaction and order placement (`veyndo-checkout`). The
purchase transaction locks the idempotency key, cart, company unit, products and
settings, prices the cart, and commits the order, stock, cart and payment attempt
in one transaction. The order, catalog and shop stores accept that
connection directly. The server supplies account lookups through `BuyerAccounts`
and channel admission and tax conditions through `CheckoutPolicy`. App hooks, the cashier,
the installed payment providers and the fence of an agent run come through `Purchase`.
Missing providers reject the operations that require them. For lines that name a published
offer, the server commits the agreement of the order in the same transaction
([`checkout.rs`](../../src/modular_commerce/checkout.rs)). The customer store checks
the session, customer, shop status and live environment in one statement under
the grant's tenant scope.

## Remaining foreign tables

None. A completed cart keeps a copy of its order; the orders component writes it through the `OrderCarts` port.

## Open JSON

Order and quote documents are built from typed patches (`veyndo_core::document::merge`
with `#[derive(Serialize)]` structs, nested through `document_slot::field`). These
values stay `serde_json::Value` because their content is open by contract:

| Place | Reason |
| --- | --- |
| The quote (`cart_quote::quote`, `delivery::enrich`) and the order's `cart` | The priced quote is the storefront contract; app hooks, promotions and the cashier adjust it through the server ports and pass fields through unchanged. |
| Quote line `configuration` / `appConfigurations` | Snapshots of app configurations; their fields belong to each app. |
| `legal` on the order (`legal_snapshot::snapshot`) | Frozen legal documents, acknowledgement and consent receipt exactly as stored by shop. |
| `currencyContext`, `deliveries`, `paymentMethod` on the order | Copied from the quote as it was priced. |
| Localized method views (`method_text::localized_*`) | Shop-owned method projections; checkout only adds price and country fields. |
| `checkoutService.transport` and the session receipt `paymentAttemptId` | Passed through from configuration and the order's payment as stored. |
