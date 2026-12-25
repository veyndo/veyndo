# Payouts, balances and fees

The payment provider pays the merchant's collected money out to their bank account.
Veyndo reads those payouts, the account balances and the fee breakdown of every
transaction from any provider that declares the `payouts` capability, and exports them
for accounting. These are **observations**: reading never changes the payment ledger,
an order or a balance in Veyndo. The provider contract is in
[the payment provider API](payment-provider-api.md#payouts-balances-and-fees). None of the bundled
provider packages declares `payouts`, so the view stays empty until a package that does is connected.

What a shop owes the partners of a divided payment is a different list: **Partners & payouts** in the
[business models](modular-business-models.md#work-with-the-records-of-your-business).

## Payouts view

Open **Payments → Payouts** (right `payments.read`).

1. **Balances** shows every connected payout account (provider and sales channel) with
   the available and pending amount per currency. An account that does not answer is
   marked unavailable; the others still show.
2. Choose an account. **Payouts** lists its payouts with arrival date, amount and status
   (`pending`, `in_transit`, `paid`, `failed`, `cancelled`), newest first;
   **Load more** pages through older ones.
3. Open a payout. The totals split gross, provider fees, platform fees and net; the
   transactions list each charge, refund, dispute, dispute reversal, fee or adjustment
   with its gross, fee and net amount. A transaction of one of the shop's own payments
   links to its order.
4. **Export CSV for accounting** downloads the payout's transactions.

All amounts are exact minor units shown in each currency's own precision (JPY 0, EUR 2,
KWD 3 decimals); nothing is converted or rounded. Fees per transaction must add up to
its fee total and `net = gross − fee`; a provider answer that breaks either is refused
rather than shown.

Fees of a single payment also appear in the order's **Transaction details & history**
([payments](payments.md#transaction-details-and-history)).

## Reconciliation export

`GET /api/payments/payouts/{id}/export?provider=&channel=` returns
`text/csv; charset=utf-8` with one row per transaction:

```
payout_id,payout_status,payout_arrival_date,transaction_id,type,created_at,currency,gross,fee,net,provider_fee,platform_fee,tax_fee,order_number,attempt_id,source_ref
```

Amounts are decimals with the currency's scale and a dot separator. `order_number` and
`attempt_id` are filled only when the provider names an attempt of this shop and
provider; any other attempt ID is dropped. A value that starts with `=`, `+`, `-`, `@`
or a tab (and is not a number) is prefixed with `'` so spreadsheets do not evaluate it.
The export pages through at most 5 000 transactions; a larger payout is refused with a
hint to export by date range.

## API

| Route | Purpose |
| --- | --- |
| `GET /api/payments/balances?provider=&channel=` | Balances of every (or the chosen) payout account |
| `GET /api/payments/payouts?provider=&channel=&limit=&cursor=&createdFrom=&createdTo=` | One page of payouts (`limit` 1–100) |
| `GET /api/payments/payouts/{id}?provider=&channel=&limit=&cursor=` | One payout, one page of its transactions and their totals |
| `GET /api/payments/payouts/{id}/export?provider=&channel=` | Reconciliation CSV |

All require `payments.read`. When several accounts offer payouts, `provider` and
`channel` choose one. Accounts are the shop's ready provider accounts whose active
package declares `payouts`; the request always uses the account's pinned service
version, environment and account reference, and every answer must echo them.

## Tests

The `payment_merchant` suite reads balances (including a negative JPY balance), lists
payouts, opens a payout whose transactions name one of the shop's attempts and a
foreign one, checks the fee totals, downloads the CSV, refuses a foreign shop and a
provider answer whose net amount does not add up. Unit and property tests check
decimal rendering for every scale and the spreadsheet escaping.
