# Mandates, budgets and approvals

A mandate says what a person or an agent may do in the commerce kernel and how
much money they may bind. The kernel checks it in the same database transaction
as the action. This page explains the limits, how another person approves one
action, and how the two sides of an agreement change it.

The decision behind it is [ADR 0002](adr/0002-reserved-authority-and-pinned-terms.md).
The code is in `crates/kernel/src/store/authority.rs` and
`crates/kernel/src/store/amendments.rs`.

## What a mandate holds

You create mandates with `POST /api/merchant/commerce/eis/setup` (permission
`settings.write`).

| Field | Meaning |
| --- | --- |
| `principalId` | Who holds the mandate. It cannot move to someone else later. |
| `allowedActions` | The verbs it permits, or `*` for all. |
| `budgetCeilingMinor` with `budgetUnit` | The most it may bind in total, in minor units of one currency. |
| `approvalThresholdMinor` | An action above this amount needs another person. |
| `delegatedFrom` | The mandate it comes from. |
| `expiresAtEpochSecs`, `active` | When it ends. |

- **The sum belongs to the kernel.** Saving a mandate neither sets nor resets
  what it has bound. Nothing is released automatically: a cancelled agreement
  does not give the amount back. Raise the ceiling if the person should spend more.
- **A delegated mandate is never stronger than its origin.** Its actions count
  against every level above it. When an origin is revoked, expired or missing, the
  delegated mandate permits nothing.
- **One unit.** A ceiling counts one currency. An action in another currency is
  refused under that mandate.

## Which actions count

| Action | What counts |
| --- | --- |
| `commit_agreement` | The quote total, or the posting sent with it if that is larger |
| `propose_amendment` | The money the change carries, for the side that proposes |
| `accept_amendment` | The same money, for the side that accepts |
| `submit_attestation` with an `outboxEffect` | `amountMinor` and `currency` of the effect's payload |
| `close_billing_period` | The amount the period posts |
| `POST /api/merchant/commerce/metering/rate` and `commerce.metering.rate` | The same, as `close_billing_period` |
| `start_experiment` and `publish_experiment` | The amount per step of the [goal](knowledge-workspace.md#goals-and-experiments), against the goal's own mandate. An experiment without a goal has no amount, but its start needs the permission as well |

The amount is written in the transaction of the action. If two actions of 40,000
run at the same time under a limit of 50,000, one succeeds and the other is
refused without leaving anything behind. A repeat with the same idempotency key
counts once.

Under a mandate with a ceiling or a threshold, an effect must state its amount,
`0` if it moves no money. A payload of an effect or an obligation that names money
in another `…Minor` field, such as `depositMinor`, must state an `amountMinor` that
covers it.

The metering route is also open to people without a mandate: `orders.write` is
enough, and nothing is counted. Whoever holds a mandate, also a revoked one, acts
within it there. The approval of a period is the same on both routes; the metering
route takes it as `approvalDigest`.

These calls bind nothing for a principal and do not count: reading, holding
capacity, requesting a quote, recording a meter reading, approving, and asking a
provider for the outcome of an effect. Orders from the storefront checkout are the
customer's own purchase. Agents that pay there have their own
[payment rules](agent-payments.md#merchant-rules). Postings that follow from
provider events or from the shop's own orders are facts and not decisions of a
mandate. That includes rental deposits and settlement splits: `commerce.splits.record`,
`release` and `refund` need the permission `payments.manage` and count against no
mandate.

## Approve one action

1. An action above the threshold is refused with `403`. The problem has an
   `approval` object:

   ```json
   {
     "kind": "permission_denied",
     "approval": {
       "mandateId": "m-buyer",
       "holderPrincipalId": "usr-17",
       "verb": "commit_agreement",
       "subject": "quote:q-81",
       "amountMinor": 40000,
       "unit": "EUR",
       "approvalDigest": "5b0c…",
       "state": "requested",
       "expiresAtEpochSecs": 1799146875
     }
   }
   ```

2. Another person approves it with `approve_mandate_action` and the `mandateId` and
   `approvalDigest` from the refusal. An approval lasts 24 hours. `ttlSeconds`
   chooses another time, up to 7 days.
3. The holder repeats the same action with `approvalDigest`.

In Studio, open **Business models** and look at the mandate approval queue of the
workspace. It shows the amount and subject of each request, and the button appears
only for people who may approve it. Over MCP the refusal carries the same object,
and `eis.inspect_action_space` lists open requests under `approvals`.
A customer sees only their own requests there.

The kernel computes the digest from the shop, mandate, verb, subject, amount and
unit. Because of that:

- An approval fits no other quote, amount or proposal.
- It works once. Only a repeat of the same command with the same key returns the
  earlier result.
- The key of an attestation belongs to the person who used it first. A repeat returns
  the effect, also once it is confirmed; another person gets a conflict.
- A repeat of `approve_mandate_action` with the same key returns the approval it
  granted and never grants a second one.
- The holder cannot approve, and neither can anyone acting under a mandate that
  comes from the holder's.
- The approver needs a mandate that permits `approve_mandate_action`, and still
  needs it when the action runs. If they lost it, the request waits again and
  another person can approve it.
- A merchant credential approves, proposes and accepts only as itself, never in the
  name of another principal.

## Change an agreement

One side proposes a change and the other side accepts it. A merchant account acts
for the seller, a signed-in customer for themselves.

- `propose_amendment` stores the change and returns its `digest`. The change can add
  obligations and dependencies, cancel obligations, carry a posting and state new `terms`.
- New `terms` name positions with their amount or tariff, a price rule or a tax basis. They
  apply to billing periods that begin after the acceptance. They bind no money themselves;
  each period counts its bill when it closes. Terms the agreement cannot carry are refused
  when they are proposed.
- An added obligation with `dueAfterSecs` in its payload is due that long after the acceptance.
- `accept_amendment` names the `amendmentId` and the `proposalDigest`. The kernel
  applies the stored change, never one sent along.
- Nobody accepts a proposal of their own side.
- A change with a field the kernel does not know, or a posting that does not
  balance, is refused when it is proposed and when it is accepted.

A customer proposes changes to obligations only. Postings and new terms come from the seller.

## History

Every reservation, approval and amendment appears in `kernel_state_events`. The
rows name mandates, principals and agreements by ID and never by name. The replay
(`?verify=replay` on an agreement, or `veyndo-kernel --replay TENANT`) rebuilds each
sum from its reservations and reports a sum that does not follow from them.

Two rules are proved in Lean for the function the kernel calls: what a limited
mandate has bound plus a new amount never exceeds the limit, and a used approval lets
nothing through. The proofs do not cover the SQL around them. That part is tested
against PostgreSQL by `scripts/mandate_authority.py` and
`crates/kernel/tests/pg_authority.rs`.

## Limits

- Whoever has `settings.write` administers mandates and can therefore change their
  own. They can also act in the name of another principal and then approve that
  action as themselves. Give an agent `orders.write` without `settings.write`.
- A change that cancels an obligation counts nothing, also when the obligation was
  worth money to the side that accepts.
- Approvals recorded as free text in a mandate by an earlier release no longer count.
- Mandates have no editor in Studio yet. Use the setup route.
