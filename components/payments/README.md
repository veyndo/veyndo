# Payments component

Provider-independent payment ledger, captures, refunds, disputes, subscriptions, risk
checks, settlement splits and provider workers (`veyndo-payments`). The ledger updates the order payment state, settlement
summary, events and stock release in one transaction. Records of other
components go through the owner's store on the ledger connection
(`veyndo_orders::store::payment_ledger` for the order document,
`veyndo_shop::store`) or through the ports the server implements in `src/ports/` and
`src/payments/host.rs`, among them `LedgerRecords` (cart order snapshot, experiment
reward), `MerchantRecords` (payment history, sales channels), `Buyers` (the customer of a
funding session), `PaymentReservations` (stock of an open attempt), `PaymentCarts` and
`Renewals` (the order of a subscription renewal).

## Remaining foreign tables

All of them are read only; `components.json` states the statement of each.

| Table | Why it stays |
| --- | --- |
| `app_packages`, `sales_channels` | Provider discovery joins the installed packages, the provider accounts and the kind of the sales channel in one statement; installation reads manifests under the same lock. |
| `products`, `customers` | Plan and subscription lists show the product and the subscriber in one statement; a plan edit checks that the product exists. |
| `kernel_agreements`, `kernel_agreement_names` | The list of settlement splits filters by the model of the agreement in its paged statement. |
| `kernel_outbox_effects` | The payment worker looks for kernel effects whose payment job has ended; the kernel store writes the result. |

## Open JSON

| Place | Reason |
| --- | --- |
| `payment_attempts.provider_context` | The provider contract: capabilities, checkout, funding and receipts per provider; the ledger writes its own fields (`authorizationId`, `captureReceipts`, `providerRefunds`, …) through typed patches. |
| The settlement summary merged into `order.payment` | Computed by `domain::settlements::summary` from the attempt; copied field by field. |
| Adapter request bodies (`service::remote`) and provider evidence | Passed through to and from the pinned adapter service; validated by `receipt_ref` and `details_model` before use. |
| Job `request` input | The operation input a merchant or the worker queued; the worker adds only `ledgerJobKey`. |
| The selected method `raw` on a pending payment | The quote's payment method as the buyer selected it. |
