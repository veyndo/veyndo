# Shared merchant payment controls

`OrderPayment` is the payment ledger panel of an order. The payments component
contributes it to the order page through the Studio slot `admin.order.payment`
(`studio-extension.ts`), so the orders UI never imports payment code. It owns the
provider commands (capture, refund, void) with exact-once request keys, observes their
durable job, shows progress and errors, and asks the order page to reload when a
command settled.

`PaymentActions` displays the server settlement summary in orders and payment
management. It collects exact capture/refund amounts, an owned capture selection
and final-capture choice. It never calculates a new invoice, marks an order paid
or dispatches directly to a provider. `OrderPayment` preserves request identity and
observes the existing durable job.

`payment-amount` parses decimal input into exact safe integer minor units and
owns presentation DTOs only. Current permissions, provider capabilities, account
ownership, immutable receipts and pending reservations remain server decisions.
EN/DE/FR/ES text comes from the shared payment dictionaries; styles inherit the
native Studio theme and collapse into one column at narrow widths.

`PaymentDetails` lazily reads the shared native payment details endpoint. Provider
observations and durable payment-only history remain separate; no command is
issued by loading or refreshing this section. It is available with `payments.read`,
including members who cannot manage payments or read customer PII. Historical
orders without a capture summary retain their exact native refund form.

`PaymentsRoute` is the Studio area **Payments**. Beside the **Unclear** and **Risk** tabs described below it has
`PayoutsView` (balances, payouts and the accounting export, read-only), `DisputesView` (open cases and their
evidence) and `SubscriptionsView` (subscribers, billing cycles and the plan terms of products).

`UnclearView` is the **Unclear** tab. It lists the payment operations whose result nobody knows, says when the
provider is asked next, repeats the question at once or records, after a confirmation, that an operation did not
take place (`payments.manage`). `UnclearCard` names waiting decisions on the dashboard and shows nothing otherwise.
The server asks, books and closes; see `docs/payments.md`.

`AgentPaymentsRoute` is the Studio area **Agent payments** (`studio-extension.ts`
registers it with `payments.read`). It reads `/api/agent-payments` once: the
shop's agent policy rows, registered agent keys (Visa TAP, Web Bot Auth, AP2
issuers), purchases waiting for approval, recent agent payments with their token
digest, limits and verified mandates, and the methods that accept agent
credentials. Changes need `payments.manage` and send the row's revision; the
server decides every purchase. Text comes from `agent-payments-i18n` (EN/DE/FR/ES).

`RiskView` is the **Risk** tab of the payments area. It lists the shop's risk
assessments (open reviews first), shows one with its reasons, every source's verdict,
the agent and velocity signals, the guarantee and the dispute outcome, and sends the
merchant's approve/decline decision with the assessment revision after a confirmation.
The policy card edits the risk policy (providers, thresholds, safe default, velocity
window) and simple AND rules over the risk signals in the native Rule Builder grammar;
nested conditions stay API-only. The server decides, holds and moves money. Text comes
from `risk-i18n` (EN/DE/FR/ES). See `docs/risk.md`.
