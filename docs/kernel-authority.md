# Mandates, budgets and approvals

A mandate says what a person or an agent may do in the commerce kernel and how
much money they may bind. The kernel checks it in the same database transaction
as the action. This page explains the limits, how another person approves one
action, and how the two sides of an agreement change it.

The decision behind it is [ADR 0002](adr/0002-reserved-authority-and-pinned-terms.md).
The code is in `crates/kernel/src/store/authority.rs` and
`crates/kernel/src/store/amendments.rs`.

## What a mandate holds

In Studio, open **Mandates & budgets**. It needs the permission `settings.write`.
For each mandate it shows who holds it, what it permits, how much is used and left, until
when it holds, from which amount another person approves and who can do that now.

1. Choose **Give a mandate**, or open one and choose **Change**.
2. Choose the actions. Those that bind money stand apart from the others.
3. Check the change. The dialog shows each changed term before and after, what is used and
   what a new limit leaves. Nothing is saved before you confirm.

![Mandates of three colleagues with allowed actions, budget, used amount and the person who approves larger amounts](assets/screens/mandates.jpg)

*Three mandates in force. Ida Sommer has used €612.00 of €1,500.00, and above €250.00 Lena Fischer approves.*

The same data has an API:

| Route | What it does |
| --- | --- |
| `GET /api/merchant/commerce/mandates` | Every mandate with its state, the people and actions to choose from |
| `GET /api/merchant/commerce/mandates/{id}` | One mandate and what it was used for, newest first |
| `PUT /api/merchant/commerce/mandates/{id}` | Creates it (`revision` 0) or replaces its terms from the revision you read |

`POST /api/merchant/commerce/eis/setup` creates mandates together with other kernel records,
for example from a script. A key acts as the person who made it, so it cannot give that person
a mandate or widen one. A caller with `team.manage` may, because whoever runs the team sets up
the shop.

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
  Only the [limits for purchases](#limits-for-purchases) give back.
- **A delegated mandate is never stronger than its origin.** Its actions count
  against every level above it. When an origin is revoked, expired or missing, the
  delegated mandate permits nothing.
- **One unit.** A ceiling counts one currency. An action in another currency is
  refused under that mandate.
- **Nobody widens their own mandate.** This covers the mandates a person holds and every
  mandate those rest on. More actions, a higher or removed limit, another currency, a later
  end, a higher approval amount, another origin or putting it in force again need another
  person with `settings.write`.
  Anyone may narrow or end their own.
- **A change starts from what the person saw.** If someone else saved the mandate
  meanwhile, the answer is `409` and nothing changes.

## Limits for purchases

Two mandates are not made on this page. They limit what somebody may buy in the shop:

| Limit | Who sets it, and where | Mandate | Period |
| --- | --- | --- | --- |
| Of a [personal agent](personal-agents.md) | The customer, in their account | `agent-link:<link>` | Day, week or month |
| Of a [purchasing unit](b2b-commerce.md) | The shop, in Studio | `company-unit:<unit>` | Week, month, quarter or year |

- **One count.** An order counts in the transaction that places it. The check, the cart, the
  account and Studio read the same function, `kernel_mandate_bound`, and the history of the
  kernel rebuilds what it answers.
- **A limit starts afresh with its period**, at 00:00 UTC on the [clock of the shop](adr/0004-economic-time.md).
- **An order that ends gives its amount back once.** That is an order that was cancelled, whose time to pay
  ran out, or that the customer withdrew as a whole. A partial return or a refund gives nothing back.
  The amount is free in the period the order was placed in.
- **Both limits hold at once** when the agent of an employee buys for a unit. The limit that is
  too low refuses the order and names itself; the other one counts nothing.
- **They change where they were set.** The list of mandates leaves them out, and
  `eis/setup` refuses their names. A link that is revoked ends its mandate at once.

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

In Studio, open **Business Models** and go to the **Mandate Approval Queue** below the
panels of the models. It shows the amount and subject of each request, and **Approve once**
appears only for people who may approve it. Over MCP the refusal carries the same object,
and `commerce.eis.inspect_action_space` lists open requests under `approvals`.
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

Every reservation, approval and amendment appears in `kernel_state_events`, and so
do the terms an accepted amendment puts in force (`terms.amended`). The
rows name mandates, principals and agreements by ID and never by name. The replay
(`?verify=replay` on an agreement, or `veyndo-kernel --replay TENANT`) rebuilds each
sum from its reservations and reports a sum that does not follow from them. It names
the amendment whose stored terms differ from the ones that were accepted.

Two rules are proved in Lean for the function the kernel calls: what a limited
mandate has bound plus a new amount never exceeds the limit, and a used approval lets
nothing through. The proofs do not cover the SQL around them. That part is tested
against PostgreSQL by `scripts/mandate_authority.py` and
`crates/kernel/tests/pg_authority.rs`.

## Limits

- Whoever has `settings.write` administers the mandates of everyone else. They can also act
  in the name of another principal and then approve that action as themselves. Give an agent
  `orders.write` without `settings.write`.
- On the setup route, creating or widening one's own mandate needs `team.manage`. The owner
  uses it to give the first mandate.
- The history keeps every version of a mandate, but not who saved it.
- A mandate also holds for the agents and keys of the person who has it.
- An approval amount without a limit counts alike in every currency.
- A change that cancels an obligation counts nothing, also when the obligation was
  worth money to the side that accepts.
- Approvals recorded as free text in a mandate by an earlier release no longer count.
- There is no MCP tool that changes mandates.
