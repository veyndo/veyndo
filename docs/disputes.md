# Disputes and chargebacks

A dispute is a customer's challenge of a captured payment at their bank: an inquiry
(early fraud warning or retrieval request) or a chargeback that takes the money back
from the merchant until the bank decides. Veyndo records every dispute a payment
provider reports, holds the disputed money out of the refundable balance, prefills the
evidence from the order, and submits the merchant's response through the provider. It
works the same for every provider that declares the `disputes` capability; the
contract is in [the payment provider API](payment-provider-api.md#disputes). None of the
bundled provider packages declares it, so a dispute of their payments is answered in the
provider's own dashboard.

The ledger lives in the `payments` component
([`components/payments`](../components/payments/)): table `payment_disputes`, the pure
rules in `domain/disputes.rs`, the evidence prefill in `domain/dispute_evidence.rs`,
admission and events in `service/disputes.rs`.

## Respond to a dispute

1. Open **Payments → Disputes**. Open cases come first, sorted by the deadline the
   provider gave (**Respond by**). The totals show how much open disputes hold and how
   much was lost to chargebacks, per currency.
2. Open the dispute. The evidence form is prefilled from what the shop already knows:
   the order number and lines, the carrier, tracking number and shipment date of the
   delivery, and the terms, withdrawal and shipping texts frozen into the order at
   purchase. Nothing about the customer (name, email, address) is copied; the provider
   reads what the card network needs from its own charge.
3. Add the customer communication and anything else that answers the reason
   (for example "Not received" → tracking; "Not as described" → product description).
   **Save draft** stores the evidence with a revision; a second editor who saved in the
   meantime gets a conflict instead of silently overwriting it.
4. **Submit evidence** asks for confirmation, then queues one `dispute_evidence`
   provider job with the saved revision. Evidence can be submitted once.
   **Accept dispute** queues `dispute_accept`: the dispute is lost and the held money
   stays with the customer.
5. The status changes when the provider confirms (webhook or synchronization):
   **In review** after submission, then **Won** or **Lost**.

| Right | Allows |
| --- | --- |
| `payments.read` | List and read disputes, their evidence and suggestions |
| `payments.manage` | Save evidence, submit, accept, request a synchronization |

## States and money

| State | Meaning | Funds |
| --- | --- | --- |
| `warning_needs_response` | Inquiry; the bank asks before a chargeback | none withdrawn |
| `warning_under_review`, `warning_closed` | Inquiry answered / closed without chargeback | none withdrawn |
| `needs_response` | Chargeback; evidence due by the deadline | withdrawn |
| `under_review` | Evidence submitted, the bank decides | withdrawn |
| `won` | Decided for the merchant | reinstated in full |
| `lost` | Decided for the customer (or accepted) | stays withdrawn: a chargeback |

The state machine is monotonic: an inquiry can become a chargeback, review follows
a response, and `won`, `lost` and `warning_closed` are final. A report that tries to
move a final dispute (for example `won → lost`) is refused and the provider job ends
uncertain, so the inconsistency is visible.

**Held money.** For each dispute the core stores the provider's cumulative
`fundsWithdrawnMinor` and `fundsReinstatedMinor`. The held amount of a payment is the
sum of `withdrawn − reinstated` over its disputes. Refund admission counts held money
as already consumed, exactly like a reserved refund: a payment of 100 with a held
dispute of 100 cannot be refunded until the dispute is won. This prevents paying the
customer twice (once by the bank, once by a refund). A report whose amounts exceed the
captured money left after refunds, or whose currency differs from the payment, is
refused. Property tests in `components/payments/tests/merchant_properties.rs` check
that refundable + refunded + held never exceeds captured and that outcomes never
regress.

**Order and inventory.** The kernel books the money the bank took, gave back or keeps on the
agreement of the order. A dispute does not change the order state and never restores
stock, also when it is lost: the goods were shipped. The merchant decides what to do
with the order. A dispute is not a refund, so `refundedMinor` is unchanged.

**Fees.** Dispute fees the provider charges are stored with the dispute (exact minor
units, category `provider`, `platform` or `tax`) and appear in the payout transactions
(type `dispute`) and the [reconciliation export](payouts.md#reconciliation-export).

## Events and notifications

The ledger emits, in the transaction that stores the change:

| Event | When |
| --- | --- |
| `payment.dispute.created` | First report of a dispute |
| `payment.dispute.updated` | State or deadline changed |
| `payment.dispute.evidence_submitted` | The provider confirmed the evidence |
| `payment.dispute.won` / `payment.dispute.lost` | Final outcome |

The payload carries the dispute, payment and order IDs, status, normalized reason,
exact amount with currency scale, the deadline and the payment's held amount; no
evidence and no customer data. All five are Flow Builder triggers, so a merchant
notifies the team (for example an email through the Email Delivery app, or a task) when
a dispute opens or its deadline approaches. The contracts are in
`contracts/events/payment.dispute.*.v1.json`.

## API

| Route | Right | Purpose |
| --- | --- | --- |
| `GET /api/payments/disputes?attemptId=` | `payments.read` | Disputes (open first) and totals per currency, at most 200 |
| `GET /api/payments/disputes/{id}` | `payments.read` | One dispute with saved and suggested evidence |
| `PUT /api/payments/disputes/{id}/evidence` | `payments.manage` | Save `{revision, evidence}` |
| `POST /api/payments/disputes/{id}/submit` | `payments.manage` | `{approve: true, requestKey, revision}` |
| `POST /api/payments/disputes/{id}/accept` | `payments.manage` | `{approve: true, requestKey}` |
| `POST /api/payments/{attemptId}/dispute_sync` | `payments.manage` | Ask the provider for the payment's disputes |

Evidence is text only and bounded: long fields 20 000 characters, short explanations
2 000, at most 8 text documents, 56 KiB in total so the provider request stays under
its 64 KiB limit. Unknown fields are refused. A dispute ID owned by another payment or
shop is refused (`payment_disputes` is unique per provider, environment and account).

## Risk history

A dispute of a payment with a [risk assessment](risk.md#chargeback-loop) also records its
outcome there: risk providers receive feedback, rules can count earlier chargebacks and a
provider that guaranteed the order receives one claim.

## Tests

`scripts/payment_merchant.py` (suite `payment_merchant`) runs the lifecycle against
the contract-fixture provider over real HTTP and PostgreSQL: a dispute webhook records
the dispute and holds its money, refunds are blocked, evidence is prefilled without
customer data, saved under its revision and submitted once, a won dispute reinstates
the refundable balance and stays won, an accepted dispute is lost without restoring
stock, and a report above the captured amount or with another payment's dispute ID is
rejected. Unit tests cover the state machine, report validation and evidence bounds.
Real PSP behaviour (deadlines, evidence acceptance) is provider acceptance, not shown
by these local tests.
